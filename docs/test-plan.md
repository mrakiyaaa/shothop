# ShotHop test plan

The test matrix for v1: every functional (FR) and non-functional (NFR) requirement in [`requirements.md`](requirements.md), the landing page in `web/`, and the hard cases (sleep, phone lock, network changes, two phones, long sessions, very large screenshots, unusual Windows user names).

## How each row is checked

| Mark | Meaning |
|---|---|
| **Automated** | Runs in CI on every PR (`windows-latest`, Windows Server 2025) and locally with the gates in the runbook (B5). Evidence: the test named. |
| **Automated (local)** | Automated, but run by hand because it needs this PC's desktop (a release build, the real clipboard for long, a browser): the script named. |
| **Device-tested** | Run against a real phone by `scripts/e2e-device.ps1` / `scripts/e2e-wifi.ps1` / `cargo test --test device -- --ignored`. **No phone was connected during the build, so no row is device-tested yet**: every such row is also marked "needs a human". |
| **Needs a human** | Needs a phone, a second PC, a person's eyes or hands (scanning a QR code, signing out of Windows, pasting into Office). The steps are in `docs/PROGRESS.md` under "Needs a human check". |

Environments: **Win 11** = the build PC (Windows 11 Pro 26300) and CI; **Win 10** = needs a human (no Windows 10 machine or VM was available). **Phones**: Samsung (One UI) and Huawei (EMUI / HarmonyOS 2-4) need a human; "Sim" = the simulated phone (`screenshot::sim`, `wifi::fake`, `fake-adb`, scripted adb in `tests/faults.rs`).

Where a row says "Win 10, Win 11", the automated part ran on Win 11 only; Win 10 is a human check (the code uses no Windows 11-only API; the WebView2 runtime is the same).

## Functional requirements

