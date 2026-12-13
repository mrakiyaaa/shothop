//! Fault injection: adb crashing in the middle of a pull, adb missing, and
//! a corrupt screenshot, through the real `Adb` client and `AdbSource`.
//! Each must give a clear message and recover, never crash. (A busy
//! clipboard is in `clipboard_locked.rs`; a full save folder and images too
//! large to decode are unit tests in `screenshot/pipeline.rs`.)

#[cfg(test)]
mod faults {
    use std::collections::HashMap;
    use std::path::{Path, PathBuf};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use shothop_lib::adb::client::{AdbRunner, BoxFuture};
    use shothop_lib::adb::sidecar::AdbOutput;
    use shothop_lib::adb::{
        Adb, AdbError, ConnectionState, Device, DeviceManager, DeviceState, ProcessRunner,
        Transport,
    };
    use shothop_lib::screenshot::sim::{MemoryClipboard, tag_pixel, tagged_png};
    use shothop_lib::screenshot::{AdbSource, Pipeline, PipelineConfig, PipelineEvent};

    const FOLDER: &str = "/sdcard/Pictures/Screenshots";

    fn phone() -> Device {
        Device {
            serial: "R5CT1234".into(),
            state: DeviceState::Device,
            transport: Transport::Usb,
            model: Some("SM S918B".into()),
            product: None,
        }
    }

    /// What the fake adb does for `adb pull` of one file.
    #[derive(Clone, Copy)]
    enum Pull {
        /// Writes the whole file and exits 0.
        Works,
        /// Writes half the file, then dies with an access violation and no message.
        CrashesHalfway,
        /// Is killed (no exit code) before writing anything.
        Killed,
    }

    type Shared<T> = Arc<Mutex<T>>;

    /// A phone behind a scripted adb: answers the watcher's shell scripts
    /// from its file list and runs pulls as told.
    #[derive(Clone, Default)]
    struct ScriptedAdb {
        files: Shared<Vec<(String, Vec<u8>)>>,
        pulls: Shared<HashMap<String, Vec<Pull>>>,
        /// Paths of the local files pulls wrote to.
        written: Shared<Vec<PathBuf>>,
    }

    impl ScriptedAdb {
        fn add(&self, name: &str, bytes: Vec<u8>) {
            self.files
                .lock()
                .unwrap()
                .push((format!("{FOLDER}/{name}"), bytes));
        }

        /// The next pulls of `name` behave like `plan`, then they work.
        fn plan(&self, name: &str, plan: Vec<Pull>) {
            self.pulls
                .lock()
                .unwrap()
                .insert(format!("{FOLDER}/{name}"), plan);
        }

        fn answer(&self, args: &[&str]) -> AdbOutput {
            let ok = |stdout: String| AdbOutput {
                code: Some(0),
                stdout,
                stderr: String::new(),
            };
            let files = self.files.lock().unwrap().clone();
            match args {
                ["-s", _, "shell", script] if script.starts_with("echo \"@") => {
                    let mut out = format!("@R5CT1234\n>{FOLDER}\n");
                    for (path, _) in &files {
                        out.push_str(path.rsplit('/').next().unwrap());
                        out.push('\n');
                    }
                    ok(out + "__SHOTHOP_END__\n")
                }
                ["-s", _, "shell", script] if script.starts_with("stat ") => {
                    let mut out = String::new();
                    for (i, (path, bytes)) in files.iter().enumerate() {
                        if script.contains(path.as_str()) {
                            out += &format!("{} {} {path}\n", bytes.len(), 1_765_000_000 + i);
                        }
                    }
                    ok(out + "__SHOTHOP_END__\n")
                }
                ["-s", _, "pull", path, dest] => {
                    let bytes = files
                        .iter()
                        .find(|(p, _)| p == path)
                        .map(|(_, b)| b.clone())
                        .unwrap();
                    let step = {
                        let mut pulls = self.pulls.lock().unwrap();
                        let plan = pulls.entry((*path).to_owned()).or_default();
                        if plan.is_empty() {
                            Pull::Works
                        } else {
                            plan.remove(0)
                        }
                    };
                    let dest = Path::new(dest);
                    self.written.lock().unwrap().push(dest.to_owned());
                    match step {
                        Pull::Works => {
                            std::fs::write(dest, &bytes).unwrap();
                            ok(format!("{path}: 1 file pulled\n"))
                        }
                        Pull::CrashesHalfway => {
                            std::fs::write(dest, &bytes[..bytes.len() / 2]).unwrap();
                            AdbOutput {
                                code: Some(-1_073_741_819),
                                stdout: String::new(),
                                stderr: String::new(),
                            }
                        }
                        Pull::Killed => AdbOutput {
                            code: None,
                            stdout: String::new(),
                            stderr: String::new(),
                        },
                    }
                }
                _ => AdbOutput {
                    code: Some(1),
                    stdout: String::new(),
                    stderr: format!("error: unexpected call {args:?}"),
                },
            }
        }
    }

