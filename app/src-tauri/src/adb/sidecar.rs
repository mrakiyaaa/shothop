//! Where the bundled adb lives and how to run it.
//!
//! `scripts/fetch-adb.ps1` downloads adb into `binaries/` as
//! `adb-<target-triple>.exe`. Tauri's `externalBin` copies it next to the app
//! executable as `adb.exe` (in `target/<profile>/` during development and in
//! the install folder after installing), and `resources` puts the two DLLs
//! adb needs beside it.

use std::path::{Path, PathBuf};
use std::time::Duration;

use tauri::AppHandle;
use tauri_plugin_shell::ShellExt;
use tauri_plugin_shell::process::CommandEvent;

use super::AdbError;

/// The `externalBin` name in `tauri.conf.json`, without the target triple.
pub const SIDECAR_NAME: &str = "adb";

/// DLLs adb.exe loads from its own folder on Windows.
pub const REQUIRED_DLLS: [&str; 2] = ["AdbWinApi.dll", "AdbWinUsbApi.dll"];

/// Default time limit for a single adb call.
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(15);

/// Path of the sidecar inside `exe_dir`, the folder of the app executable.
/// This matches how `tauri-plugin-shell` resolves sidecars.
pub fn sidecar_path(exe_dir: &Path) -> PathBuf {
    exe_dir.join(format!("{SIDECAR_NAME}{}", std::env::consts::EXE_SUFFIX))
}

/// Output of a finished adb call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdbOutput {
    pub code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

/// Runs the bundled adb with `args`, killing it if it takes longer than `timeout`.
pub async fn run(app: &AppHandle, args: &[&str], timeout: Duration) -> Result<AdbOutput, AdbError> {
    let (mut rx, child) = app
        .shell()
        .sidecar(SIDECAR_NAME)
        .map_err(|e| AdbError::Spawn(e.to_string()))?
        .args(args)
        .set_raw_out(true)
        .spawn()
        .map_err(|e| AdbError::Spawn(e.to_string()))?;

    let collect = async move {
        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        while let Some(event) = rx.recv().await {
            match event {
                CommandEvent::Stdout(bytes) => stdout.extend_from_slice(&bytes),
                CommandEvent::Stderr(bytes) => stderr.extend_from_slice(&bytes),
                CommandEvent::Error(message) => return Err(AdbError::Spawn(message)),
                CommandEvent::Terminated(payload) => {
                    return Ok(AdbOutput {
                        code: payload.code,
                        stdout: String::from_utf8_lossy(&stdout).into_owned(),
                        stderr: String::from_utf8_lossy(&stderr).into_owned(),
                    });
                }
                _ => {}
            }
        }
        Err(AdbError::Spawn(
            "adb output ended before the process exited".into(),
        ))
    };

    match tokio::time::timeout(timeout, collect).await {
        Ok(result) => result,
        Err(_) => {
            // Don't leave a stuck adb process behind.
            if let Err(e) = child.kill() {
                return Err(AdbError::Spawn(format!(
                    "adb timed out after {} s and could not be stopped: {e}",
                    timeout.as_secs()
                )));
            }
            Err(AdbError::Timeout(timeout))
        }
    }
}

/// Runs adb and fails unless it exits with code 0.
pub async fn run_ok(app: &AppHandle, args: &[&str], timeout: Duration) -> Result<String, AdbError> {
    let out = run(app, args, timeout).await?;
    if out.code == Some(0) {
        Ok(out.stdout)
    } else {
        Err(AdbError::Failed {
            code: out.code,
            stderr: out.stderr.trim().to_owned(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TARGET_TRIPLE: &str = "x86_64-pc-windows-msvc";

    fn manifest_dir() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
    }

    /// `target/<profile>/`, where Tauri copies the sidecar.
    ///
    /// Test binaries run from a subfolder of it whose depth depends on the
    /// Cargo version (`deps/` in the old layout, `build/<pkg>/<hash>/` in the
    /// new build-dir layout), so walk up to the folder named after the profile.
    fn profile_dir() -> PathBuf {
        let exe = std::env::current_exe().unwrap();
        let profile = if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        };
        exe.ancestors()
            .find(|dir| dir.file_name().is_some_and(|name| name == profile))
            .unwrap_or_else(|| panic!("no `{profile}` folder above {}", exe.display()))
            .to_path_buf()
    }

    #[test]
    fn sidecar_path_is_adb_next_to_the_executable() {
        let dir = Path::new(r"C:\Program Files\ShotHop");
        let expected = if cfg!(windows) { "adb.exe" } else { "adb" };
        assert_eq!(sidecar_path(dir), dir.join(expected));
    }

    #[test]
    fn source_binary_was_fetched() {
        let bin = manifest_dir().join("binaries");
        let adb = bin.join(format!("adb-{TARGET_TRIPLE}.exe"));
        assert!(
            adb.is_file(),
            "{} is missing: run scripts/fetch-adb.ps1",
            adb.display()
        );
        for dll in REQUIRED_DLLS {
            assert!(
                bin.join(dll).is_file(),
                "{dll} is missing: run scripts/fetch-adb.ps1"
            );
        }
    }

    #[cfg(windows)]
    #[test]
    fn sidecar_resolves_in_build_output_with_its_dlls() {
        let dir = profile_dir();
        let adb = sidecar_path(&dir);
        assert!(
            adb.is_file(),
            "{} was not copied by the build",
            adb.display()
        );
        for dll in REQUIRED_DLLS {
            assert!(
                dir.join(dll).is_file(),
                "{dll} was not copied next to adb.exe"
            );
        }
    }

    #[cfg(windows)]
    #[test]
    fn resolved_sidecar_runs_and_reports_its_version() {
        let adb = sidecar_path(&profile_dir());
        // `adb version` doesn't start the adb server, so nothing is left running.
        let out = std::process::Command::new(&adb)
            .arg("version")
            .output()
            .unwrap();
        assert!(out.status.success(), "adb version failed: {out:?}");
        let version =
            super::super::parse_adb_version(&String::from_utf8_lossy(&out.stdout)).unwrap();
        assert!(version.adb.starts_with("1.0."), "{version:?}");
    }
}