| ID | Case | Phone / link | How | Evidence |
|---|---|---|---|---|
| FR-01 | Phone detected within 1.5 s of being plugged in; states waiting / needs Allow / connected / offline | Sim | Automated | `adb::manager` tests (`connect_then_disconnect`, `authorize_flow`, `offline_phone_waits_with_advice`), `adb::devices` parser tests (Samsung, Huawei, unauthorized, offline, Wi-Fi serials, garbage) |
| FR-01 | Real phone's model reported within 2 s of the adb server being up | Samsung, Huawei, USB | Needs a human (device test) | `cargo test --test device -- --ignored` |
| FR-02 | QR pairing: payload format, mDNS discovery, pair then connect, 2-minute timeout, cancel, a new code replaces the old one | Sim (fake phone network) | Automated | `wifi::qr` tests, `wifi::manager::tests::qr_pairing_*`, `a_new_qr_code_replaces_the_old_one` |
| FR-02 | Scan the QR code with a real phone (Android 11+) | Samsung, Huawei, Wi-Fi | Needs a human | PROGRESS "Phase 4: QR pairing on a real phone" |
| FR-02 | Closing the window while a QR code is shown cancels the pairing (the window is destroyed) | Sim | Automated (logic) + Needs a human (click) | `window::tests`, `shell::main_window_destroyed` |
| FR-03 | Pairing code: input checks, wrong code, no mDNS asks for the port | Sim | Automated | `wifi::manager::tests::code_pairing_*`, `wrong_code_shows_the_problem`, `typed_values_are_checked_before_running_adb` |
| FR-03 | Pairing code with a real phone | Samsung, Huawei, Wi-Fi | Needs a human | PROGRESS "Phase 4: pairing-code flow" |
| FR-04 | Cable once: read the Wi-Fi IP (both commands), `adb tcpip 5555`, connect; back to USB | Sim | Automated | `wifi::parse` IP tests, `cable_once_then_back_to_usb`, `cable_once_needs_a_usb_phone` |
| FR-04 | Cable once on Android 10 or older | Any, USB then Wi-Fi | Needs a human (device test) | `scripts/e2e-wifi.ps1` |
| FR-05 | Saved phones stored (newest first, max 10, damaged file = defaults); reconnect at start by mDNS, then last address; USB mode leaves Wi-Fi alone | Sim | Automated | `wifi::saved` tests, `launch_reconnects_to_the_last_phone_by_mdns`, `launch_falls_back_to_the_last_address`, `launch_in_usb_mode_leaves_wifi_alone` |
| FR-05 | Quit while on Wi-Fi, start again: reconnects by itself | Samsung, Huawei, Wi-Fi | Needs a human | PROGRESS "Phase 4: quit ShotHop while connected over Wi-Fi" |
| FR-06 | Unplug / drop and reconnect: screenshots taken in the gap are copied, nothing twice; baseline survives USB/Wi-Fi switches and Wi-Fi port changes | Sim | Automated | `tests/pipeline.rs::disconnect_and_reconnect_cycles_lose_nothing`, `baseline_follows_the_phone_when_its_wifi_port_changes`, `switching_between_usb_and_wifi_keeps_the_baseline`, `tests/soak.rs` |
| FR-06 | Wi-Fi drop: retry every 4 s, reconnect within 10 s of the phone returning, port change | Sim | Automated | `drop_then_reconnect_on_a_new_port`, `reconnects_within_10_seconds_of_the_phone_returning`, `reconnect_backoff` |
| FR-06 | `adb reconnect` and Wireless debugging off/on with a real phone | Samsung, Huawei | Needs a human (device test) | `e2e-device.ps1 -Reconnect`, `e2e-wifi.ps1` |
| FR-07 | Switch USB / Wi-Fi from the window and the tray; errors explained | Sim | Automated | `switching_to_wifi_*`, `preferred_transport_switches_the_active_phone`, `App.test.tsx` tray tests |
| FR-08 | Status card and tray for every state (waiting, needs Allow, connected USB/Wi-Fi, reconnecting, error, adb missing) | Sim | Automated | `StatusCard.test.tsx`, `tray.rs` tests, `adb::manager` tests, `tests/faults.rs::a_missing_adb_says_how_to_fix_it_everywhere` |
| FR-09 | Two phones: the first ready USB phone by default; picker switches; the choice survives an unplug | Sim | Automated | `two_phones_default_to_the_first_ready_usb_phone`, `select_switches_the_active_phone_and_emits`, `chosen_phone_comes_back_after_unplugging`, `DevicePicker.test.tsx` |
| FR-09 | Two real phones connected at once | Samsung + Huawei, USB | Needs a human | PROGRESS "Phase 2: with two phones connected" |
| FR-10 | Only screenshots taken after connecting; every brand folder (Pictures, DCIM, root `Screenshots`); first look records existing files; failed check never looks like an empty folder | Sim | Automated | `pipeline` tests `first_look_records_existing_files_and_copies_nothing`, `failed_listing_is_reported_once_and_never_resets_the_baseline`, `listing` tests |
| FR-10 | Real Samsung and Huawei screenshot folders | Samsung, Huawei | Needs a human | PROGRESS "Phase 3: take real screenshots with the phone's buttons" |
| FR-11 | Newest ends on the clipboard (oldest first in a burst); PNG + bitmap on the real clipboard | Sim + real clipboard | Automated | `burst_is_copied_oldest_first_so_the_newest_ends_on_the_clipboard`, `tests/clipboard.rs`, `tests/soak.rs` (newest last) |
| FR-11 | Busy clipboard: clear message, waits (order kept), gives up after about 10 s | Sim + real clipboard | Automated | `busy_clipboard_waits_so_the_newest_still_ends_on_the_clipboard`, `clipboard_held_for_long_is_given_up_after_about_ten_seconds`, `tests/clipboard_locked.rs` |
| FR-12 | Custom folders: full paths only, watched and baselined when added | Sim | Automated | `custom_folders_are_watched_and_baselined_when_added`, `custom_folders_must_be_full_paths`, `SettingsScreen.test.tsx` |
| FR-13 | Save a copy (configurable, can be off, never overwrites); a failed save still copies and says why (full disk, no permission) | Sim | Automated | `new_screenshot_reaches_the_clipboard_and_the_save_folder`, `saving_can_be_turned_off`, `failed_save_still_copies_and_reports_it`, `save_problems_say_what_to_do`, `save` tests |
| FR-14 | Notification text, preview, chime; each can be off; one per burst | Sim | Automated | `notify` tests |
| FR-14 | Notification and chime seen and heard on screen | Any | Needs a human | PROGRESS "Phase 5: take a screenshot on the phone and check the Windows notification" |
| FR-15 | Last 20 with previews, copy again, show in folder | Sim | Automated | `history_keeps_the_newest_twenty_with_previews`, `copy_again_puts_the_screenshot_back_on_the_clipboard`, `show_in_folder_prefers_the_saved_copy`, `ScreenshotGrid.test.tsx`, `useHistory.test.ts` |
| FR-16 | Pause and resume: screenshots taken while paused are never copied | Sim | Automated | `paused_screenshots_join_the_baseline_and_are_never_copied`, `pausing_before_the_first_look_still_records_the_baseline` |
| FR-17 | Image size 100/75/50% on the clipboard; saved copy keeps the original | Sim | Automated | `shrinks_the_clipboard_image_but_saves_the_original`, `resize` tests |
| FR-17 | Paste a 75%/50% copy into Excel, Word, Teams | Any | Needs a human | PROGRESS "Phase 5: paste a screenshot copied at 75% and 50%" |
| FR-18 | Tray icon states and menu labels | - | Automated | `tray.rs` tests |
| FR-18 | Closing the window keeps ShotHop in the tray (window destroyed, created again on open; tray requests reach the new window) | - | Automated (logic) + Automated (local) | `window::tests`, `App.test.tsx` "opens the screen the tray asked for...", `scripts/perf-idle.ps1` (closes the window, reopens by a second start) |
| FR-18 | Click the tray icon and every menu item; start with Windows after sign-in | - | Needs a human | PROGRESS "Phase 5: tray" and "turn on Start with Windows" |
| FR-19 | adb bundled: sidecar path, DLLs next to it, runs and reports its version; adb missing explained | - | Automated | `sidecar` tests, `tests/faults.rs::a_missing_adb_says_how_to_fix_it_everywhere` |
| FR-19 | Bundled adb runs from a folder whose path has spaces and non-English letters | - | Automated | `tests/unicode_paths.rs` |
| FR-19 | Installed app's adb sees a real phone | Any | Needs a human | PROGRESS "Phase 7: with a phone connected to the installed app" |
| FR-20 | Wizard: every path, back, failures, test screenshot step | Sim | Automated | `wizard.test.ts`, `SetupWizard.test.tsx` |
| FR-20 | Wizard with real Samsung and Huawei phones; real photos | Samsung, Huawei | Needs a human | PROGRESS "Phase 6: run the setup wizard" and "Capture wizard photos" |
| FR-21 | Update checks, banner states, Later, Skip, critical, pre-releases ignored, one notification per version | Sim | Automated | `updater` tests, `UpdateBanner.test.tsx`, `updates` lib tests |
| FR-21 | Signed update served locally: found, downloaded, signature checked; bad signature refused | - | Automated (local) | `scripts/e2e-updater.ps1` |
| FR-21 | Real update from GitHub after a stable release | - | Needs a human | PROGRESS "Phase 7.1: after the first stable release" |
| FR-22 | Export logs: zip contents, nothing personal (real user name and home folder scanned) | - | Automated | `tests/log_export.rs`, `support` and `privacy` tests |
| FR-23 | Wireless debugging reminder once per session; Wi-Fi sessions ended on quit | Sim | Automated | `reminder` tests, `shutdown_ends_wifi_sessions_and_checks`, `WifiReminder.test.tsx`, `App.test.tsx` reminder tests |
| FR-23 | Reminder seen on a real Wi-Fi session | Any | Needs a human | PROGRESS "Phase 6: connect over Wi-Fi, then choose USB" |
| FR-24 | Receiver: bearer token (constant-time), private/link-local peers only, 25 MB cap, PNG/JPEG only (HEIC told to convert), 2 uploads/s, JSON errors, no CORS, port fallback, stops when off | Sim | Automated | `iphone::{token,net,request,server,manager}` tests, `tests/iphone.rs` (14 tests over real HTTP) |
| FR-24 | Pushed screenshot goes through the pipeline: clipboard, history, save folder, paused, corrupt image; Android and iPhone at the same time | Sim | Automated | `a_pushed_screenshot_*` (pipeline), `tests/iphone.rs` |
| FR-24 | Real PNG over HTTP to the real clipboard (1179 x 2556), latency | Sim (shothop-dev) | Automated (local) | `scripts/e2e-iphone-sim.ps1` |
| FR-24 | Real iPhone: shortcut, Back Tap, Local Network permission, Windows Firewall prompt, paste into Excel | iPhone 14 Pro | Needs a human | PROGRESS "Phase 11" items |
| FR-25 | Pairing QR payload, QR shown/hidden after first contact, reset pairing, status states, QR 1 with and without a shortcut link (guide QR is the normal state), wizard iPhone path | Sim | Automated | `IphoneSetup.test.tsx`, `ResetIphonePairing.test.tsx`, `iphone.test.ts`, `SettingsScreen.test.tsx`, `SetupWizard.test.tsx`, `wizard.test.ts`, `App.test.tsx`, `pairing_*` Rust tests |

