//! Real-device tests. They need an authorized Android phone and are skipped by
//! default. Run with: `cargo test --test device -- --ignored`

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use shothop_lib::adb::manager::POLL_INTERVAL;
use shothop_lib::adb::{Adb, ConnectionState, DeviceManager, ProcessRunner};

fn fetched_adb() -> Adb {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("binaries")
        .join("adb-x86_64-pc-windows-msvc.exe");
    Adb::new(ProcessRunner::new(path))
}

#[tokio::test]
#[ignore = "needs a phone connected with USB debugging allowed"]
async fn device_core_reports_the_real_model_within_2_s() {
    let adb = fetched_adb();
    // A cold server start takes about 2 s on its own; the 2 s budget is for
    // the core to see the phone once adb is up.
    adb.start_server().await.unwrap();

    let manager = Arc::new(DeviceManager::new(adb, |_| {}));
    let started = Instant::now();
    let task = tokio::spawn({
        let manager = manager.clone();
        async move { manager.run(POLL_INTERVAL).await }
    });

    let mut status = manager.status();
    while started.elapsed() < Duration::from_secs(2) {
        status = manager.status();
        if status.state == ConnectionState::Connected {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    task.abort();
    // Don't leave an adb server running after the test.
    fetched_adb().kill_server().await.unwrap();

    assert_eq!(status.state, ConnectionState::Connected, "{status:?}");
    let model = status.active.and_then(|d| d.model);
    assert!(
        model.as_deref().is_some_and(|m| !m.trim().is_empty()),
        "no model reported: {model:?}"
    );
    println!(
        "Saw {} in {} ms",
        model.unwrap_or_default(),
        started.elapsed().as_millis()
    );
}
