## Phase 3: Screenshot pipeline over USB

### What was built

- **`ScreenshotSource` trait** (`app/src-tauri/src/screenshot/mod.rs`): `list`, `stat` and `pull`, so an iPhone source can be added in v2. `AdbSource` implements it with the bundled adb.
- **Watcher** (`listing.rs`, `pipeline.rs`): once a second, one `adb shell` script lists `/sdcard/Pictures/Screenshots`, `/sdcard/DCIM/Screenshots`, `/sdcard/Screenshots` and user-added folders. A missing folder counts as empty. The output ends with `__SHOTHOP_END__`, and output without it is an error, never an empty folder. Only new files get a `stat`.
- **Baseline** per phone serial and per folder. It survives disconnects, so screenshots taken while unplugged are copied after reconnecting (the USB part of FR-06). A folder added later records its existing files instead of copying them.
- **New file**: waits until the size is stable (two `stat` checks 300 ms apart, batched for bursts), then pulls the file to a temp folder, decodes it (PNG, JPEG or WebP) and puts it on the clipboard as PNG + `CF_DIBV5` via `arboard`. It then saves a copy to `Pictures\ShotHop` (never overwrites; can be turned off in the core) and deletes the temp folder. Bursts are processed oldest first, so the newest screenshot ends on the clipboard.
- **Pause/resume**: while paused, new files join the baseline and are never copied.
- **Failures**: a failed pull stops the tick and is retried on the next one. A decode or clipboard failure moves on to the next file. ShotHop gives up on a file after 3 local failures or 10 failed pulls, so one bad file can't block newer ones. A folder-check failure shows only on the second failure in a row, so unplugging doesn't flash an error. adb pull errors have the local temp path (which contains the Windows user name) removed.
- **Events and commands**: `screenshot-copied { file, localPath, time, device, serial, width, height, latencyMs }`, `pipeline-error`, `pipeline-status`; commands `get_pipeline_status` and `set_paused`. Detection-to-clipboard time is logged (a minimal stderr logger until Phase 6).
- **`shothop-dev`** (`src/bin/shothop-dev.rs`, built only with `--features dev-cli`): `watch --once --timeout 15` exits 0 after the first screenshot reaches the clipboard and prints the latency. `simulate` runs the real decode, clipboard and save against a simulated phone with USB-like timing. The NSIS installer script was checked and includes only `shothop.exe`, `adb.exe` and the two DLLs.
- **`scripts/e2e-device.ps1`**: starts `shothop-dev watch --once`, runs `adb shell screencap`, checks that the Windows clipboard holds an image with the screenshot's width and height (`powershell -STA`, `System.Windows.Forms.Clipboard`), prints the latency and cleans up the phone and temp files. `-Iterations 20` repeats the run, and `-Reconnect` adds the `adb reconnect` disconnect test. It exits 1 on any failure. With no phone attached, it prints "No phone connected..." and exits 0.
- **UI**: a card with the last copied file name, time and phone, and a Pause/Resume button. Pipeline problems appear on the card.
- **CI**: extra steps lint and test `shothop-dev` (feature-gated, so the standard gates skip it).

### FRs covered

- [x] FR-10 Copy only screenshots taken after connecting; watch each brand's folders
- [x] FR-11 Put the newest screenshot on the clipboard as an image
- [x] FR-12 Custom screenshot folders (core and `shothop-dev --folder`; the settings UI comes in Phase 5)
- [x] FR-13 Save a copy locally, folder configurable, can be off (core and `--save-dir`/`--no-save`; the settings UI comes in Phase 5)
- [x] FR-16 Pause and resume
- [x] FR-06 (USB part) Copy screenshots taken while disconnected

### Tests added

