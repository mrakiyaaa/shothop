## Phase 5: App shell

### What was built

- **Tray** (`tray.rs`, `shell.rs`): a status icon drawn from the app icon (grey = waiting, green dot = connected, amber = paused, red = error), a tooltip, left-click opens the window, and a menu: status line, Pause/Resume copying, Switch to Wi-Fi / USB (uses `set_connection_mode`), Pair new phone, Open ShotHop, Settings, Quit. Closing the window hides it to the tray. Tray updates are posted to the main thread and skipped when nothing changed, so they can't deadlock the quit sequence.
- **Single instance** (`tauri-plugin-single-instance`): a second launch focuses the window (unless started with `--minimized`).
- **Main window** (400 x 560): status card with a Connect / Disconnect Wi-Fi / Stop reconnecting button, the USB/Wi-Fi switch, Pair, Pause, and a grid of the last 20 screenshots. Click a thumbnail to copy it again; right-click (or Shift+F10) shows it in Explorer. The browser's own right-click menu is hidden outside text fields.
- **History** (core): the last 20 screenshots of the session, with 200 px JPEG previews sent as `data:` URLs and the originals kept in the app's cache folder (emptied on start and quit), so "copy again" works with saving off.
- **Notifications** (`notify.rs`): "Screenshot copied / Press Ctrl+V to paste." with a preview image, via `tauri-winrt-notification`, plus a soft synthesized chime via `rodio`. Each can be turned off; a burst gets one announcement.
- **Settings** (`settings.rs`, `settings.json` in `tauri-plugin-store`): keep copies and save folder (folder picker), sound, notifications, start with Windows (`tauri-plugin-autostart`, starts `--minimized`), image size 100/75/50% (applied to the clipboard image before copying; saved copies keep the original), extra phone folders. Validated in Rust, applied live to the pipeline.
- **Strict CSP** for the webview (deferred from Phase 1). Checked on the release build over the WebView2 debug port: the app loads with no CSP errors and outside `fetch` is blocked.
- **Tooling**: `fake-adb` (dev-only bin: one simulated phone), `scripts/perf-idle.ps1` (idle CPU/memory check), `pnpm --filter app screens` (renders `docs/screens/` with Playwright and the system Edge).

See `docs/DECISIONS.md` for the reasons (notification library, sound, history storage, tray drawing, CSP, perf method).

### FRs covered

- [x] FR-07 Switch between USB and Wi-Fi at any time (window and tray)
- [x] FR-14 Sound and notification with thumbnail on each copy, each can be off (real toast not checked by a human yet)
- [x] FR-15 Last 20 screenshots in the window; click to copy again
- [x] FR-17 Optional image shrinking before copying
- [x] FR-18 Runs in the system tray; optional start with Windows
- [x] FR-12 / FR-13 settings UI (custom folders, save folder, keep copies)

### Tests added

- Rust: 208 lib tests (up from 176) plus 9 dev-bin tests: image scaling (sizes, colour accuracy, no aliasing, sharp edges), previews, history (20 newest, files deleted, copy again, show in folder, no history folder, shrink clipboard but not saved copy), settings (defaults, camelCase, damaged files, validation, apply to pipeline, persistence across restarts, failed saves), tray view (every state, precedence, labels, tooltip length, distinct icons), notifier (text, chime shape, switches, burst limit), fake adb.
- UI: 108 tests (up from 67): `SettingsScreen`, `ScreenshotGrid`, `ConnectionButton`/`connectionAction`, `StatusCard` actions, `addToHistory`, context-menu blocker, API wrappers, and App flows (history grid + events, copy again, show in folder, settings persistence across a remount, tray actions and errors, Wi-Fi disconnect).

### Gate results

All B5 gates pass locally: install, lint, UI tests, `cargo fmt --check`, clippy with and without `dev-cli`, `cargo test`, dev-bin tests, debug app build, site build. `e2e-device.ps1` skipped (no phone).

### Performance (simulated phone, release build, 2 min each)

| Run | Own CPU avg | Own working set | WebView2 total working set |
|---|---|---|---|
| Window open | 0.05% | 33.9 MB | 407.6 MB |
| Tray only | 0.07% | 28.6 MB | 405.1 MB |

Details in `docs/benchmarks.md`.

### End-to-end results

No phone connected: device tests not run; listed under "Needs a human check". The release app was run against the simulated phone and showed "Simulated Phone / Connected over USB" and the settings screen.

### Known issues

- WebView2's processes add ~370 MB of (partly shared) working set; ShotHop's own process is ~30 MB. Trimming WebView2 while hidden is a Phase 9 candidate.
- Notifications from builds run in `target\` show as "Windows PowerShell" until the installer (Phase 7) registers the app id.

🤖 Generated with [Claude Code](https://claude.com/claude-code)
