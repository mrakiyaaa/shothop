# ShotHop build progress
RUN: ACTIVE
CURRENT: Phase 8

Device tests: NOT RUNNING. On 2026-12-12 `adb devices -l` listed no phone and Windows showed no Android USB device. Every device check is skipped and listed under "Needs a human check".

| Phase | Status | PR | Merged | Notes |
|---|---|---|---|---|
| 1 Foundation | DONE | #1 | 2026-12-12 | Gates pass locally and in CI (Windows). Dev app shows bundled adb 1.0.41 (Platform-Tools 37.0.3). CI rustc 1.100 uses the new Cargo build-dir layout (test exes in `target/debug/build/<pkg>/<hash>/`). |
| 2 Device layer | DONE | #2 | 2026-12-12 | Gates pass locally and in CI. Polls `adb devices -l` every 1.5 s; app starts the adb server on launch and stops it on exit. Tailwind v4 + shadcn/ui set up. Device test not run (no phone). |
| 3 Screenshot pipeline | DONE | #3 | 2026-12-12 | Gates pass locally and in CI. Simulated (no phone): detection to clipboard median 493 ms, phone save to clipboard median 1,041 ms (release, 1080x2400). Soak: 1,000 simulated shots, 0 missed, 0 duplicates. `shothop-dev` needs `--features dev-cli`. Device tests not run (no phone). |
| 4 Wi-Fi | DONE | #4 | 2026-12-12 | Gates pass locally and in CI. QR, pairing-code and cable-once flows, saved phones, reconnect every 4 s (15 s after 2 min), USB/Wi-Fi switch; tested against a fake phone network. Baseline now keyed by `ro.serialno` (survives Wi-Fi port changes). `adb mdns check`/`services` work with the bundled adb (docs/device-notes.md). Device tests not run (no phone). |
| 5 App shell | DONE | #5 | 2026-12-12 | Gates pass locally and in CI. Tray (status icons, menu), single instance, start with Windows (`--minimized`), settings (`settings.json`), notifications with preview + chime, last-20 grid with copy again, image size 100/75/50%, strict CSP. Idle (simulated phone, release): own CPU 0.05-0.07%, own memory 29-34 MB; WebView2 total ~405 MB working set (docs/benchmarks.md). Device tests not run (no phone). |
| 6 Wizard, help and safety | DONE | #6 | 2026-12-12 | Gates pass locally and in CI. First-run wizard (state machine; USB/Wi-Fi; Samsung, Huawei, other; test screenshot with paste check; `setupDone` in settings.json, hidden with `--minimized`), Help/troubleshooting, Wireless debugging reminder (banner + notification, once per session), rotating logs (`tauri-plugin-log`, scrubbed by `privacy::Redactor`), Export logs zip. Wizard pictures are placeholders. Device tests not run (no phone). |
| 7 Packaging and release | DONE | #7 | 2026-12-12 | Gates pass locally and in CI. Version 0.1.0-beta.1 (one source: `tauri.conf.json`, `pnpm version:set`); new icon from `icons/icon.svg`. NSIS per-user installer + portable zip; updater (`tauri-plugin-updater`, Rust-driven, checks at start + daily, asks first, stops adb before installing, `requireSignedVersion`). Release run 49014402700 green; draft pre-release `v0.1.0-beta.1` holds installer, `.sig`, portable zip, `latest.json`, `SHA256SUMS.txt` (checksums verified). Silent `/S` install of the draft installer: per user, Start menu shortcut, app ran with bundled adb working (log), silent uninstall kept settings. Local updater test: prompt shown, then Install and restart updated 0.0.1 to 0.1.0-beta.1 with settings kept. Updater key pair: `%USERPROFILE%\.shothop-keys\` (outside the repo; also in secrets `TAURI_SIGNING_PRIVATE_KEY`, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`). Code signing skipped (no certificate). |
| 7.1 Update banner | DONE | #8 | 2026-12-13 | Gates pass locally and in CI. Built on Phase 7's Rust updater: checks at start + every 6 h + Check for updates (Settings > About, tray); banner Update now (download + signature check) / What's new (notes from latest.json, Skip this version) / Later (24 h); Restart now installs; Try again + release page on errors; `[critical]` notes can't be put off; tray "Update available (X)"; one notification per version; choices in `updates.json`; pre-releases ignored. latest.json now carries the tag message + changes. `scripts/e2e-updater.ps1`: good signature verified, other-key and tampered bundles refused (local server, throwaway key, nothing installed). |
| 8 Landing page (Next.js) | TODO | | | |
| 9 Hardening | TODO | | | |
| 10 v1.0 release candidate | TODO | | | |

