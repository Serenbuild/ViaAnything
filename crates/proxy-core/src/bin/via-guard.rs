//! One supervisor per active connection. The parent keeps stdin open as a lease.
//! Initial frame: HTTP port, SOCKS port, link (one line each). 'p' probes again.
//! Fixed replies: R ready, B bind conflict, F failed. EOF stops the owned child.
use std::{
    io::{self, BufRead, Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    process::{Child, Command, Stdio},
    sync::mpsc::{self, RecvTimeoutError},
    thread,
    time::{Duration, Instant},
};

struct Owned(Child);
impl Drop for Owned {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
fn loopback(port: u16) -> SocketAddr {
    (Ipv4Addr::LOCALHOST, port).into()
}
fn available(http: u16, socks: u16) -> bool {
    let Ok(_http) = TcpListener::bind(loopback(http)) else {
        return false;
    };
    TcpListener::bind(loopback(socks)).is_ok()
}

fn listeners(output: &str, pid: u32, http: u16, socks: u16) -> bool {
    let mut lines = output.lines();
    if lines.next() != Some(format!("p{pid}").as_str()) {
        return false;
    }
    let mut names: Vec<_> = lines.filter_map(|l| l.strip_prefix('n')).collect();
    names.sort_unstable();
    let mut expected = [loopback(http).to_string(), loopback(socks).to_string()];
    expected.sort_unstable();
    names == expected
}

fn owns(pid: u32, http: u16, socks: u16) -> bool {
    // Darwin's system lsof, limited to the one unreaped child. No shell or client data.
    let Ok(child) = Command::new("/usr/sbin/lsof")
        .args([
            "-nP",
            "-a",
            "-p",
            &pid.to_string(),
            "-iTCP",
            "-sTCP:LISTEN",
            "-Fpn",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    else {
        return false;
    };
    let mut tool = Owned(child);
    let until = Instant::now() + Duration::from_millis(700);
    while Instant::now() < until {
        match tool.0.try_wait() {
            Ok(Some(status)) if status.success() => {
                let mut out = String::new();
                return tool
                    .0
                    .stdout
                    .take()
                    .is_some_and(|s| s.take(4096).read_to_string(&mut out).is_ok())
                    && listeners(&out, pid, http, socks);
            }
            Ok(None) => thread::sleep(Duration::from_millis(10)),
            _ => return false,
        }
    }
    false
}

fn probe(port: u16, request: &[u8], expected: &[u8]) -> io::Result<bool> {
    let limit = Duration::from_millis(350);
    let mut stream = TcpStream::connect_timeout(&loopback(port), limit)?;
    stream.set_read_timeout(Some(limit))?;
    stream.set_write_timeout(Some(limit))?;
    stream.write_all(request)?;
    let mut buf = vec![0; expected.len()];
    stream.read_exact(&mut buf)?;
    Ok(buf == expected)
}
fn ready(child: &mut Child, http: u16, socks: u16) -> bool {
    // Origin-form HTTP with allowTransparent=false is rejected locally, before dispatch.
    matches!(child.try_wait(), Ok(None))
        && owns(child.id(), http, socks)
        && probe(
            http,
            b"GET / HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n",
            b"HTTP/1.1 400 ",
        )
        .unwrap_or(false)
        && probe(socks, &[5, 1, 0], &[5, 0]).unwrap_or(false)
        && matches!(child.try_wait(), Ok(None))
}

fn line(input: &mut impl BufRead, limit: u64) -> Option<String> {
    let mut text = String::new();
    input.take(limit + 1).read_line(&mut text).ok()?;
    text.strip_suffix('\n').map(str::to_owned)
}
fn serve() -> Option<()> {
    let mut input = io::BufReader::new(io::stdin());
    let http = line(&mut input, 5)?.parse::<u16>().ok()?;
    let socks = line(&mut input, 5)?.parse::<u16>().ok()?;
    let config = proxy_core::configuration(&line(&mut input, 8192)?, http.into(), socks.into())?;
    if !available(http, socks) {
        io::stdout().write_all(b"B").ok()?;
        return Some(());
    }
    let exe = std::env::current_exe().ok()?.with_file_name("xray");
    let mut child = Owned(
        Command::new(exe)
            .args(["run", "-format", "json", "-config", "stdin:"])
            .env_clear()
            .current_dir("/")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .ok()?,
    );
    child.0.stdin.take()?.write_all(config.as_bytes()).ok()?;
    drop(config);
    let (tx, rx) = mpsc::sync_channel(1);
    thread::spawn(move || {
        let mut command = [0u8];
        while input.read_exact(&mut command).is_ok() && command[0] == b'p' {
            if tx.send(()).is_err() {
                break;
            }
        }
    });
    let until = Instant::now() + Duration::from_secs(4);
    loop {
        if child.0.try_wait().ok()?.is_some() {
            return None;
        }
        if ready(&mut child.0, http, socks) {
            break;
        }
        if Instant::now() >= until {
            return None;
        }
        if !matches!(
            rx.recv_timeout(Duration::from_millis(80)),
            Err(RecvTimeoutError::Timeout)
        ) {
            return None;
        }
    }
    loop {
        let mut out = io::stdout().lock();
        out.write_all(b"R").ok()?;
        out.flush().ok()?;
        drop(out);
        loop {
            match rx.recv_timeout(Duration::from_millis(500)) {
                Err(RecvTimeoutError::Disconnected) => return Some(()),
                Err(RecvTimeoutError::Timeout) => {
                    if child.0.try_wait().ok()?.is_some() {
                        return None;
                    }
                }
                Ok(()) => break,
            }
        }
        if !ready(&mut child.0, http, socks) {
            return None;
        }
    }
}
fn main() {
    if serve().is_none() {
        let _ = io::stdout().write_all(b"F");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_listeners_must_belong_to_one_child() {
        let output = "p72\nf3\nn127.0.0.1:10808\nf4\nn127.0.0.1:10809\n";
        assert!(listeners(output, 72, 10809, 10808));
        assert!(!listeners(output, 71, 10809, 10808));
        assert!(!listeners(
            &output.replace("127.0.0.1", "*"),
            72,
            10809,
            10808
        ));
        assert!(!listeners(
            &format!("{output}n127.0.0.1:9000\n"),
            72,
            10809,
            10808
        ));
        assert!(!listeners("p72\nn127.0.0.1:10808\n", 72, 10809, 10808));
    }
    #[test]
    fn occupied_port_is_not_readiness() {
        let socket = TcpListener::bind(loopback(0)).unwrap();
        assert!(!available(socket.local_addr().unwrap().port(), 0));
    }
    #[test]
    fn require_complete_bounded_line() {
        assert!(line(&mut &b"123456\n"[..], 5).is_none());
        assert!(line(&mut &b"12345"[..], 5).is_none());
        assert_eq!(line(&mut &b"12345\n"[..], 5).as_deref(), Some("12345"));
    }
}

#[cfg(test)]
mod integration {
    use super::*;

    #[test]
    fn socket_reply_must_match_the_expected_protocol() {
        for accepted in [false, true] {
            let listener = TcpListener::bind(loopback(0)).unwrap();
            let port = listener.local_addr().unwrap().port();
            let server = thread::spawn(move || {
                let mut socket = listener.accept().unwrap().0;
                let mut request = [0; 3];
                socket.read_exact(&mut request).unwrap();
                assert_eq!(request, [5, 1, 0]);
                socket
                    .write_all(&[5, if accepted { 0 } else { 255 }])
                    .unwrap();
            });
            assert_eq!(probe(port, &[5, 1, 0], &[5, 0]).unwrap(), accepted);
            server.join().unwrap();
        }
    }
}
