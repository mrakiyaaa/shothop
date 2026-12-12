//! Parsing of `adb version` output.

use serde::Serialize;

use super::AdbError;

/// The version of the bundled adb, as shown in the UI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdbVersion {
    /// The adb protocol version, for example `1.0.41`.
    pub adb: String,
    /// The Platform-Tools release, for example `37.0.3-16887417`, when adb reports it.
    pub platform_tools: Option<String>,
}

/// Parses the output of `adb version`.
///
/// Only the two version lines are read. The `Installed as` line holds a local
/// path (which can include the Windows user name) and is ignored on purpose.
pub fn parse_adb_version(output: &str) -> Result<AdbVersion, AdbError> {
    let mut adb = None;
    let mut platform_tools = None;
    for line in output.lines().map(str::trim) {
        if let Some(rest) = line.strip_prefix("Android Debug Bridge version ") {
            adb = Some(rest.trim().to_owned());
        } else if let Some(rest) = line.strip_prefix("Version ") {
            platform_tools = Some(rest.trim().to_owned());
        }
    }
    match adb {
        Some(adb) if !adb.is_empty() => Ok(AdbVersion {
            adb,
            platform_tools: platform_tools.filter(|v| !v.is_empty()),
        }),
        _ => {
            let first = output.lines().next().unwrap_or("").trim();
            Err(AdbError::Parse(format!(
                "no version line in `adb version` output (first line: {first:?})"
            )))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_current_platform_tools_output() {
        let out = "Android Debug Bridge version 1.0.41\r\n\
                   Version 37.0.3-16887417\r\n\
                   Installed as C:\\Users\\someone\\shothop\\adb.exe\r\n\
                   Running on Windows 10.0.26300\r\n";
        let v = parse_adb_version(out).unwrap();
        assert_eq!(
            v,
            AdbVersion {
                adb: "1.0.41".into(),
                platform_tools: Some("37.0.3-16887417".into()),
            }
        );
    }

    #[test]
    fn parses_old_output_without_platform_tools_line() {
        let v = parse_adb_version("Android Debug Bridge version 1.0.39\n").unwrap();
        assert_eq!(v.adb, "1.0.39");
        assert_eq!(v.platform_tools, None);
    }

    #[test]
    fn never_exposes_install_path() {
        let out = "Android Debug Bridge version 1.0.41\nInstalled as C:\\Users\\someone\\adb.exe\n";
        let json = serde_json::to_string(&parse_adb_version(out).unwrap()).unwrap();
        assert!(!json.contains("someone"), "{json}");
        assert_eq!(json, r#"{"adb":"1.0.41","platformTools":null}"#);
    }

    #[test]
    fn rejects_garbage() {
        let err = parse_adb_version("'adb' is not recognized\n").unwrap_err();
        assert!(matches!(err, AdbError::Parse(_)), "{err:?}");
    }

    #[test]
    fn rejects_empty_output() {
        assert!(parse_adb_version("").is_err());
        assert!(parse_adb_version("Android Debug Bridge version \n").is_err());
    }
}
