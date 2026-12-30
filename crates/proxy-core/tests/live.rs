use proxy_core::{configuration, valid_endpoint};
const LINKS: &str = include_str!("links.txt");

#[test]
fn valid_links_have_one_safe_route() {
    for (link, protocol) in LINKS
        .lines()
        .zip(["vless", "trojan", "vmess", "shadowsocks"])
    {
        let json = configuration(link, 10809, 10808).unwrap();
        assert!(json.contains(&format!(r#""protocol":"{protocol}""#)));
        assert_eq!(json.matches("127.0.0.1").count(), 2);
        assert!(!json.contains("freedom"));
        assert!(!json.contains("allowInsecure"));
        if protocol == "trojan" {
            assert!(json.contains(r#"fixture\"only"#));
        }
    }
}
#[test]
fn reject_ambiguous_unsafe_and_oversized_links() {
    for bad in [
        "",
        "ss://x",
        "vmess://e30=",
        "vless://wrong@host:443?security=tls",
        "trojan://p@host:0",
        "trojan://x%0A@host:443",
        "trojan://p@host:443?security=none",
        "trojan://p@host:443?type=ws",
        "trojan://p@host:443?security=tls&security=tls",
        "trojan://p@host:443?allowInsecure=true",
        "ss://YWVzLTI1Ni1nY206cA@host:123?plugin=x",
    ] {
        assert!(configuration(bad, 1111, 1112).is_none());
    }
    assert!(configuration(&format!("trojan://{}@host:443", "a".repeat(9000)), 1, 2).is_none());
    for link in LINKS.lines() {
        assert!(configuration(link, 7, 7).is_none());
    }
}
#[test]
fn launch_validation_rejects_endpoint_injection() {
    for host in ["127.0.0.1", "[::1]", "localhost", "proxy.lan"] {
        assert!(valid_endpoint(host, 7890, "localhost,::1"));
    }
    for host in [
        "x:80",
        "name@localhost",
        "[127.0.0.1]",
        "127.1",
        "-h",
        "x/y",
        "a\nb",
        "",
    ] {
        assert!(!valid_endpoint(host, 80, ""));
    }
    for bypass in ["a,b;z", "a\n", "a,,b"] {
        assert!(!valid_endpoint("x", 80, bypass));
    }
}

#[test]
fn pinned_xray_requires_flat_settings() {
    for name in ["vless", "vmess", "trojan", "shadowsocks"] {
        let fixture = proxy_core::fixture(name, 10809, 10808).unwrap();
        assert!(fixture.contains(r#""settings":{"address":"example.invalid""#));
        for legacy in ["vnext", "servers", "users", "alterId"] {
            assert!(!fixture.contains(legacy));
        }
    }
    for link in LINKS.lines() {
        assert!(configuration(link, 1, 2)
            .unwrap()
            .contains(r#""settings":{"address":"#));
    }
}
