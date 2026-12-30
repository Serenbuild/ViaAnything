use proxy_core::*;

#[test]
fn validate_before_narrowing_or_generating() {
    for (http, socks) in [(0, 1), (1, 0), (65536, 80), (80, u32::MAX), (8080, 8080)] {
        assert_eq!(via_ports_valid(http, socks), 0);
        assert!(fixture("vless", http, socks).is_none());
    }
    assert_eq!(via_ports_valid(1, 65535), 1);
    for name in ["", "direct", "vless?flow=unknown", "vmess+quic", "trojan\n"] {
        assert!(fixture(name, 10809, 10808).is_none());
    }
}

#[test]
fn single_outbound_loopback_only() {
    for (name, transport, security) in [
        ("vless", "tcp", "tls"),
        ("vmess", "ws", "tls"),
        ("trojan", "tcp", "tls"),
        ("shadowsocks", "tcp", "none"),
    ] {
        let config = fixture(name, 10809, 10808).unwrap();
        assert_eq!(config.matches(r#""listen":"127.0.0.1""#).count(), 2);
        assert!(config.contains(r#""port":10809,"protocol":"http""#));
        assert!(config.contains(r#""port":10808,"protocol":"socks""#));
        for (k, v) in [
            ("protocol", name),
            ("network", transport),
            ("security", security),
        ] {
            assert!(config.contains(&format!(r#""{k}":"{v}""#)));
        }
        assert!(!config.contains("freedom"));
        assert!(!config.contains("allowInsecure"));
    }
}

#[test]
fn source_does_not_rewrite_bindings_or_authorize_direct() {
    for mode in [0, 1] {
        for selected in [0, 1] {
            assert_eq!(via_launch_step(mode, 0, selected), CHECK_EXTERNAL);
        }
    }
    assert_eq!(via_launch_step(0, 1, 1), ASK_ENABLE);
    assert_eq!(via_launch_step(0, 1, 0), ASK_ENABLE);
    assert_eq!(via_launch_step(1, 1, 0), SELECT_NODE);
    assert_eq!(via_launch_step(1, 1, 1), REQUIRE_CORE);
    for input in [(2, 0, 0), (1, 2, 0), (0, 0, 2)] {
        assert_eq!(via_launch_step(input.0, input.1, input.2), INVALID);
    }
}