- Rust: 114 in total (105 unit, 3 integration, 1 real clipboard, 5 dev CLI), plus 1 ignored device test.
  - Unit tests:
    - Marker parsing: cut-off output, adb errors, unreadable folders and stray lines are all errors.
    - Shell quoting and folder normalisation.
    - Folder diffing and the baseline: first look, per phone, per folder, folders added later or created later.
    - Ordering: by mtime, with ties broken by path.
    - Pause: before the first look, during a burst, after resume.
    - Size-stable wait: two matching checks needed, growing files, empty files, files still growing after every check, deleted files.
    - Retries: failed pull, busy clipboard, corrupt image, a file that never pulls.
    - Errors: listing errors shown once and only from the second failure in a row; cleared on recovery or when the phone goes away.
    - Saving: save off, a save that fails, no temp files left behind, Windows-safe names, no overwrites, stale temp cleanup.
    - Local paths scrubbed from pull errors; event JSON shapes.
  - Integration (`tests/pipeline.rs`, fake `ScreenshotSource`):
    - The real run loop picks up a burst with slow writes.
    - Five unplug/replug cycles lose nothing.
    - Soak test: **1,000 simulated screenshots, 0 missed, 0 duplicates**. It mixes random bursts in all three folders, slow writes, unplugs, phone errors, failed listings and failed pulls (409 ticks).
  - `tests/clipboard.rs`: the only test that touches the real Windows clipboard, alone in its own test binary. It does a PNG + bitmap round trip.
- UI: 40 in total, 14 new. They cover the screenshot card in every state, Pause/Resume, a failed pause, pipeline errors, `pipeline-status` events, and the new API wrappers.

### Gate results (local, Windows 11, rustc 1.99.1)

| Gate | Result |
| --- | --- |
| `pnpm install --frozen-lockfile` | pass |
| `pnpm lint` | pass |
| `pnpm test` | pass (40 tests, 5 runs) |
| `cargo fmt --check` | pass |
| `cargo clippy --all-targets -- -D warnings` (with and without `--features dev-cli`) | pass |
| `cargo test` | pass (109 tests, 5 runs; 1 device test ignored) |
| `cargo test --features dev-cli --bin shothop-dev` | pass (5 tests) |
| `pnpm --filter app tauri build --debug --no-bundle` | pass |
| `pnpm --filter site build` | pass |
| `scripts/e2e-device.ps1` | no phone attached: printed the "No phone connected" message and exited 0 |

### End-to-end results

**All latencies below are from simulated runs, not a real phone.** `shothop-dev simulate` uses the real decode, the real Windows clipboard and the real save. The simulated phone takes about 40 ms per adb round trip and pulls at 25 MB/s. The screenshots are 1080x2400 PNGs.

| Build | Runs | Detection to clipboard | Phone saved file to clipboard (includes the wait for the next 1 s check) |
| --- | --- | --- | --- |
| release | 20 | median **493 ms**, p95 503 ms | median **1,041 ms**, p95 1,418 ms |
| debug (image crates optimised) | 5 | median 502 ms, p95 505 ms | median 1,052 ms, p95 1,411 ms |

Target: 2 s median over USB. Real adb transfer times still need to be measured on a phone.

- After a copy, the clipboard holds `PNG, Format17 (DIBV5), Bitmap, DeviceIndependentBitmap`. `System.Windows.Forms.Clipboard.ContainsImage()` reads it back at the right size.
- The debug app starts and shows the new card. Closing it leaves no adb.exe running.
- Device tests were **not run** because no phone was connected: `e2e-device.ps1` 20 times in a row, median latency on hardware, and the `adb reconnect` gap test. They are listed under "Needs a human check" in `docs/PROGRESS.md`.

### Known issues

- The custom folders and "keep copies" switch have no settings UI or persistence until Phase 5.
- The baseline is kept in memory only, so screenshots taken while the app was closed are not copied.
- If a file is still being written after 10 checks (about 3 s) while a newer one is finished, the newer one is copied first.

🤖 Generated with [Claude Code](https://claude.com/claude-code)
