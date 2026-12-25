use std::{io::{Read, Write}, path::{Path, PathBuf}, process::{Command, Stdio}, time::Duration};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::{deadline::within, error::{AppError, ErrorCode}, model::{AppEntry, ProxyProfile, validate_app}, proxy::build_launch_plan};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchResult {
    pub pid: i32,
}

#[derive(Deserialize)]
struct HelperReply {
    pid: Option<i32>,
    code: Option<String>,
    detail: Option<String>,
}

/// The helper is bundled with this version of the app, so an unknown code only means that macOS refused.
fn read_reply(success: bool, stdout: &[u8]) -> Result<i32, AppError> {
    let reply: HelperReply = serde_json::from_slice(stdout).map_err(|e| ErrorCode::HelperFailed.with(e))?;
    match reply.pid {
        Some(pid) if success => Ok(pid),
        _ => Err(AppError {
            code: reply.code.and_then(|code| serde_json::from_value(code.into()).ok()).unwrap_or(ErrorCode::LaunchRefused),
            detail: reply.detail,
            path: None,
        }),
    }
}

/// Longer than the helper's own limit of 30 seconds, so this only ends a helper that hangs.
const HELPER_LIMIT: Duration = Duration::from_secs(35);

/// Sends the request, waits for the reply and always collects the process.
fn run_helper(helper: &mut Command, request: Vec<u8>, limit: Duration) -> Result<i32, AppError> {
    let failed = |e: std::io::Error| ErrorCode::HelperFailed.with(e);
    let mut child = helper
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn().map_err(failed)?;
    let pipes = child.stdin.take().zip(child.stdout.take());
    let reply = within(limit, move || -> std::io::Result<Vec<u8>> {
        let (mut input, mut output) = pipes.ok_or(std::io::ErrorKind::BrokenPipe)?;
        input.write_all(&request)?;
        drop(input);
        let mut reply = Vec::new();
        output.read_to_end(&mut reply)?;
        Ok(reply)
    });
    if reply.is_none() { let _ = child.kill(); }
    let status = child.wait().map_err(failed)?;
    match reply {
        Some(reply) => read_reply(status.success(), &reply.map_err(failed)?),
        None => Err(ErrorCode::LaunchTimeout.into()),
    }
}

#[derive(Serialize)]
struct HelperRequest<'a> {
    path: &'a str,
    environment: std::collections::BTreeMap<String, String>,
    arguments: Vec<String>,
}

/// The source folder of a debug build. A release never runs a program from outside its own bundle.
#[cfg(target_os = "macos")]
fn source_folder() -> Option<&'static Path> {
    #[cfg(debug_assertions)]
    return Some(Path::new(env!("CARGO_MANIFEST_DIR")));
    #[cfg(not(debug_assertions))]
    None
}

#[cfg(target_os = "macos")]
fn find_helper(resources: &Path, source: Option<&Path>) -> Result<PathBuf, AppError> {
    [Some(resources), source].into_iter().flatten()
        .map(|folder| folder.join("bin/viaanything-macos-helper"))
        .find(|helper| helper.is_file())
        .ok_or_else(|| ErrorCode::HelperFailed.with("viaanything-macos-helper not found"))
}

