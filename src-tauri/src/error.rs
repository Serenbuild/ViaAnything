use std::{fmt::Display, path::Path};

use serde::{Deserialize, Serialize};

/// Everything that can go wrong, by stable name. The UI owns the translated explanation
/// (src/lib/errors.ts), so add a message there and the name to errorCodes.json with every new code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ErrorCode {
    AlreadyRunning,
    AppMissing,
    BundleInvalid,
    BundleMissing,
    HelperFailed,
    Internal,
    InvalidAppName,
    InvalidAppPath,
    InvalidBypass,
    InvalidHost,
    InvalidPort,
    InvalidProfileName,
    LastProfile,
    LaunchRefused,
    LaunchTimeout,
    LinkNotOpened,
    MigrationFailed,
    PathUnsupported,
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    PlatformUnsupported,
    ProfileInUse,
    ProfileMissing,
    ProxyHostUnresolved,
    ProxyUnreachable,
    SettingsDamaged,
    SettingsHealthy,
    SettingsNotBackedUp,
    SettingsNotSaved,
    SettingsUnreadable,
    SettingsUnsupported,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AppError {
    pub code: ErrorCode,
    /// Technical text from the system or a parser, shown as it is below the explanation.
    pub detail: Option<String>,
    /// The file or folder that the user may have to look at.
    pub path: Option<String>,
}

impl AppError {
    pub fn at(self, path: &Path) -> Self {
        Self { path: Some(path.display().to_string()), ..self }
    }
}

impl ErrorCode {
    pub fn with(self, detail: impl Display) -> AppError {
        AppError { code: self, detail: Some(detail.to_string()), path: None }
    }
}

impl From<ErrorCode> for AppError {
    fn from(code: ErrorCode) -> Self {
        Self { code, detail: None, path: None }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_match_the_list_shared_with_the_ui() {
        let listed: Vec<String> = serde_json::from_str(include_str!("../../src/lib/fixtures/errorCodes.json")).unwrap();
        // serde names every variant when it rejects an unknown one, so none can be left out here.
        let rejection = serde_json::from_str::<ErrorCode>("\"?\"").unwrap_err().to_string();
        let mut known: Vec<&str> = rejection.split('`').skip(3).step_by(2).collect();
        known.sort();
        assert_eq!(known, listed);
    }

    #[test]
    fn errors_cross_ipc_as_code_detail_and_path() {
        let json = |error: AppError| serde_json::to_string(&error).unwrap();
        assert_eq!(json(ErrorCode::ProfileInUse.into()), r#"{"code":"profileInUse","detail":null,"path":null}"#);
        assert_eq!(json(ErrorCode::ProxyUnreachable.with("[::1]:1")), r#"{"code":"proxyUnreachable","detail":"[::1]:1","path":null}"#);
        assert_eq!(json(ErrorCode::SettingsDamaged.with("EOF").at(Path::new("/c/state.json"))), r#"{"code":"settingsDamaged","detail":"EOF","path":"/c/state.json"}"#);
    }
}
