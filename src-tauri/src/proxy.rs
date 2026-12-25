use std::{collections::BTreeMap, net::{TcpStream, ToSocketAddrs}, time::{Duration, Instant}};
use serde::Serialize;

use crate::{error::{AppError, ErrorCode}, model::{LaunchMode, ProxyProfile, ProxyScheme, validate_profile}};

#[derive(Debug)]
pub struct LaunchPlan {
    pub environment: BTreeMap<String, String>,
    pub arguments: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProxyCheck {
    pub reachable: bool,
    pub latency_ms: Option<u128>,
}

fn host_for_url(host: &str) -> String {
    let host = host.trim();
    if host.contains(':') && !host.starts_with('[') {
        format!("[{host}]")
    } else {
        host.to_owned()
    }
}

pub fn address(profile: &ProxyProfile) -> String {
    format!("{}:{}", host_for_url(&profile.host), profile.port)
}

pub fn build_launch_plan(profile: &ProxyProfile, mode: &LaunchMode) -> Result<LaunchPlan, AppError> {
    validate_profile(profile)?;
    let mut environment = BTreeMap::new();
    let mut arguments = Vec::new();
    let address = address(profile);

    if matches!(mode, LaunchMode::Environment | LaunchMode::Combined) {
        // socks5h requests remote DNS resolution for clients that honor ALL_PROXY.
        let scheme = match profile.scheme { ProxyScheme::Http => "http", ProxyScheme::Socks5 => "socks5h" };
        let url = format!("{scheme}://{address}");
        for key in ["HTTP_PROXY", "HTTPS_PROXY", "ALL_PROXY", "http_proxy", "https_proxy", "all_proxy"] {
            environment.insert(key.to_string(), url.clone());
        }
        if !profile.bypass.is_empty() {
            let bypass = profile.bypass.join(",");
            environment.insert("NO_PROXY".into(), bypass.clone());
            environment.insert("no_proxy".into(), bypass);
        }
    }
    if matches!(mode, LaunchMode::Chromium | LaunchMode::Combined) {
        let scheme = match profile.scheme { ProxyScheme::Http => "http", ProxyScheme::Socks5 => "socks5" };
        arguments.push(format!("--proxy-server={scheme}://{address}"));
        if !profile.bypass.is_empty() {
            arguments.push(format!("--proxy-bypass-list={}", profile.bypass.join(";")));
        }
    }
    Ok(LaunchPlan { environment, arguments })
}

/// Only measures whether the TCP port accepts a connection: not authentication, routing or the exit IP.
pub fn check_proxy(profile: &ProxyProfile) -> Result<ProxyCheck, AppError> {
    validate_profile(profile)?;
    let host = profile.host.trim().trim_start_matches('[').trim_end_matches(']');
    let addresses = (host, profile.port).to_socket_addrs()
        .map_err(|e| ErrorCode::ProxyHostUnresolved.with(e))?;
    let started = Instant::now();
    for address in addresses {
        if TcpStream::connect_timeout(&address, Duration::from_millis(800)).is_ok() {
            return Ok(ProxyCheck { reachable: true, latency_ms: Some(started.elapsed().as_millis()) });
        }
    }
    Ok(ProxyCheck { reachable: false, latency_ms: None })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::AppState;

    fn profile() -> ProxyProfile { AppState::default().profiles.remove(0) }

    #[test]
    fn port_check_tells_open_and_closed_ports_apart() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let mut profile = profile();
        profile.port = listener.local_addr().unwrap().port();
        assert!(check_proxy(&profile).unwrap().reachable);
        drop(listener);
        assert!(!check_proxy(&profile).unwrap().reachable);
    }

    #[test]
    fn http_environment_exports_both_cases_and_bypass() {
        let plan = build_launch_plan(&profile(), &LaunchMode::Environment).unwrap();
        assert_eq!(plan.environment["HTTPS_PROXY"], "http://127.0.0.1:7890");
        assert_eq!(plan.environment["all_proxy"], "http://127.0.0.1:7890");
        assert!(plan.environment["NO_PROXY"].contains("localhost"));
        assert!(plan.arguments.is_empty());
    }

    #[test]
    fn socks5_uses_remote_dns_for_environment_and_chromium_flags() {
        let mut profile = profile();
        profile.scheme = ProxyScheme::Socks5;
        profile.host = "::1".into();
        let plan = build_launch_plan(&profile, &LaunchMode::Combined).unwrap();
        assert_eq!(plan.environment["ALL_PROXY"], "socks5h://[::1]:7890");
        assert_eq!(plan.arguments[0], "--proxy-server=socks5://[::1]:7890");
        assert!(plan.arguments[1].starts_with("--proxy-bypass-list="));
    }

    #[test]
    fn chromium_mode_does_not_export_environment() {
        let plan = build_launch_plan(&profile(), &LaunchMode::Chromium).unwrap();
        assert!(plan.environment.is_empty());
        assert_eq!(plan.arguments[0], "--proxy-server=http://127.0.0.1:7890");
    }

    #[test]
    fn protocol_matrix_preserves_generic_socks5h_and_exact_chromium_schemes() {
        for (scheme, env_url, flag) in [
            (ProxyScheme::Http, "http://127.0.0.1:10808", "--proxy-server=http://127.0.0.1:10808"),
            (ProxyScheme::Socks5, "socks5h://127.0.0.1:10808", "--proxy-server=socks5://127.0.0.1:10808"),
        ] {
            let mut profile = profile();
            profile.scheme = scheme;
            profile.port = 10808;
            profile.bypass.clear();
            for mode in [LaunchMode::Environment, LaunchMode::Chromium, LaunchMode::Combined] {
                let plan = build_launch_plan(&profile, &mode).unwrap();
                if mode == LaunchMode::Chromium {
                    assert!(plan.environment.is_empty());
                } else {
                    assert_eq!(plan.environment.len(), 6);
                    for key in ["HTTP_PROXY", "HTTPS_PROXY", "ALL_PROXY", "http_proxy", "https_proxy", "all_proxy"] {
                        assert_eq!(plan.environment[key], env_url);
                    }
                }
                assert_eq!(plan.arguments, if mode == LaunchMode::Environment { vec![] } else { vec![flag] });
            }
        }
    }
}
