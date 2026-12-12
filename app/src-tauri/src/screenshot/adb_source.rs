//! [`ScreenshotSource`] for Android phones, through the bundled adb.

use std::path::Path;

use super::listing::{list_script, parse_list, parse_stat, stat_script};
use super::{FileInfo, Listing, ScreenshotSource, SourceError};
use crate::adb::Adb;

/// Reads screenshots from an Android phone with `adb shell` and `adb pull`.
#[derive(Clone)]
pub struct AdbSource {
    adb: Adb,
}

impl AdbSource {
    pub fn new(adb: Adb) -> Self {
        Self { adb }
    }

    /// Runs one shell script on the phone. The exit code is ignored: the
    /// scripts end with a marker the parsers check instead.
    async fn shell(&self, device: &str, script: &str) -> Result<String, SourceError> {
        let out = self.adb.run(&["-s", device, "shell", script]).await?;
        if out.stdout.trim().is_empty() && !out.stderr.trim().is_empty() {
            return Err(SourceError::Failed(out.stderr.trim().to_owned()));
        }
        Ok(out.stdout)
    }
}

impl ScreenshotSource for AdbSource {
    async fn list(&self, device: &str, folders: &[String]) -> Result<Listing, SourceError> {
        parse_list(&self.shell(device, &list_script(folders)).await?)
    }

    async fn stat(&self, device: &str, paths: &[String]) -> Result<Vec<FileInfo>, SourceError> {
        if paths.is_empty() {
            return Ok(Vec::new());
        }
        parse_stat(&self.shell(device, &stat_script(paths)).await?)
    }

    async fn pull(&self, device: &str, path: &str, dest: &Path) -> Result<(), SourceError> {
        let dest = dest.to_str().ok_or_else(|| {
            SourceError::Failed("the temporary folder path isn't valid text".into())
        })?;
        match self.adb.run_ok(&["-s", device, "pull", path, dest]).await {
            Ok(_) => Ok(()),
            // adb's messages can quote the local path, which contains the
            // Windows user name; errors reach the UI and logs, so drop it.
            Err(e) => Err(SourceError::Failed(
                e.to_string().replace(dest, "the temporary file"),
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use super::*;
    use crate::adb::AdbError;
    use crate::adb::client::{AdbRunner, BoxFuture};
    use crate::adb::sidecar::AdbOutput;

    type Calls = Arc<Mutex<Vec<Vec<String>>>>;

    struct Canned {
        output: AdbOutput,
        calls: Calls,
    }

    impl AdbRunner for Canned {
        fn run<'a>(
            &'a self,
            args: &'a [&'a str],
            _timeout: Duration,
        ) -> BoxFuture<'a, Result<AdbOutput, AdbError>> {
            self.calls
                .lock()
                .unwrap()
                .push(args.iter().map(|a| (*a).to_owned()).collect());
            let out = self.output.clone();
            Box::pin(async move { Ok(out) })
        }
    }

    fn source(code: i32, stdout: &str, stderr: &str) -> (AdbSource, Calls) {
        let calls = Calls::default();
        let adb = Adb::new(Canned {
            output: AdbOutput {
                code: Some(code),
                stdout: stdout.into(),
                stderr: stderr.into(),
            },
            calls: calls.clone(),
        });
        (AdbSource::new(adb), calls)
    }

    #[tokio::test]
    async fn list_runs_one_shell_call_for_all_folders() {
        let (src, calls) = source(0, "@HW1234\n>/sdcard/A\nx.png\n__SHOTHOP_END__\n", "");
        let folders = vec!["/sdcard/A".to_owned(), "/sdcard/B".to_owned()];
        let listing = src.list("SER", &folders).await.unwrap();
        assert_eq!(listing.paths, ["/sdcard/A/x.png"]);
        assert_eq!(listing.phone_id.as_deref(), Some("HW1234"));
        let calls = calls.lock().unwrap();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0][..3], ["-s", "SER", "shell"]);
        assert!(calls[0][3].contains("'/sdcard/A' '/sdcard/B'"));
    }

    #[tokio::test]
    async fn adb_error_is_never_an_empty_folder() {
        let (src, _) = source(1, "", "error: device 'SER' not found");
        let err = src
            .list("SER", &["/sdcard/A".to_owned()])
            .await
            .unwrap_err();
        assert_eq!(
            err,
            SourceError::Failed("error: device 'SER' not found".into())
        );

        // Even a "successful" call that lost its output is an error.
        let (src, _) = source(0, "", "");
        assert!(src.list("SER", &["/sdcard/A".to_owned()]).await.is_err());
    }

    #[tokio::test]
    async fn stat_of_nothing_makes_no_call() {
        let (src, calls) = source(0, "", "");
        assert!(src.stat("SER", &[]).await.unwrap().is_empty());
        assert!(calls.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn pull_passes_both_paths() {
        let (src, calls) = source(0, "1 file pulled", "");
        src.pull("SER", "/sdcard/A/x y.png", Path::new("C:/t/x y.png"))
            .await
            .unwrap();
        assert_eq!(
            calls.lock().unwrap()[0],
            ["-s", "SER", "pull", "/sdcard/A/x y.png", "C:/t/x y.png"]
        );
    }

    #[tokio::test]
    async fn pull_errors_never_show_the_local_path() {
        let (src, _) = source(
            1,
            "",
            "adb: error: cannot create 'C:/Users/Jane Doe/AppData/Local/Temp/shothop-1/x.png': Permission denied",
        );
        let err = src
            .pull(
                "SER",
                "/x.png",
                Path::new("C:/Users/Jane Doe/AppData/Local/Temp/shothop-1/x.png"),
            )
            .await
            .unwrap_err()
            .to_string();
        assert!(!err.contains("Jane"), "{err}");
        assert!(err.contains("cannot create 'the temporary file'"), "{err}");
    }

    #[tokio::test]
    async fn failed_pull_is_an_error() {
        let (src, _) = source(1, "", "adb: error: failed to stat remote object");
        assert!(
            src.pull("SER", "/x.png", Path::new("C:/t/x.png"))
                .await
                .is_err()
        );
    }
}
