use std::{
    collections::BTreeMap,
    net::{IpAddr, Ipv6Addr},
};

fn host_ok(host: &str) -> bool {
    if host.parse::<IpAddr>().is_ok() {
        return true;
    }
    if let Some(inner) = host.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        return inner.parse::<Ipv6Addr>().is_ok();
    }
    let host = host.strip_suffix('.').unwrap_or(host);
    host.len() <= 253
        && !host
            .rsplit('.')
            .next()
            .unwrap_or("")
            .bytes()
            .all(|b| b.is_ascii_digit())
        && host.split('.').all(|label| {
            (1..=63).contains(&label.len())
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        })
}

pub fn valid_endpoint(host: &str, port: u32, bypass: &str) -> bool {
    host_ok(host)
        && (1..=65535).contains(&port)
        && (bypass.is_empty()
            || (bypass.split(',').count() <= 64
                && bypass.split(',').all(|v| {
                    (1..=253).contains(&v.len())
                        && !v.contains(|c: char| c.is_control() || c.is_whitespace() || c == ';')
                })))
}

fn checked(s: String) -> Option<String> {
    (!s.chars().any(char::is_control)).then_some(s)
}
fn unescape(s: &str) -> Option<String> {
    let mut bytes = s.bytes();
    let mut result = Vec::new();
    while let Some(c) = bytes.next() {
        result.push(if c == b'%' {
            let a = (bytes.next()? as char).to_digit(16)?;
            let b = (bytes.next()? as char).to_digit(16)?;
            (a * 16 + b) as u8
        } else {
            c
        });
    }
    checked(String::from_utf8(result).ok()?)
}
fn base64(s: &str) -> Option<String> {
    let data = s.trim_end_matches('=');
    let padding = s.len() - data.len();
    if data.len() % 4 == 1 || padding > 2 || (padding != 0 && !s.len().is_multiple_of(4)) {
        return None;
    }
    let mut result = Vec::new();
    let mut buf = 0u32;
    let mut n = 0;
    for b in data.bytes() {
        let v = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => return None,
        };
        buf = (buf << 6) | u32::from(v);
        n += 6;
        if n >= 8 {
            n -= 8;
            result.push((buf >> n) as u8);
        }
    }
    if buf & ((1 << n) - 1) != 0 {
        return None;
    }
    checked(String::from_utf8(result).ok()?)
}

type Fields = BTreeMap<String, String>;

// VMess v2 is a flat object. Only strings and unsigned decimal integers are
// accepted. Reject unsupported JSON escapes, nested data and duplicate keys.
fn string(s: &mut &str) -> Option<String> {
    *s = s.trim_start().strip_prefix('"')?;
    let mut value = String::new();
    loop {
        let i = s.find(['"', '\\'])?;
        value.push_str(&s[..i]);
        let ch = s.as_bytes()[i];
        *s = &s[i + 1..];
        if ch == b'"' {
            return Some(value);
        }
        let next = s.chars().next()?;
        if !matches!(next, '"' | '\\' | '/') {
            return None;
        }
        value.push(next);
        *s = &s[1..];
    }
}
fn vmess_fields(raw: &str) -> Option<Fields> {
    let mut s = raw.trim().strip_prefix('{')?;
    let mut fields = Fields::new();
    loop {
        let key = string(&mut s)?;
        s = s.trim_start().strip_prefix(':')?.trim_start();
        let value = if s.starts_with('"') {
            string(&mut s)?
        } else {
            let i = s.find(|c: char| !c.is_ascii_digit())?;
            if i == 0 || (i > 1 && s.starts_with('0')) {
                return None;
            }
            let v = s[..i].to_owned();
            s = &s[i..];
            v
        };
        if fields.insert(key, value).is_some() {
            return None;
        }
        s = s.trim_start();
        if s == "}" {
            return Some(fields);
        }
        s = s.strip_prefix(',')?;
    }
}

fn expected(f: &mut Fields, k: &str, v: &str) -> Option<()> {
    f.remove(k).is_none_or(|value| value == v).then_some(())
}
fn uuid(s: &str) -> bool {
    s.len() == 36
        && s.bytes().enumerate().all(|(i, b)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                b == b'-'
            } else {
                b.is_ascii_hexdigit()
            }
        })
}
fn quote(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}
fn tls(sni: &str, ws: Option<(&str, &str)>) -> Option<String> {
    if !host_ok(sni) {
        return None;
    }
    let transport = if let Some((host, path)) = ws {
        if !host_ok(host) || !path.starts_with('/') || path.len() > 1024 {
            return None;
        }
        format!(
            r#""network":"ws","wsSettings":{{"path":{},"host":{}}}"#,
            quote(path),
            quote(host)
        )
    } else {
        r#""network":"tcp""#.into()
    };
    Some(format!(
        r#"{{{transport},"security":"tls","tlsSettings":{{"serverName":{}}}}}"#,
        quote(sni)
    ))
}

