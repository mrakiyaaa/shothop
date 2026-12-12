//! Integration tests for the screenshot pipeline against a simulated phone:
//! bursts, slow writes, disconnects, and a 1,000-screenshot soak test.

// Inside a `cfg(test)` module so clippy treats the helpers as test code
// (`allow-unwrap-in-tests` in clippy.toml).
#[cfg(test)]
mod pipeline {
    use std::collections::{HashMap, HashSet};
    use std::path::PathBuf;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use shothop_lib::adb::{Device, DeviceState, Transport};
    use shothop_lib::screenshot::sim::{MemoryClipboard, SimulatedSource, tag_pixel, tagged_png};
    use shothop_lib::screenshot::{DEFAULT_FOLDERS, Pipeline, PipelineConfig, PipelineEvent};

    fn phone(serial: &str) -> Device {
        Device {
            serial: serial.into(),
            state: DeviceState::Device,
            transport: Transport::Usb,
            model: Some("Pixel 8".into()),
            product: None,
        }
    }

    struct Rig {
        pipeline: Arc<Pipeline<SimulatedSource, MemoryClipboard>>,
        source: SimulatedSource,
        clipboard: MemoryClipboard,
        events: Arc<Mutex<Vec<PipelineEvent>>>,
        temp_root: PathBuf,
        _dir: tempfile::TempDir,
    }

    fn rig(save: bool) -> Rig {
        let dir = tempfile::tempdir().unwrap();
        let temp_root = dir.path().join("temp");
        std::fs::create_dir_all(&temp_root).unwrap();
        let save_dir = save.then(|| dir.path().join("ShotHop"));
        let config = PipelineConfig {
            stable_interval: Duration::ZERO,
            temp_root: Some(temp_root.clone()),
            ..PipelineConfig::new(save_dir)
        };
        let source = SimulatedSource::new();
        let clipboard = MemoryClipboard::new();
        let events = Arc::new(Mutex::new(Vec::new()));
        let sink = events.clone();
        let pipeline = Arc::new(Pipeline::new(
            source.clone(),
            clipboard.clone(),
            config,
            move |e: &PipelineEvent| sink.lock().unwrap().push(e.clone()),
        ));
        Rig {
            pipeline,
            source,
            clipboard,
            events,
            temp_root,
            _dir: dir,
        }
    }

    impl Rig {
        fn copied_files(&self) -> Vec<String> {
            self.events
                .lock()
                .unwrap()
                .iter()
                .filter_map(|e| match e {
                    PipelineEvent::Copied(c) => Some(c.file.clone()),
                    _ => None,
                })
                .collect()
        }

        fn temp_is_empty(&self) -> bool {
            std::fs::read_dir(&self.temp_root).unwrap().next().is_none()
        }
    }

    /// The real run loop picks up a burst written while it's running, with
    /// slow writes, and copies each once, oldest first.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn run_loop_copies_a_burst_with_slow_writes() {
        let r = rig(true);
        let folder = DEFAULT_FOLDERS[0];
        r.source
            .add(&format!("{folder}/old.png"), tagged_png(8, 8, 0));
        let run = tokio::spawn({
            let p = r.pipeline.clone();
            async move { p.run(Duration::from_millis(10), || Some(phone("A"))).await }
        });
        // Let the first look record old.png.
        tokio::time::sleep(Duration::from_millis(50)).await;

        for i in 1..=5u32 {
            let path = format!("{folder}/Screenshot_{i}.png");
            if i % 2 == 0 {
                r.source.add_growing(&path, tagged_png(8, 8, i), 3);
            } else {
                r.source.add(&path, tagged_png(8, 8, i));
            }
        }

        let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
        while r.clipboard.images().len() < 5 && tokio::time::Instant::now() < deadline {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
        r.pipeline.stop().await;
        run.await.unwrap();

        let tags: Vec<[u8; 4]> = r.clipboard.images().iter().map(|i| i.first_pixel).collect();
        let mut expected: Vec<[u8; 4]> = (1..=5).map(tag_pixel).collect();
        // Order: oldest first within each tick; every file exactly once.
        let mut sorted = tags.clone();
        sorted.sort();
        expected.sort();
        assert_eq!(sorted, expected, "each screenshot exactly once");
        assert_eq!(
            *tags.last().unwrap(),
            tag_pixel(5),
            "the newest ends on the clipboard"
        );
        assert!(r.temp_is_empty());
    }

