//! Soak test: 10,000 simulated screenshots with random disconnects, switches
//! between USB and Wi-Fi (a new adb serial each time), failed listings,
//! failed pulls, a busy clipboard and slow writes. 0 missed, 0 duplicates,
//! and the heap doesn't grow (under 1%) between the early and the late part
//! of the run.
//!
//! The phone keeps only its latest screenshots (older ones are deleted as
//! a user would), so a growing heap would be ShotHop's, not the phone's.
//! The test's own bookkeeping is allocated before the run and never grows.
//! Heap use is counted by the `cap` allocator wrapper; this file is its own
//! test binary, so nothing else runs in it.

#[global_allocator]
static HEAP: cap::Cap<std::alloc::System> = cap::Cap::new(std::alloc::System, usize::MAX);

#[cfg(test)]
mod soak {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::time::Duration;

    use shothop_lib::adb::{Device, DeviceState, Transport};
    use shothop_lib::screenshot::sim::{SimulatedSource, tagged_png};
    use shothop_lib::screenshot::{
        ClipboardSink, DEFAULT_FOLDERS, Pipeline, PipelineConfig, PipelineEvent,
    };

    use super::HEAP;

    const TOTAL: u32 = 10_000;
    /// Screenshots the phone keeps; older ones are deleted.
    const KEEP_ON_PHONE: u32 = 40;
    /// Heap is compared between these two stretches of the run.
    const EARLY: (u32, u32) = (2_000, 3_000);
    const LATE: (u32, u32) = (9_000, TOTAL);

    /// Counts per screenshot number, allocated once.
    #[derive(Clone)]
    struct Counts(Arc<Vec<AtomicU32>>);

    impl Counts {
        fn new() -> Self {
            Self(Arc::new((0..=TOTAL).map(|_| AtomicU32::new(0)).collect()))
        }
        fn add(&self, n: u32) {
            if let Some(c) = self.0.get(n as usize) {
                c.fetch_add(1, Ordering::SeqCst);
            }
        }
        fn get(&self, n: u32) -> u32 {
            self.0[n as usize].load(Ordering::SeqCst)
        }
    }

    /// A clipboard that counts which screenshot it got (from the tagged
    /// first pixel) and can be busy, without keeping anything.
    #[derive(Clone)]
    struct CountingClipboard {
        counts: Counts,
        busy: Arc<AtomicU32>,
        last: Arc<AtomicU32>,
    }

    impl ClipboardSink for CountingClipboard {
        fn set_image(&self, image: &image::RgbaImage) -> Result<(), String> {
            if self
                .busy
                .try_update(Ordering::SeqCst, Ordering::SeqCst, |b| b.checked_sub(1))
                .is_ok()
            {
                return Err("the clipboard is in use by another app".into());
            }
            let [a, b, c, _] = image.get_pixel(0, 0).0;
            let tag = u32::from_be_bytes([0, a, b, c]);
            self.counts.add(tag);
            self.last.store(tag, Ordering::SeqCst);
            Ok(())
        }
    }

    /// The number in `Screenshot_00042.png`, without allocating.
    fn number(file: &str) -> Option<u32> {
        file.strip_prefix("Screenshot_")?
            .strip_suffix(".png")?
            .parse()
            .ok()
    }

    fn path(n: u32) -> String {
        format!(
            "{}/Screenshot_{n:05}.png",
            DEFAULT_FOLDERS[(n % 3) as usize]
        )
    }

    /// A tiny deterministic random number generator (same run every time).
    struct Lcg(u64);

    impl Lcg {
        fn below(&mut self, n: u32) -> u32 {
            self.0 = self
                .0
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            ((self.0 >> 33) as u32) % n
        }
    }

    fn median(samples: &mut [usize]) -> usize {
        samples.sort_unstable();
        samples[samples.len() / 2]
    }

