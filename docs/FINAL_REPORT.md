# ShotHop v1.0 release candidate: final report

Date: 2026-12-13. Version 1.0.0 on `master`. All phases (1 to 7, 7.1, 8, 9, 10) are merged.

## Read this before releasing

**Do not publish the `v1.0.0` draft that exists now.** It was built before the last two fixes. Its `latest.json` notes mention the critical-update marker, so the app would treat 1.0.0 as an update that can't be postponed. PR #12 fixes this on `master`. Rebuild the draft (PowerShell, repo root):

```powershell
gh release delete v1.0.0 --yes
git push origin :refs/tags/v1.0.0
git tag -d v1.0.0
git switch master; git pull --ff-only origin master
git tag -a v1.0.0 -m "ShotHop 1.0.0"
git push origin v1.0.0
gh run watch
gh release view v1.0.0
```

The rebuilt draft should hold `ShotHop_1.0.0_x64-setup.exe`, its `.sig`, `ShotHop_1.0.0_x64-portable.zip`, `latest.json` and `SHA256SUMS.txt`. Check that no line in the `notes` of `latest.json` starts with `[critical]`.

## What was not verified

- **No phone was ever connected.** Everything to do with a phone was tested against simulated phones only.
- **The 1.0.0 installer was not install-tested.** The silent install and uninstall test was last run on 0.1.0-beta.1 (Phase 7).
- **The last CI runs** (PR #12 and this report) were not waited for. The owner watches them.
- Windows 10 was not tested.

## Requirements

"Pass" means verified without needing real hardware. "Needs a human" means the automated evidence passes with a simulated phone, but the real behaviour is unchecked. Totals: **8 pass, 23 need a human, 0 fail**.

| ID | Requirement | Result | Evidence |
|---|---|---|---|
| FR-01 | USB detection | Needs a human | `adb::manager` and `adb::devices` tests |
| FR-02 | QR pairing | Needs a human | `wifi::qr` tests, `wifi::manager::tests::qr_pairing_*` |
| FR-03 | Pairing code | Needs a human | `wifi::manager::tests::code_pairing_*` |
| FR-04 | Cable-once Wi-Fi setup | Needs a human | `cable_once_then_back_to_usb`, `wifi::parse` tests |
| FR-05 | Remember and reconnect | Needs a human | `wifi::saved` tests, `launch_reconnects_to_the_last_phone_by_mdns` |
| FR-06 | Reconnect after a drop | Needs a human | `tests/pipeline.rs`, `tests/soak.rs`, `drop_then_reconnect_on_a_new_port` |
| FR-07 | Switch USB / Wi-Fi | Needs a human | `switching_between_usb_and_wifi_keeps_the_baseline`, tray tests |
| FR-08 | Connection status | Needs a human | `StatusCard.test.tsx`, `tray.rs` tests |
| FR-09 | Choose among phones | Needs a human | `DevicePicker.test.tsx`, `select_switches_the_active_phone_and_emits` |
| FR-10 | Only new screenshots, brand folders | Needs a human | `first_look_records_existing_files_and_copies_nothing` |
| FR-11 | Newest on the clipboard | Needs a human | `tests/clipboard.rs`, `tests/clipboard_locked.rs` |
| FR-12 | Custom folders | Needs a human | `custom_folders_are_watched_and_baselined_when_added` |
| FR-13 | Save a local copy | Pass | `save` tests, `saving_can_be_turned_off` |
| FR-14 | Sound and notification | Needs a human | `notify` tests |
| FR-15 | Last 20 screenshots | Pass | `history_keeps_the_newest_twenty_with_previews`, `ScreenshotGrid.test.tsx` |
| FR-16 | Pause and resume | Pass | `paused_screenshots_join_the_baseline_and_are_never_copied` |
| FR-17 | Image shrinking | Pass | `resize` tests, `shrinks_the_clipboard_image_but_saves_the_original` |
| FR-18 | Tray and start with Windows | Needs a human | `tray.rs` and `window` tests |
| FR-19 | Bundled adb | Needs a human | `sidecar` tests, `tests/unicode_paths.rs`, Phase 7 install log |
| FR-20 | First-run wizard | Needs a human | `wizard.test.ts`, `SetupWizard.test.tsx` |
| FR-21 | Update banner | Needs a human | `updater` tests, `UpdateBanner.test.tsx`, `scripts/e2e-updater.ps1` |
| FR-22 | Export logs | Pass | `tests/log_export.rs`, `privacy` tests |
| FR-23 | Wireless debugging reminder | Needs a human | `reminder` tests, `WifiReminder.test.tsx` |
| NFR Speed | 2 s USB, 3 s Wi-Fi | Needs a human | Simulated only (below) |
| NFR Resources | CPU under 2%, memory under 150 MB | Pass in the tray | `scripts/perf-idle.ps1`, simulated phone |
| NFR Reliability | No missed screenshots | Needs a human | 10,000-shot soak: 0 missed, 0 duplicates |
| NFR Install | Per-user installer, portable zip | Needs a human | Phase 7 beta install test; `release.yml` |
| NFR Privacy | No telemetry, nothing leaves the PC | Pass | `privacy` tests, `tests/log_export.rs`, strict CSP |
| NFR Security | No secrets, signed updates | Pass | `e2e-updater.ps1` refuses bad signatures; installer unsigned (no certificate) |
| NFR Compatibility | Pastes into Office and browsers | Needs a human | `tests/clipboard.rs` (formats only) |
| NFR Accessibility | Keyboard, 125% and 150% scaling | Needs a human | Component tests |

## Benchmarks

| Measure | Value |
|---|---|
| Latency, phone save to clipboard (simulated, median) | about 1.0 s |
| Latency over USB or Wi-Fi on a real phone | **Not measured** |
| Idle, window closed to tray | 34.4 MB working set, 5.5 MB private, 0.06% CPU |
| Idle, window open | about 110 MB private, about 400 MB summed working set (mostly WebView2) |
| Soak | 10,000 shots, 0 missed, 0 duplicates, heap +0.20% |

The 150 MB memory target is met with the window closed. With it open, the summed working set is well over. Details: [benchmarks.md](benchmarks.md).

## Open issues

| Severity | Issue |
|---|---|
| High | The existing `v1.0.0` draft is stale (see the top of this report). The code is fixed. |
| Medium | The installer is unsigned, so SmartScreen warns. |
| Medium | Setup steps don't mention Samsung Auto Blocker, which may block USB debugging (unverified). |
| Low | A phone set up with "Use cable once" keeps listening on the network until it restarts. |
| Low | Quitting ShotHop stops a shared adb server, for example Android Studio's. |
| Low | Clicking the update notification does nothing. |

No GitHub issues are filed for these.

## Changes outside the code

- GitHub private vulnerability reporting was turned on (Phase 1).
- Secrets `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` were set (Phase 7).
- The repo was already public before the build. Its visibility was not changed.
- Vercel is already connected to the repo (not by the agent), so merges to `master` deploy the site. `shothop.lakshitha.me` answered HTTP 200 during Phase 10.
- A `v0.1.0-beta.1` draft pre-release also exists.

## Human launch checklist

1. Back up `%USERPROFILE%\.shothop-keys\`. Without it, installed copies can never update.
2. Rebuild the `v1.0.0` draft with the commands above.
3. Test with real Samsung and Huawei phones, over USB and Wi-Fi.
4. Install the 1.0.0 installer yourself, then review and publish the draft.
5. Confirm you want the repo public. The updater needs it.
6. Check the Vercel site and domain, including the download button after publishing.
7. Post the landing page link.

## Needs a human check

Copied from [PROGRESS.md](PROGRESS.md). Some early items are overtaken: Vercel is already connected.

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
- Phase 8: stop the Astro dev server (`astro dev`, started outside the build run) and delete the leftover empty `site/` folder; `site/` is already removed from git.
- Phase 8: connect the repo to Vercel following `docs/deploying-web.md` (Root Directory `web`; optional `GITHUB_TOKEN` and `SITE_URL`); check the deployed pages and the Open Graph preview when sharing the link.
- Phase 8: after the first release is published (not a draft), check the site's download button shows its version and size and links to the installer (within an hour, or after a redeploy); today only the fallback link to GitHub Releases can show, because the only release is a draft. The latest-release path is covered by Vitest with a fake GitHub API.
- Phase 8: replace the demo placeholder on the home page with a real recording (`web/src/components/demo-placeholder.tsx`; see `docs/deploying-web.md`).
- Phase 8: read the landing page and setup guide on a phone and at 125%/150% Windows scaling (checked here at 1280 px light and 390 px dark, and by Lighthouse mobile/desktop).
- Phase 9: close ShotHop's window and open it again from the tray icon, the tray menu (Open, Settings, Pair new phone, Check for updates) and by starting ShotHop again: the window should come back in about half a second at the same place, on the asked screen. Only the second-start path was checked automatically (`scripts/perf-idle.ps1`). Check also with a monitor unplugged between closing and opening (it should open centred).
- Phase 9: with a phone attached, sleep the laptop, take a screenshot while it sleeps, wake it: ShotHop finds the phone again and copies the screenshot (see `docs/test-plan.md`, Reliability rows).
- Phase 9: lock the phone for 5 minutes and restart it; after unlocking, take a screenshot: only the new one is copied, no old ones.
- Phase 9: move the laptop to another Wi-Fi network (for example the phone's hotspot) and back while connected over Wi-Fi: ShotHop reconnects.
- Phase 9: run a 100-shot session on a real phone: `powershell -NoProfile -ExecutionPolicy Bypass -File scripts/e2e-device.ps1 -Iterations 100 -Release`.
- Phase 9: under a Windows account whose name has spaces or non-English letters (for example "Jörg Müller"), install ShotHop and copy a screenshot (automated tests cover the folders and adb's install path, not a real account or `adb pull` to such a path).
- Phase 9: on Windows 10, run the main flows (install, connect, copy, tray, update banner); only Windows 11 was tested.