## Non-functional requirements

| Area | Case | How | Evidence |
|---|---|---|---|
| Speed | Phone save to clipboard: 2 s USB / 3 s Wi-Fi median | Automated (local), simulated: median 1,041 ms (release, 1080 x 2400) | `shothop-dev simulate`; `docs/benchmarks.md` |
| Speed | Real phone: 20 in a row, median 2 s USB / 3 s Wi-Fi | Needs a human (device test) | `e2e-device.ps1 -Iterations 20 -Release`, `e2e-wifi.ps1 -Iterations 20 -Release` |
| Resources | Idle CPU under 2%, memory under 150 MB (tray); window opens fast | Automated (local), simulated phone | `scripts/perf-idle.ps1`; numbers in `docs/benchmarks.md` |
| Resources | Same with a real phone attached | Needs a human | PROGRESS "Phase 5: re-run perf-idle sampling with a real phone" |
| Reliability | 100-shot session: 0 missed | Automated (soak covers it 100 times over) | `tests/pipeline.rs::soak_1000_*`, `tests/soak.rs` |
| Reliability | 10,000 shots with random disconnects, USB/Wi-Fi switches, failed listings and pulls, busy clipboard: 0 missed, 0 duplicates, heap growth under 1% | Automated | `tests/soak.rs::soak_10000_screenshots_with_random_disconnects` |
| Reliability | 100 real screenshots in one session | Needs a human (device test) | `e2e-device.ps1 -Iterations 100 -Release` |
| Reliability | Laptop sleep and resume: adb server restarts, phone found again, screenshots taken during sleep copied | Automated (logic: adb failure then recovery; gap screenshots) + Needs a human (real sleep) | `adb_failure_shows_error_and_recovers`, `disconnect_and_reconnect_cycles_lose_nothing`; human: sleep the laptop with the phone attached, take a screenshot while asleep, wake it |
| Reliability | Phone locked (screen off) and phone rebooted before unlock (storage not ready: folders missing) | Automated (logic) + Needs a human | `deleted_screenshots_are_forgotten_so_the_baseline_stays_small` (a missing folder keeps its baseline, so nothing old is copied when it's back); human: lock the phone for 5 minutes, unlock, take a screenshot |
| Reliability | Wi-Fi network change (laptop or phone moves network, DHCP gives a new IP, port changes) | Automated (port/IP change via mDNS) + Needs a human | `drop_then_reconnect_on_a_new_port`; human: switch the laptop to the phone's hotspot and back |
| Reliability | Very large screenshots: tall scrolling screenshot (1080 x 16,000) copied; an image too large to decode given up with a message | Automated | `a_tall_scrolling_screenshot_is_copied`, `an_image_too_big_to_decode_is_given_up_with_a_message` |
| Reliability | Fault injection: adb crashes mid-pull, adb killed, adb missing, disk full on the save folder, clipboard held by another app, corrupt image: clear message, recovery, no crash | Automated | `tests/faults.rs`, `tests/clipboard_locked.rs`, `save_problems_say_what_to_do`, `failed_save_still_copies_and_reports_it`, `corrupt_screenshot_is_given_up_after_three_tries` |
| Reliability | Windows user name with spaces or non-English letters: temp, save and history folders, adb's folder, log redaction | Automated | `tests/unicode_paths.rs`, `privacy` tests |
| Reliability | Real Windows account named like "Jörg Müller" or "张 伟": install, copy a screenshot | Needs a human | Install the release under such an account and run `e2e-device.ps1` |
| Install | Per-user NSIS installer (no admin), Start menu shortcut, silent install/uninstall keeps settings; portable zip | Automated (release run) + Needs a human (Win 10, SmartScreen) | `release.yml` run, Phase 7 silent install; PROGRESS "Phase 7: on a PC without developer tools" |
| Privacy | No network except the update check, GitHub and (only when Receive from iPhone is on) the local iPhone receiver, which refuses non-private peers and never logs the token or image data; no telemetry; logs and exports hold no user name, home folder, computer name or image data | Automated | `privacy` tests, `tests/log_export.rs`, strict CSP (`tauri.conf.json`) |
| Security | No secrets in the repo; updater signatures required; webview has no shell/updater/log permission | Automated (review + CI) | `capabilities/default.json`, `requireSignedVersion`, `e2e-updater.ps1` (bad signature refused) |
| Security | Signed installer when a certificate exists | Needs a human (certificate) | `docs/releasing.md` |
| Compatibility | Pasted image in Excel, Word, Teams, Outlook, browser tools | Automated (clipboard formats) + Needs a human | `tests/clipboard.rs`; PROGRESS "Phase 3: paste a copied screenshot into Excel..." |
| Accessibility | Keyboard use (focus, Shift+F10 on a recent screenshot), dialogs and switches labelled | Automated | component tests (`ScreenshotGrid`, `PairDialog`, `SettingsScreen`) |
| Accessibility | 125% and 150% scaling, dark mode, keyboard only on the real window | Needs a human | PROGRESS "Phase 5: set Windows display scaling" |

## Landing page (`web/`)

| Case | How | Evidence |
|---|---|---|
| Download button: latest stable, beta fallback, no release, API failure, drafts ignored | Automated | `download-button.test.tsx`, `releases.test.ts` |
| Changelog parser: headings, lists, links (only http/https/site paths), HTML stays text | Automated | `changelog.test.ts`, `markdown.test.tsx` |
| Every page loads with no console errors, internal links work, 404 page, SEO files, no cookies, FAQ by keyboard, iPhone section and "New in 1.1" card | Automated | `web/e2e/smoke.spec.ts` (Playwright, system Chrome, also in CI) |
| Lighthouse 95+ (performance, accessibility, best practices, SEO) on Home and Setup, mobile and desktop, light and dark | Automated (local) | `pnpm --filter web lighthouse` (last: 100 in all four) |
| Deployed on Vercel, Open Graph preview, real download link after the first published release, phone and 125%/150% reading | Needs a human | PROGRESS "Phase 8" items |

## Not covered on purpose

- macOS and Linux (out of scope). iPhone is covered from v1.1 (FR-24, FR-25) through a Shortcut, not a USB or adb path.
- HarmonyOS NEXT: has no adb; the troubleshooting panel says so (needs a human to confirm on a device).
