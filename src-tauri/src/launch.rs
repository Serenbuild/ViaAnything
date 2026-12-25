use std::{io::Write, path::{Path, PathBuf}, process::{Command, Stdio}};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::{error::{AppError, ErrorCode}, model::{AppEntry, ProxyProfile, validate_app}, proxy::build_launch_plan};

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
        }),
    }
}

#[derive(Serialize)]
struct HelperRequest<'a> {
    path: &'a str,
    environment: std::collections::BTreeMap<String, String>,
    arguments: Vec<String>,
}

#[cfg(target_os = "macos")]
fn resolve_helper(app: &AppHandle) -> Result<PathBuf, AppError> {
    let packaged = app.path().resource_dir().map_err(|e| ErrorCode::HelperFailed.with(e))?
        .join("bin/viaanything-macos-helper");
    if packaged.is_file() { return Ok(packaged); }
    let development = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("bin/viaanything-macos-helper");
    if development.is_file() { return Ok(development); }
    Err(ErrorCode::HelperFailed.with("viaanything-macos-helper not found"))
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
        let helper = resolve_helper(app)?;
        let request = HelperRequest {
            path: path.to_str().ok_or(ErrorCode::PathUnsupported)?,
            environment: plan.environment,
            arguments: plan.arguments,
        };
        let mut child = Command::new(helper)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn().map_err(|e| ErrorCode::HelperFailed.with(e))?;
        if let Some(mut stdin) = child.stdin.take() {
            let bytes = serde_json::to_vec(&request).map_err(|e| ErrorCode::Internal.with(e))?;
            stdin.write_all(&bytes).map_err(|e| ErrorCode::HelperFailed.with(e))?;
        }
        let output = child.wait_with_output().map_err(|e| ErrorCode::HelperFailed.with(e))?;
        Ok(LaunchResult { pid: read_reply(output.status.success(), &output.stdout)? })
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
            let expected = AppError { code, detail: detail.map(str::to_owned) };
            assert_eq!(read_reply(success, stdout.as_bytes()), Err(expected));
        }
        assert_eq!(read_reply(false, b"").unwrap_err().code, ErrorCode::HelperFailed);
    }
}