fn vmess(payload: &str) -> Option<(String, String)> {
    let mut f = vmess_fields(&base64(payload)?)?;
    expected(&mut f, "v", "2")?;
    expected(&mut f, "aid", "0")?;
    expected(&mut f, "scy", "auto")?;
    expected(&mut f, "type", "none")?;
    f.remove("ps");
    if f.remove("net")? != "ws" || f.remove("tls")? != "tls" {
        return None;
    }
    let host = f.remove("add")?;
    let port = f.remove("port")?.parse::<u16>().ok()?;
    let id = f.remove("id")?;
    let fallback = |s: Option<String>| s.filter(|s| !s.is_empty()).unwrap_or_else(|| host.clone());
    let sni = fallback(f.remove("sni"));
    let ws = fallback(f.remove("host"));
    let path = f.remove("path").unwrap_or_else(|| "/".into());
    if !f.is_empty() || !uuid(&id) || !host_ok(&host) || port == 0 {
        return None;
    }
    let settings = format!(
        r#"{{"vnext":[{{"address":"{host}","port":{port},"users":[{{"id":"{id}","alterId":0,"security":"auto"}}]}}]}}"#
    );
    Some((settings, tls(&sni, Some((&ws, &path)))?))
}

fn address_link(scheme: &str, payload: &str) -> Option<(String, String)> {
    let (address, query) = payload.split_once('?').unwrap_or((payload, ""));
    let (auth, endpoint) = address.split_once('@')?;
    let (host, port) = endpoint
        .strip_suffix('/')
        .unwrap_or(endpoint)
        .rsplit_once(':')?;
    let port = port.parse::<u16>().ok()?;
    if !host_ok(host) || port == 0 || auth.is_empty() {
        return None;
    }
    let host = host.trim_start_matches('[').trim_end_matches(']');
    let mut f = Fields::new();
    if !query.is_empty() {
        for field in query.split('&') {
            let (k, v) = field.split_once('=')?;
            if f.insert(unescape(k)?, unescape(v)?).is_some() {
                return None;
            }
        }
    }
    if scheme == "ss" {
        if !f.is_empty() {
            return None;
        }
        let decoded = base64(&unescape(auth)?)?;
        let password = decoded.strip_prefix("aes-256-gcm:")?;
        if password.is_empty() {
            return None;
        }
        return Some((
            format!(
                r#"{{"servers":[{{"address":"{host}","port":{port},"method":"aes-256-gcm","password":{}}}]}}"#,
                quote(password)
            ),
            r#"{"network":"tcp","security":"none"}"#.into(),
        ));
    }
    expected(&mut f, "type", "tcp")?;
    if scheme == "vless" && !f.contains_key("security") {
        return None;
    }
    expected(&mut f, "security", "tls")?;
    let sni = f.remove("sni").unwrap_or_else(|| host.into());
    let secret = unescape(auth)?;
    let settings = match scheme {
        "vless" if uuid(&secret) => {
            expected(&mut f, "encryption", "none")?;
            format!(
                r#"{{"vnext":[{{"address":"{host}","port":{port},"users":[{{"id":"{secret}","encryption":"none"}}]}}]}}"#
            )
        }
        "trojan" => format!(
            r#"{{"servers":[{{"address":"{host}","port":{port},"password":{}}}]}}"#,
            quote(&secret)
        ),
        _ => return None,
    };
    if !f.is_empty() {
        return None;
    }
    Some((settings, tls(&sni, None)?))
}

pub fn configuration(link: &str, http: u32, socks: u32) -> Option<String> {
    if link.len() > 8192
        || link.chars().any(char::is_control)
        || super::via_ports_valid(http, socks) == 0
    {
        return None;
    }
    let (scheme, payload) = link.split('#').next()?.split_once("://")?;
    let (settings, stream) = if scheme == "vmess" {
        vmess(payload)?
    } else {
        address_link(scheme, payload)?
    };
    let protocol = if scheme == "ss" {
        "shadowsocks"
    } else {
        scheme
    };
    Some(format!(
        r#"{{"log":{{"loglevel":"none"}},"inbounds":[{{"listen":"127.0.0.1","port":{http},"protocol":"http"}},{{"listen":"127.0.0.1","port":{socks},"protocol":"socks","settings":{{"auth":"noauth","udp":false}}}}],"outbounds":[{{"protocol":"{protocol}","settings":{settings},"streamSettings":{stream}}}]}}"#
    ))
}
