use std::{collections::BTreeMap, net::{SocketAddr, TcpStream, ToSocketAddrs}, time::{Duration, Instant}};
use serde::Serialize;
use std::sync::atomic::{AtomicUsize, Ordering};

static RESOLVING: AtomicUsize = AtomicUsize::new(0);

struct Lookup<'a>(&'a AtomicUsize);

impl<'a> Lookup<'a> {
    fn reserve(active: &'a AtomicUsize) -> Option<Self> {
        let mut used = active.load(Ordering::Relaxed);
        while used < 4 {
            match active.compare_exchange_weak(used, used + 1, Ordering::Relaxed, Ordering::Relaxed) {
                Ok(_) => return Some(Self(active)),
                Err(current) => used = current,
            }
        }
        None
    }
}

impl Drop for Lookup<'_> {
    fn drop(&mut self) { self.0.fetch_sub(1, Ordering::Relaxed); }
}

use crate::{deadline::within, error::{AppError, ErrorCode}, model::{LaunchMode, ProxyProfile, ProxyScheme, validate_profile}};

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

/// Name servers can take very long to give up, and a name can have several silent addresses.
const RESOLVE_LIMIT: Duration = Duration::from_secs(5);
const CONNECT_LIMIT: Duration = Duration::from_secs(3);
const ADDRESS_LIMIT: Duration = Duration::from_millis(800);

/// Whether one of the addresses accepts a connection before the deadline that they share.
fn any_accepts(addresses: &[SocketAddr], deadline: Instant) -> bool {
    addresses.iter().any(|address| {
        let left = deadline.saturating_duration_since(Instant::now()).min(ADDRESS_LIMIT);
        !left.is_zero() && TcpStream::connect_timeout(address, left).is_ok()
    })
}

/// Only measures whether the TCP port accepts a connection: not authentication, routing or the exit IP.
pub fn check_proxy(profile: &ProxyProfile) -> Result<ProxyCheck, AppError> {
    validate_profile(profile)?;
    let host = profile.host.trim().trim_start_matches('[').trim_end_matches(']').to_owned();
    let port = profile.port;
    let permit = Lookup::reserve(&RESOLVING)
        .ok_or_else(|| ErrorCode::ProxyHostUnresolved.with("resolver busy; retry shortly"))?;
    let addresses: Vec<SocketAddr> = within(RESOLVE_LIMIT, move || {
        // A timeout ends the caller's wait, not the OS lookup.
        let _permit = permit;
        (host.as_str(), port).to_socket_addrs()
    })
        .ok_or_else(|| ErrorCode::ProxyHostUnresolved.with(format!("no answer within {} seconds", RESOLVE_LIMIT.as_secs())))?
        .map_err(|e| ErrorCode::ProxyHostUnresolved.with(e))?
        .collect();
    let started = Instant::now();
    let reachable = any_accepts(&addresses, started + CONNECT_LIMIT);
    Ok(ProxyCheck { reachable, latency_ms: reachable.then(|| started.elapsed().as_millis()) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::AppState;

    #[test]
    fn lookup_capacity_returns_only_when_work_finishes() {
        let active = AtomicUsize::new(0);
        let mut held: Vec<_> = (0..4).map(|_| Lookup::reserve(&active).unwrap()).collect();
        assert!(Lookup::reserve(&active).is_none());
        held.pop();
        assert!(Lookup::reserve(&active).is_some());
        drop(held);
        assert_eq!(active.load(Ordering::Relaxed), 0);
    }

    fn profile() -> ProxyProfile { AppState::default().profiles.remove(0) }

    /// A listening port, and one that refuses connections, for as long as the sockets are kept.
    /// The second one never listened: a listener that is closed can live on for a moment in a
    /// process that another test starts just then.
    fn open_and_closed() -> (SocketAddr, SocketAddr, impl Sized) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let open = listener.local_addr().unwrap();
        let client = TcpStream::connect(open).unwrap();
        (open, client.local_addr().unwrap(), (listener, client))
    }

    #[test]
    fn port_check_tells_open_and_closed_ports_apart() {
        let (open, closed, _sockets) = open_and_closed();
        for (address, reachable) in [(open, true), (closed, false)] {
            let profile = ProxyProfile { port: address.port(), ..profile() };
            assert_eq!(check_proxy(&profile).unwrap().reachable, reachable);
        }
    }

    #[test]
    fn addresses_share_one_deadline() {
        let (open, closed, _sockets) = open_and_closed();
        let now = Instant::now();
        assert!(any_accepts(&[closed, open], now + CONNECT_LIMIT));
        assert!(!any_accepts(&[closed], now + CONNECT_LIMIT));
        assert!(!any_accepts(&[open], now));
        assert!(!any_accepts(&[], now + CONNECT_LIMIT));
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
