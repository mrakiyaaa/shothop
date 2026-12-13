//! The `Adb` client: runs adb with a time limit and returns typed results.

use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use tauri::AppHandle;

use super::devices::{Device, parse_devices};
use super::sidecar::{self, AdbOutput, DEFAULT_TIMEOUT};
use super::version::{AdbVersion, parse_adb_version};
use super::{AdbApi, AdbError};

/// A boxed future, so runners can be stored as trait objects.
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Starts one adb process and collects its output. Implementations must kill
/// the process when `timeout` passes.
pub trait AdbRunner: Send + Sync + 'static {
    fn run<'a>(
        &'a self,
        args: &'a [&'a str],
        timeout: Duration,
    ) -> BoxFuture<'a, Result<AdbOutput, AdbError>>;
}

/// Runs the bundled adb as a Tauri sidecar. Used by the app.
pub struct SidecarRunner {
    app: AppHandle,
}

impl SidecarRunner {
    pub fn new(app: AppHandle) -> Self {
        Self { app }
    }
}

impl AdbRunner for SidecarRunner {
    fn run<'a>(
        &'a self,
        args: &'a [&'a str],
        timeout: Duration,
    ) -> BoxFuture<'a, Result<AdbOutput, AdbError>> {
        Box::pin(sidecar::run(&self.app, args, timeout))
    }
}

/// Runs an adb executable at a known path, without Tauri. Used by device
/// tests and dev tools.
pub struct ProcessRunner {
    adb: PathBuf,
}

impl ProcessRunner {
    pub fn new(adb: impl Into<PathBuf>) -> Self {
        Self { adb: adb.into() }
    }
}

impl AdbRunner for ProcessRunner {
    fn run<'a>(
        &'a self,
        args: &'a [&'a str],
        timeout: Duration,
    ) -> BoxFuture<'a, Result<AdbOutput, AdbError>> {
        Box::pin(async move {
            let mut command = tokio::process::Command::new(&self.adb);
            command
                .args(args)
                .stdin(std::process::Stdio::null())
                // Dropping the future on timeout drops the child, which kills it.
                .kill_on_drop(true);
            #[cfg(windows)]
            {
                const CREATE_NO_WINDOW: u32 = 0x0800_0000;
                command.creation_flags(CREATE_NO_WINDOW);
            }
            match tokio::time::timeout(timeout, command.output()).await {
                Ok(Ok(out)) => Ok(AdbOutput {
                    code: out.status.code(),
                    stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
                    stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
                }),
                Ok(Err(e)) if e.kind() == std::io::ErrorKind::NotFound => Err(AdbError::Missing),
                Ok(Err(e)) => Err(AdbError::Spawn(e.to_string())),
                Err(_) => Err(AdbError::Timeout(timeout)),
            }
        })
    }
}

/// Typed adb commands. Cheap to clone.
#[derive(Clone)]
pub struct Adb {
    runner: Arc<dyn AdbRunner>,
    timeout: Duration,
}

impl Adb {
    /// A client with the default 15 s time limit per call.
    pub fn new(runner: impl AdbRunner) -> Self {
        Self {
            runner: Arc::new(runner),
            timeout: DEFAULT_TIMEOUT,
        }
    }

    /// The same client with a different time limit per call.
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// Runs adb and returns its output whatever the exit code.
    pub async fn run(&self, args: &[&str]) -> Result<AdbOutput, AdbError> {
        self.runner.run(args, self.timeout).await
    }

    /// Runs adb and fails unless it exits with code 0.
    pub async fn run_ok(&self, args: &[&str]) -> Result<String, AdbError> {
        let out = self.run(args).await?;
        if out.code == Some(0) {
            Ok(out.stdout)
        } else {
            Err(AdbError::Failed {
                code: out.code,
                stderr: out.stderr.trim().to_owned(),
            })
        }
    }

    pub async fn version(&self) -> Result<AdbVersion, AdbError> {
        parse_adb_version(&self.run_ok(&["version"]).await?)
    }

    /// Starts the adb server if it isn't running (takes about 2 s the first time).
    pub async fn start_server(&self) -> Result<(), AdbError> {
        self.run_ok(&["start-server"]).await.map(drop)
    }

    /// Stops the adb server, so no adb process outlives the app.
    pub async fn kill_server(&self) -> Result<(), AdbError> {
        self.run_ok(&["kill-server"]).await.map(drop)
    }

    pub async fn devices(&self) -> Result<Vec<Device>, AdbError> {
        parse_devices(&self.run_ok(&["devices", "-l"]).await?)
    }
}