    /// A phone unplugged and plugged back in several times: everything taken
    /// during the gaps is copied after reconnecting.
    #[tokio::test]
    async fn disconnect_and_reconnect_cycles_lose_nothing() {
        let r = rig(false);
        let folder = DEFAULT_FOLDERS[1];
        let a = phone("A");
        r.pipeline.tick(Some(&a)).await;

        let mut n = 0u32;
        for _cycle in 0..5 {
            // Connected: one screenshot.
            n += 1;
            r.source
                .add(&format!("{folder}/s{n:03}.jpg"), tagged_png(2, 2, n));
            r.pipeline.tick(Some(&a)).await;
            // Unplugged: the phone vanishes from adb, but the device list hasn't caught up yet.
            r.source.set_connected(false);
            r.pipeline.tick(Some(&a)).await;
            // Device list catches up: no phone.
            r.pipeline.tick(None).await;
            // Two screenshots taken while unplugged.
            for _ in 0..2 {
                n += 1;
                r.source
                    .add(&format!("{folder}/s{n:03}.jpg"), tagged_png(2, 2, n));
            }
            r.source.set_connected(true);
            r.pipeline.tick(Some(&a)).await;
        }

        let expected: Vec<String> = (1..=n).map(|i| format!("s{i:03}.jpg")).collect();
        assert_eq!(r.copied_files(), expected);
        assert_eq!(r.pipeline.status().last_error, None);
    }

    /// A tiny deterministic random number generator (no extra crates, same run every time).
    struct Lcg(u64);

    impl Lcg {
        fn next(&mut self) -> u32 {
            self.0 = self
                .0
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (self.0 >> 33) as u32
        }

        fn below(&mut self, n: u32) -> u32 {
            self.next() % n
        }
    }

    /// Soak test: 1,000 screenshots in random bursts across all folders, with
    /// slow writes, unplugs, failed listings and failed pulls. 0 missed, 0 duplicates.
    #[tokio::test]
    async fn soak_1000_screenshots_none_missed_none_duplicated() {
        const TOTAL: u32 = 1000;
        let r = rig(true);
        let a = phone("A");
        let mut rng = Lcg(0x5107_4057);
        let mut created: Vec<String> = Vec::new();
        let mut tag_of: HashMap<String, u32> = HashMap::new();

        // Files already there are never copied.
        for i in 0..20 {
            r.source.add(
                &format!("{}/old_{i}.png", DEFAULT_FOLDERS[(i % 3) as usize]),
                tagged_png(2, 2, 0),
            );
        }
        r.pipeline.tick(Some(&a)).await;

        let mut ticks = 0u32;
        let mut unplugged = false;
        let mut consecutive_pull_failures = 0;
        while (created.len() as u32) < TOTAL || ticks < 5 {
            ticks += 1;
            if (created.len() as u32) < TOTAL {
                let burst = rng.below(6).min(TOTAL - created.len() as u32);
                for _ in 0..burst {
                    let n = created.len() as u32 + 1;
                    let folder = DEFAULT_FOLDERS[rng.below(3) as usize];
                    let name = format!("{folder}/Screenshot_{n:05}.png");
                    let bytes = tagged_png(2, 2, n);
                    if rng.below(4) == 0 {
                        r.source.add_growing(&name, bytes, 1 + rng.below(3));
                    } else {
                        r.source.add(&name, bytes);
                    }
                    tag_of.insert(name.clone(), n);
                    created.push(name);
                }
            } else {
                // Drain: everything connected and working.
                unplugged = false;
                r.source.set_connected(true);
            }

            if (created.len() as u32) < TOTAL {
                match rng.below(20) {
                    0 => unplugged = !unplugged,
                    1 => r.source.fail_next_lists(1),
                    2 if consecutive_pull_failures < 2 => {
                        consecutive_pull_failures += 1;
                        r.source.fail_next_pulls(1);
                    }
                    3 => r.source.set_connected(false),
                    _ => {
                        consecutive_pull_failures = 0;
                        r.source.set_connected(true);
                    }
                }
            }
            r.pipeline
                .tick(if unplugged { None } else { Some(&a) })
                .await;
        }

        let copied = r.copied_files();
        let unique: HashSet<&String> = copied.iter().collect();
        assert_eq!(unique.len(), copied.len(), "duplicates were copied");
        let created_names: HashSet<String> = created
            .iter()
            .map(|p| p.rsplit('/').next().unwrap().to_owned())
            .collect();
        let copied_names: HashSet<String> = copied.iter().cloned().collect();
        let missed: Vec<&String> = created_names.difference(&copied_names).collect();
        assert!(
            missed.is_empty(),
            "missed {} screenshots: {missed:?}",
            missed.len()
        );
        assert_eq!(copied.len() as u32, TOTAL);
        assert!(
            !copied.iter().any(|f| f.starts_with("old_")),
            "an old file was copied"
        );

        // Every clipboard image matches a created screenshot, each once.
        let tags: HashSet<[u8; 4]> = r.clipboard.images().iter().map(|i| i.first_pixel).collect();
        assert_eq!(tags.len() as u32, TOTAL);
        assert!(tag_of.values().all(|&n| tags.contains(&tag_pixel(n))));
        assert!(r.temp_is_empty(), "temporary files were left behind");
        println!("soak: {TOTAL} screenshots, {ticks} ticks, 0 missed, 0 duplicates");
    }
}
