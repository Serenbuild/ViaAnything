//! Scalar ABI v1. No global state, I/O, background work or secret storage.

#[no_mangle]
pub extern "C" fn via_ports_valid(http: u32, socks: u32) -> u32 {
    let valid = 1..=u16::MAX as u32;
    u32::from(valid.contains(&http) && valid.contains(&socks) && http != socks)
}

pub const INVALID: u32 = 0;
pub const CHECK_EXTERNAL: u32 = 1;
pub const ASK_ENABLE: u32 = 2;
pub const SELECT_NODE: u32 = 3;
pub const REQUIRE_CORE: u32 = 4;

/// The next prerequisite only. No result authorizes an application launch.
#[no_mangle]
pub extern "C" fn via_launch_step(enabled: u32, built_in: u32, selected: u32) -> u32 {
    match (enabled, built_in, selected) {
        (0..=1, 0, 0..=1) => CHECK_EXTERNAL,
        (0, 1, 0..=1) => ASK_ENABLE,
        (1, 1, 0) => SELECT_NODE,
        (1, 1, 1) => REQUIRE_CORE,
        _ => INVALID,
    }
}

/// Closed M0 fixture set. No user-provided strings enter JSON.
pub fn fixture(name: &str, http: u32, socks: u32) -> Option<String> {
    if via_ports_valid(http, socks) == 0 {
        return None;
    }
    let (protocol, settings, stream) = match name {
        "vless" => (
            "vless",
            r#"{"vnext":[{"address":"example.invalid","port":443,"users":[{"id":"00000000-0000-4000-8000-000000000001","encryption":"none"}]}]}"#,
            TCP_TLS,
        ),
        "vmess" => (
            "vmess",
            r#"{"vnext":[{"address":"example.invalid","port":443,"users":[{"id":"00000000-0000-4000-8000-000000000002","alterId":0,"security":"auto"}]}]}"#,
            r#"{"network":"ws","security":"tls","tlsSettings":{"serverName":"example.invalid"},"wsSettings":{"path":"/m0"}}"#,
        ),
        "trojan" => (
            "trojan",
            r#"{"servers":[{"address":"example.invalid","port":443,"password":"fixture-only"}]}"#,
            TCP_TLS,
        ),
        "shadowsocks" => (
            "shadowsocks",
            r#"{"servers":[{"address":"example.invalid","port":8388,"method":"aes-256-gcm","password":"fixture-only"}]}"#,
            r#"{"network":"tcp","security":"none"}"#,
        ),
        _ => return None,
    };
    Some(format!(
        r#"{{"log":{{"loglevel":"none"}},"inbounds":[{{"listen":"127.0.0.1","port":{http},"protocol":"http"}},{{"listen":"127.0.0.1","port":{socks},"protocol":"socks","settings":{{"auth":"noauth","udp":false}}}}],"outbounds":[{{"protocol":"{protocol}","settings":{settings},"streamSettings":{stream}}}]}}"#
    ))
}
const TCP_TLS: &str =
    r#"{"network":"tcp","security":"tls","tlsSettings":{"serverName":"example.invalid"}}"#;
