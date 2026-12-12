## What this changes

<!-- A short summary of the change and why. -->

## Requirements touched

<!-- Tick every FR this PR implements or changes (see docs/requirements.md). -->

- [ ] FR-01 Connect over USB; detect the phone when plugged in
- [ ] FR-02 Pair over Wi-Fi by QR code
- [ ] FR-03 Pair over Wi-Fi with the 6-digit code
- [ ] FR-04 Cable-once Wi-Fi setup (Android 10 and older)
- [ ] FR-05 Remember paired phones; reconnect on start
- [ ] FR-06 Reconnect after a drop; copy screenshots taken while disconnected
- [ ] FR-07 Switch between USB and Wi-Fi
- [ ] FR-08 Connection status
- [ ] FR-09 Pick the active phone
- [ ] FR-10 Copy only new screenshots; watch each brand's folders
- [ ] FR-11 Newest screenshot on the clipboard as an image
- [ ] FR-12 Custom screenshot folders
- [ ] FR-13 Save a copy locally
- [ ] FR-14 Sound and notification
- [ ] FR-15 Last 20 screenshots; click to copy again
- [ ] FR-16 Pause and resume
- [ ] FR-17 Optional image shrinking
- [ ] FR-18 System tray; start with Windows
- [ ] FR-19 adb bundled
- [ ] FR-20 First-run wizard
- [ ] FR-21 Update check
- [ ] FR-22 Export logs
- [ ] FR-23 Wireless debugging reminder; end Wi-Fi sessions on exit
- [ ] None (tooling, docs or refactor)

## Checks

- [ ] `pnpm lint` and `pnpm test` pass
- [ ] `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass in `app/src-tauri`
- [ ] Tests added or updated for this change
- [ ] Tested on a real phone (model / Android version / USB or Wi-Fi):