    impl AdbRunner for ScriptedAdb {
        fn run<'a>(
            &'a self,
            args: &'a [&'a str],
            _timeout: Duration,
        ) -> BoxFuture<'a, Result<AdbOutput, AdbError>> {
            let out = self.answer(args);
            Box::pin(async move { Ok(out) })
        }
    }

    type Events = Arc<Mutex<Vec<PipelineEvent>>>;

    fn pipeline_with(
        adb: Adb,
        temp_root: &Path,
    ) -> (
        Pipeline<AdbSource, MemoryClipboard>,
        MemoryClipboard,
        Events,
    ) {
        let clipboard = MemoryClipboard::new();
        let events: Events = Arc::default();
        let sink = events.clone();
        let config = PipelineConfig {
            stable_interval: Duration::from_millis(1),
            temp_root: Some(temp_root.to_owned()),
            ..PipelineConfig::new(None)
        };
        let pipeline = Pipeline::new(AdbSource::new(adb), clipboard.clone(), config, move |e| {
            sink.lock().unwrap().push(e.clone())
        });
        (pipeline, clipboard, events)
    }

    fn errors(events: &Events) -> Vec<String> {
        events
            .lock()
            .unwrap()
            .iter()
            .filter_map(|e| match e {
                PipelineEvent::Error(e) => Some(e.message.clone()),
                _ => None,
            })
            .collect()
    }

    fn is_empty(dir: &Path) -> bool {
        std::fs::read_dir(dir).unwrap().next().is_none()
    }

    #[tokio::test]
    async fn adb_crashing_mid_pull_is_explained_cleaned_up_and_retried() {
        let dir = tempfile::tempdir().unwrap();
        let scripted = ScriptedAdb::default();
        let (pipeline, clipboard, events) = pipeline_with(Adb::new(scripted.clone()), dir.path());
        let phone = phone();
        pipeline.tick(Some(&phone)).await;

        scripted.add("Screenshot_1.png", tagged_png(40, 30, 1));
        scripted.add("Screenshot_2.png", tagged_png(40, 30, 2));
        scripted.plan("Screenshot_1.png", vec![Pull::CrashesHalfway, Pull::Killed]);

        // Crash: nothing copied, the half-written file is gone, a clear message.
        assert!(pipeline.tick(Some(&phone)).await.is_empty());
        let errs = errors(&events);
        assert_eq!(
            errs,
            ["Couldn't copy Screenshot_1.png from the phone: \
              adb stopped unexpectedly (exit code -1073741819)"]
        );
        assert!(
            is_empty(dir.path()),
            "the half-written pull was left behind"
        );
        assert!(
            !errs[0].contains(&dir.path().to_string_lossy().to_string()),
            "the message shows a local path"
        );

        // Killed on the next try.
        assert!(pipeline.tick(Some(&phone)).await.is_empty());
        assert!(errors(&events)[1].ends_with("adb was stopped before it finished"));
        assert!(is_empty(dir.path()));

        // adb works again: both copied, oldest first, once each.
        let copied = pipeline.tick(Some(&phone)).await;
        let names: Vec<&str> = copied.iter().map(|c| c.file.as_str()).collect();
        assert_eq!(names, ["Screenshot_1.png", "Screenshot_2.png"]);
        let tags: Vec<[u8; 4]> = clipboard.images().iter().map(|i| i.first_pixel).collect();
        assert_eq!(tags, [tag_pixel(1), tag_pixel(2)]);
        assert_eq!(pipeline.status().last_error, None, "the error was cleared");
        assert!(pipeline.tick(Some(&phone)).await.is_empty());
        assert!(is_empty(dir.path()));
        // Every pull wrote inside the temporary folder ShotHop made.
        assert!(
            scripted
                .written
                .lock()
                .unwrap()
                .iter()
                .all(|p| p.starts_with(dir.path()))
        );
    }

    #[tokio::test]
    async fn a_corrupt_screenshot_from_adb_is_given_up_and_the_next_one_copied() {
        let dir = tempfile::tempdir().unwrap();
        let scripted = ScriptedAdb::default();
        let (pipeline, clipboard, events) = pipeline_with(Adb::new(scripted.clone()), dir.path());
        let phone = phone();
        pipeline.tick(Some(&phone)).await;

        scripted.add("Screenshot_bad.png", b"\x89PNG\r\n\x1a\n garbage".to_vec());
        scripted.add("Screenshot_good.png", tagged_png(8, 8, 9));
        let mut copied = Vec::new();
        for _ in 0..3 {
            copied.extend(pipeline.tick(Some(&phone)).await);
        }
        assert_eq!(copied.len(), 1);
        assert_eq!(copied[0].file, "Screenshot_good.png");
        assert_eq!(clipboard.images().len(), 1);
        let errs = errors(&events);
        assert!(
            errs[0].starts_with(
                "Couldn't copy Screenshot_bad.png: the screenshot isn't a readable image"
            ),
            "{errs:?}"
        );
        assert!(
            errs.last()
                .unwrap()
                .ends_with("ShotHop gave up on Screenshot_bad.png.")
        );
        assert!(is_empty(dir.path()));
    }

    #[tokio::test]
    async fn a_missing_adb_says_how_to_fix_it_everywhere() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("adb.exe");
        let adb = Adb::new(ProcessRunner::new(&missing));

        // The status card.
        let statuses = Arc::new(Mutex::new(Vec::new()));
        let sink = statuses.clone();
        let devices =
            DeviceManager::new(adb.clone(), move |s| sink.lock().unwrap().push(s.clone()));
        let err = devices.refresh().await.unwrap_err();
        assert!(matches!(err, AdbError::Missing), "{err:?}");
        let status = devices.status();
        assert_eq!(status.state, ConnectionState::Error);
        assert_eq!(
            status.message,
            "ShotHop's adb.exe is missing. An antivirus may have removed it; \
             reinstall ShotHop to get it back."
        );

        // The version line and the screenshot watcher.
        assert!(matches!(adb.version().await, Err(AdbError::Missing)));
        let temp = tempfile::tempdir().unwrap();
        let (pipeline, _clipboard, events) = pipeline_with(adb, temp.path());
        for _ in 0..2 {
            assert!(pipeline.tick(Some(&phone())).await.is_empty());
        }
        let errs = errors(&events);
        assert_eq!(errs.len(), 1, "{errs:?}");
        assert!(errs[0].contains("adb.exe is missing"), "{errs:?}");
    }
}