## Needs a human check
- No phone was connected at the start of the run, so all device tests (Phases 2–5, 10) are unverified on real hardware.
- Phase 1: no device checks in this phase. Optional: run `pnpm dev` with a phone plugged in to confirm the bundled adb loads its DLLs on another PC.
- Phase 2: with a phone connected and USB debugging allowed, run `cd app/src-tauri && cargo test --test device -- --ignored` (the core must report the phone's real model within 2 s of the adb server being up).
- Phase 2: plug in a phone with `pnpm dev` running and check the status card: "Waiting for you to tap Allow" until you tap Allow, then the model and "USB"; unplugging returns to "No phone connected".
- Phase 2: with two phones connected, check the "Phone to use" picker switches the active phone.
- Phase 2: confirm on Samsung and Huawei phones that `adb devices -l` output matches the parser's samples (model names, `usb:` field).
- Phase 3: with a phone connected, run `powershell -NoProfile -ExecutionPolicy Bypass -File scripts/e2e-device.ps1 -Iterations 20 -Reconnect -Release`: 20 passes in a row, median latency 2 s or less, and the disconnect (`adb reconnect`) test copies the screenshot taken during the gap. Only simulated latencies were measured.
- Phase 3: take real screenshots with the phone's buttons on Samsung (One UI) and Huawei (EMUI/HarmonyOS) and check `pnpm dev` copies each one; confirm their screenshot folders are among the watched ones (`/sdcard/Pictures/Screenshots`, `/sdcard/DCIM/Screenshots`, `/sdcard/Screenshots`).
- Phase 3: paste a copied screenshot into Excel, Word, Teams and Outlook and check it lands as a picture (the clipboard holds PNG + bitmap formats; checked only with the Windows Forms clipboard API).
- Phase 3: unplug the phone, take two screenshots, plug it back in and check both are copied (newest last on the clipboard).
- Phase 4: QR pairing on a real phone (Android 11+): Pair over Wi-Fi > QR code, scan with Wireless debugging > Pair device with QR code; the phone should connect and appear as a saved phone. If nothing happens, check Windows Firewall allows `adb.exe` on the private network (mDNS).
- Phase 4: pairing-code flow on a real phone: Pair over Wi-Fi > Pairing code with the IP:port and 6-digit code from "Pair device with pairing code"; check it connects, or asks for the port and then connects.
- Phase 4: with a phone on USB and on the same Wi-Fi, run `powershell -NoProfile -ExecutionPolicy Bypass -File scripts/e2e-wifi.ps1 -Iterations 20 -Release`: cable-once setup, screenshots over Wi-Fi (median 3 s or less), drop and reconnect within 10 s, then USB mode restored.
- Phase 4: turn Wireless debugging off and on again (the port changes) and check ShotHop shows "Reconnecting..." and then reconnects, and copies a screenshot taken in the gap.
- Phase 4: quit ShotHop while connected over Wi-Fi and start it again: it should reconnect to the last phone on its own; after "USB" in the mode switch it shouldn't.
- Phase 5: with a phone connected and the full app running (`pnpm dev` or the release build), run `powershell -NoProfile -ExecutionPolicy Bypass -File scripts/e2e-device.ps1`; it should still pass. Not run (no phone).
- Phase 5: re-run `scripts/perf-idle.ps1`-style sampling with a real phone attached (start the release app, leave it idle 2 minutes, sample with `Get-Process`): idle CPU under 2% and memory under 150 MB. Only a simulated phone was measured (docs/benchmarks.md).
- Phase 5: take a screenshot on the phone and check the Windows notification ("Screenshot copied. Press Ctrl+V to paste.") shows the preview, and the chime plays; turn each off in Settings and check it stops. In builds run from `target\` the notification comes from "Windows PowerShell"; the installed app (Phase 7) should show "ShotHop".
- Phase 5: tray: check the icon changes (grey waiting, green dot connected, amber paused, red error), left-click opens the window, and every menu item works (Pause/Resume, Switch to Wi-Fi/USB, Pair new phone, Open, Settings, Quit). Closing the window keeps ShotHop in the tray; starting it again focuses the window.
- Phase 5: turn on Start with Windows, sign out and in: ShotHop starts in the tray without opening the window.
- Phase 5: set Windows display scaling to 125% and 150% and check the window and tray icon look right; use the whole window with the keyboard only (Tab, Enter, Space, Shift+F10 on a recent screenshot).
- Phase 5: paste a screenshot copied at 75% and 50% image size into Excel, Word and Teams; check it's smaller and still sharp.
- Phase 6: Capture wizard photos: replace the 12 placeholder SVGs in `app/src/assets/wizard/` with real phone screenshots (Samsung One UI, Huawei EMUI/HarmonyOS 2-4, a Pixel or other Android); the README there lists each one.
- Phase 6: run the setup wizard with a real Samsung and a real Huawei phone, over USB and over Wi-Fi (Settings > Run setup again): check each phone step matches the phone's menus, the connect step turns green, and "Take a screenshot now" confirms the copy; press Ctrl+V in the paste box and in Excel. Not run (no phone).
- Phase 6: connect over Wi-Fi, then choose USB (or Disconnect Wi-Fi): the "Turn off Wireless debugging" banner appears once; Don't remind me again turns it off (Settings > Wi-Fi). Connect over Wi-Fi again and quit from the tray: a Windows notification reminds you (only if not reminded earlier in the session). Not run (no phone).
- Phase 6: Settings > Export logs: save the zip, open it and check `about.txt` and `logs/` hold nothing personal (automated test scans for the user name and home folder; a human look is still worthwhile).
- Phase 6: HarmonyOS NEXT: confirm a HarmonyOS NEXT phone is not offered adb (as the troubleshooting text says), and whether HarmonyOS 2-4 models show Wireless debugging.
- Phase 7: back up `%USERPROFILE%\.shothop-keys\` (updater private key and password) somewhere safe: if it's lost, installed copies can never update again.
- Phase 7: review the draft release `v0.1.0-beta.1` (pre-release) and publish it when ready; publishing is a human step. Betas don't auto-update (GitHub's "latest" skips pre-releases); the first published stable release is what the updater will offer.
- Phase 7: with the installed app and a phone, take a screenshot and check the notification shows "ShotHop" as the sender (installed app id `com.lakshitha.shothop`). Not run (no phone).
- Phase 7: with a phone connected to the installed app, check screenshots copy and the bundled adb sees the phone from `%LOCALAPPDATA%\ShotHop` (only `adb version`/`start-server` were checked, via the log).
- Phase 7: on a PC without developer tools (and on Windows 10), install the beta: SmartScreen warns (unsigned) with "More info > Run anyway"; the install needs no admin; the uninstaller's "Delete the application data" box removes settings.
- Phase 7: after a stable release is published, check a real update from GitHub end to end (only a local server was used).
- Phase 7: optional code signing: add `WINDOWS_CERTIFICATE` and `WINDOWS_CERTIFICATE_PASSWORD` secrets (docs/releasing.md).
- Phase 7.1: after the first stable (non-pre-release) release is published, check the real update path from GitHub with an installed older copy: banner within 6 hours or at next start, tray "Update available (X)", one Windows notification (not repeated after a restart), What's new shows the notes, Update now shows progress, Restart now reopens the new version with settings kept. Only a local server was used (`scripts/e2e-updater.ps1`).
- Phase 7.1: look at the update banner states at 125% and 150% scaling and in dark mode (rendered in `docs/screens/main-update-*.png` at 100% light only).

## Blocked
- (none)