impl AdbApi for Adb {
    async fn start_server(&self) -> Result<(), AdbError> {
        Adb::start_server(self).await
    }

    async fn devices(&self) -> Result<Vec<Device>, AdbError> {
        Adb::devices(self).await
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;
    use crate::adb::{DeviceState, Transport};

    /// Arguments and timeout of every call.
    type Calls = Arc<Mutex<Vec<(Vec<String>, Duration)>>>;

    /// Returns canned output and records the arguments of every call.
    struct Canned {
        output: AdbOutput,
        calls: Calls,
    }

    impl AdbRunner for Canned {
        fn run<'a>(
            &'a self,
            args: &'a [&'a str],
            timeout: Duration,
        ) -> BoxFuture<'a, Result<AdbOutput, AdbError>> {
            self.calls
                .lock()
                .unwrap()
                .push((args.iter().map(|a| (*a).to_owned()).collect(), timeout));
            let out = self.output.clone();
            Box::pin(async move { Ok(out) })
        }
    }

    fn canned(code: i32, stdout: &str, stderr: &str) -> (Adb, Calls) {
        let calls = Arc::new(Mutex::new(Vec::new()));
        let adb = Adb::new(Canned {
            output: AdbOutput {
                code: Some(code),
                stdout: stdout.into(),
                stderr: stderr.into(),
            },
            calls: calls.clone(),
        });
        (adb, calls)
    }

    #[tokio::test]
    async fn devices_runs_devices_l_with_the_default_timeout() {
        let (adb, calls) = canned(
            0,
            "List of devices attached\nABC device model:Pixel_8\n",
            "",
        );
        let devices = adb.devices().await.unwrap();
        assert_eq!(devices.len(), 1);
        assert_eq!(devices[0].state, DeviceState::Device);
        assert_eq!(devices[0].transport, Transport::Usb);
        let calls = calls.lock().unwrap();
        assert_eq!(calls[0].0, ["devices", "-l"]);
        assert_eq!(calls[0].1, Duration::from_secs(15));
    }

    #[tokio::test]
    async fn custom_timeout_is_passed_to_the_runner() {
        let (adb, calls) = canned(0, "", "");
        let adb = adb.with_timeout(Duration::from_secs(3));
        adb.start_server().await.unwrap();
        let calls = calls.lock().unwrap();
        assert_eq!(
            calls[0],
            (vec!["start-server".to_owned()], Duration::from_secs(3))
        );
    }

    #[tokio::test]
    async fn non_zero_exit_is_an_error_with_stderr() {
        let (adb, _) = canned(1, "", "  error: no devices/emulators found \n");
        let err = adb.kill_server().await.unwrap_err();
        assert_eq!(
            err.to_string(),
            "adb exited with code 1: error: no devices/emulators found"
        );
    }

    #[tokio::test]
    async fn version_is_parsed() {
        let (adb, _) = canned(
            0,
            "Android Debug Bridge version 1.0.41\nVersion 37.0.3\n",
            "",
        );
        assert_eq!(adb.version().await.unwrap().adb, "1.0.41");
    }

    #[tokio::test]
    async fn process_runner_reports_a_missing_adb() {
        let dir = tempfile::tempdir().unwrap();
        let adb = Adb::new(ProcessRunner::new(dir.path().join("adb.exe")));
        let err = adb.run(&["version"]).await.unwrap_err();
        assert!(matches!(err, AdbError::Missing), "{err:?}");
    }

    #[tokio::test]
    async fn process_runner_reports_a_program_that_cant_start() {
        // A folder isn't a program.
        let dir = tempfile::tempdir().unwrap();
        let adb = Adb::new(ProcessRunner::new(dir.path()));
        let err = adb.run(&["version"]).await.unwrap_err();
        assert!(matches!(err, AdbError::Spawn(_)), "{err:?}");
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn process_runner_kills_a_hung_process_on_timeout() {
        // `ping -n 30` runs for ~30 s; the runner must give up after 200 ms.
        let runner = ProcessRunner::new("ping");
        let started = std::time::Instant::now();
        let err = runner
            .run(&["-n", "30", "127.0.0.1"], Duration::from_millis(200))
            .await
            .unwrap_err();
        assert!(matches!(err, AdbError::Timeout(_)), "{err:?}");
        assert!(started.elapsed() < Duration::from_secs(5));
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn process_runner_runs_the_fetched_adb() {
        let adb_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("binaries")
            .join("adb-x86_64-pc-windows-msvc.exe");
        let adb = Adb::new(ProcessRunner::new(adb_path));
        assert!(adb.version().await.unwrap().adb.starts_with("1.0."));
    }
}