pub fn launch(app: &AppHandle, entry: &AppEntry, profile: &ProxyProfile) -> Result<LaunchResult, AppError> {
    validate_app(entry)?;
    let path = std::fs::canonicalize(&entry.app_path)
        .map_err(|e| ErrorCode::BundleMissing.with(e))?;
    if path.extension().and_then(|s| s.to_str()) != Some("app") || !path.is_dir() {
        return Err(ErrorCode::InvalidAppPath.into());
    }
    let plan = build_launch_plan(profile, &entry.mode)?;
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (app, path, plan);
        return Err(ErrorCode::PlatformUnsupported.into());
    }
    #[cfg(target_os = "macos")]
    {
        let resources = app.path().resource_dir().map_err(|e| ErrorCode::HelperFailed.with(e))?;
        let helper = find_helper(&resources, source_folder())?;
        let request = HelperRequest {
            path: path.to_str().ok_or(ErrorCode::PathUnsupported)?,
            environment: plan.environment,
            arguments: plan.arguments,
        };
        let request = serde_json::to_vec(&request).map_err(|e| ErrorCode::Internal.with(e))?;
        Ok(LaunchResult { pid: run_helper(&mut Command::new(helper), request, HELPER_LIMIT)? })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn helper_replies_become_a_pid_or_a_translatable_code() {
        assert_eq!(read_reply(true, br#"{"pid":42}"#), Ok(42));
        for (success, stdout, code, detail) in [
            (false, r#"{"code":"alreadyRunning"}"#, ErrorCode::AlreadyRunning, None),
            (false, r#"{"code":"launchRefused","detail":"-10810"}"#, ErrorCode::LaunchRefused, Some("-10810")),
            (false, r#"{"code":"fromTheFuture"}"#, ErrorCode::LaunchRefused, None),
            (true, "{}", ErrorCode::LaunchRefused, None),
        ] {
            let expected = AppError { code, detail: detail.map(str::to_owned), path: None };
            assert_eq!(read_reply(success, stdout.as_bytes()), Err(expected));
        }
        assert_eq!(read_reply(false, b"").unwrap_err().code, ErrorCode::HelperFailed);
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn the_bundled_helper_comes_first_and_only_debug_builds_have_a_second_place() {
        let root = std::env::temp_dir().join(format!("viaanything-find-helper-{}", std::process::id()));
        let [bundle, source] = ["bundle", "source"].map(|name| root.join(name));
        let helper = |folder: &Path| folder.join("bin/viaanything-macos-helper");
        for folder in [&bundle, &source] {
            std::fs::create_dir_all(folder.join("bin")).unwrap();
            std::fs::write(helper(folder), "").unwrap();
        }
        assert_eq!(find_helper(&bundle, Some(&source)), Ok(helper(&bundle)));
        std::fs::remove_file(helper(&bundle)).unwrap();
        assert_eq!(find_helper(&bundle, Some(&source)), Ok(helper(&source)));
        assert_eq!(find_helper(&bundle, None).unwrap_err().code, ErrorCode::HelperFailed);
        assert_eq!(source_folder().is_some(), cfg!(debug_assertions));
        std::fs::remove_dir_all(root).unwrap();
    }

    /// A stand-in for the helper.
    #[cfg(unix)]
    fn shell(script: &str) -> Command {
        let mut command = Command::new("/bin/sh");
        command.args(["-c", script]);
        command
    }

    #[test]
    #[cfg(unix)]
    fn helper_gets_the_whole_request_and_its_reply_is_read() {
        let mut helper = shell(r#"[ "$(wc -c)" -eq 300000 ] && echo '{"pid":42}'"#);
        assert_eq!(run_helper(&mut helper, vec![b'x'; 300_000], HELPER_LIMIT), Ok(42));
        let missing = run_helper(&mut Command::new("/nonexistent"), vec![], HELPER_LIMIT);
        assert_eq!(missing.unwrap_err().code, ErrorCode::HelperFailed);
    }

    #[test]
    #[cfg(unix)]
    fn a_silent_helper_is_stopped_and_collected() {
        let note = std::env::temp_dir().join(format!("viaanything-helper-{}", std::process::id()));
        let mut helper = shell(&format!("echo $$ > '{}'; exec sleep 60", note.display()));
        let started = std::time::Instant::now();

        let error = run_helper(&mut helper, vec![], Duration::from_secs(2)).unwrap_err();

        assert_eq!(error.code, ErrorCode::LaunchTimeout);
        assert!(started.elapsed() < Duration::from_secs(20));
        let pid = std::fs::read_to_string(&note).unwrap();
        // Signal 0 only asks whether the process still exists; an uncollected one would.
        assert!(!Command::new("/bin/kill").args(["-0", pid.trim()]).stderr(Stdio::null()).status().unwrap().success());
        std::fs::remove_file(note).unwrap();
    }
}