    #[tokio::test]
    async fn soak_10000_screenshots_with_random_disconnects() {
        let temp = tempfile::tempdir().unwrap();
        let source = SimulatedSource::new();
        source.set_phone_id(Some("R5CT1234ABC"));
        let clip_counts = Counts::new();
        let copied_counts = Counts::new();
        let clipboard = CountingClipboard {
            counts: clip_counts.clone(),
            busy: Arc::default(),
            last: Arc::default(),
        };
        let errors = Arc::new(AtomicU32::new(0));
        let config = PipelineConfig {
            stable_interval: Duration::ZERO,
            temp_root: Some(temp.path().to_owned()),
            ..PipelineConfig::new(None)
        };
        let pipeline = Pipeline::new(source.clone(), clipboard.clone(), config, {
            let copied = copied_counts.clone();
            let errors = errors.clone();
            move |e: &PipelineEvent| match e {
                PipelineEvent::Copied(c) => copied.add(number(&c.file).unwrap_or(0)),
                PipelineEvent::Error(_) => {
                    errors.fetch_add(1, Ordering::SeqCst);
                }
                _ => {}
            }
        });

        // Old screenshots on the phone are never copied (number 0).
        for i in 0..6 {
            source.add(
                &format!("{}/old_{i}.png", DEFAULT_FOLDERS[i % 3]),
                tagged_png(2, 2, 0),
            );
        }
        let usb = |serial: &str| Device {
            serial: serial.into(),
            state: DeviceState::Device,
            transport: Transport::Usb,
            model: Some("SM S918B".into()),
            product: None,
        };
        let mut serial_no = 0u32;
        let mut phone = usb("R5CT1234ABC");
        pipeline.tick(Some(&phone)).await;

        let mut rng = Lcg(0x0051_0740_5710_0000);
        let mut created = 0u32;
        let mut deleted = 0u32;
        let mut unplugged = false;
        let mut pull_failures_in_a_row = 0;
        let mut early = Vec::with_capacity(4_096);
        let mut late = Vec::with_capacity(4_096);
        let mut ticks = 0u32;
        let mut drained = 0;

        while created < TOTAL || drained < 5 {
            ticks += 1;
            if created < TOTAL {
                for _ in 0..rng.below(4).min(TOTAL - created) {
                    created += 1;
                    let bytes = tagged_png(2, 2, created);
                    if rng.below(5) == 0 {
                        source.add_growing(&path(created), bytes, 1 + rng.below(2));
                    } else {
                        source.add(&path(created), bytes);
                    }
                }
                match rng.below(25) {
                    0 => unplugged = !unplugged,
                    1 => source.fail_next_lists(1),
                    2 if pull_failures_in_a_row < 2 => {
                        pull_failures_in_a_row += 1;
                        source.fail_next_pulls(1);
                    }
                    3 => source.set_connected(false),
                    4 => clipboard.busy.store(1 + rng.below(2), Ordering::SeqCst),
                    5 => {
                        // Back over Wi-Fi (or USB) with a new adb serial: the
                        // baseline follows the phone's hardware serial.
                        serial_no += 1;
                        phone = if serial_no % 2 == 1 {
                            usb(&format!("192.168.1.20:{}", 37_000 + serial_no % 1_000))
                        } else {
                            usb("R5CT1234ABC")
                        };
                    }
                    _ => {
                        pull_failures_in_a_row = 0;
                        source.set_connected(true);
                    }
                }
            } else {
                // Drain: connected and working.
                unplugged = false;
                source.set_connected(true);
                drained += 1;
            }

            pipeline
                .tick(if unplugged { None } else { Some(&phone) })
                .await;

            // The phone keeps only its latest screenshots: delete the older
            // ones once they've been copied.
            while deleted + KEEP_ON_PHONE < created && copied_counts.get(deleted + 1) > 0 {
                deleted += 1;
                source.remove(&path(deleted));
            }

            let heap = HEAP.allocated();
            if (EARLY.0..EARLY.1).contains(&created) {
                early.push(heap);
            } else if (LATE.0..LATE.1).contains(&created) {
                late.push(heap);
            }
        }

        let mut missed = Vec::new();
        let mut duplicated = Vec::new();
        for n in 1..=TOTAL {
            match copied_counts.get(n) {
                0 => missed.push(n),
                1 => {}
                _ => duplicated.push(n),
            }
            assert_eq!(
                clip_counts.get(n),
                copied_counts.get(n),
                "clipboard vs events for {n}"
            );
        }
        assert!(missed.is_empty(), "missed {}: {missed:?}", missed.len());
        assert!(
            duplicated.is_empty(),
            "duplicated {}: {duplicated:?}",
            duplicated.len()
        );
        assert_eq!(copied_counts.get(0), 0, "an old screenshot was copied");
        assert_eq!(
            clipboard.last.load(Ordering::SeqCst),
            TOTAL,
            "the newest isn't on the clipboard"
        );
        assert!(std::fs::read_dir(temp.path()).unwrap().next().is_none());

        let early_heap = median(&mut early);
        let late_heap = median(&mut late);
        let growth = (late_heap as f64 - early_heap as f64) / early_heap as f64 * 100.0;
        println!(
            "soak: {TOTAL} screenshots, {ticks} ticks, {} errors recovered from, \
             0 missed, 0 duplicates; heap median {early_heap} B early, {late_heap} B late \
             ({growth:+.2}%)",
            errors.load(Ordering::SeqCst)
        );
        assert!(
            growth < 1.0,
            "heap grew {growth:.2}% ({early_heap} -> {late_heap} B)"
        );
    }
}
