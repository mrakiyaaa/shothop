## Phase 6: Wizard, help and safety

### What was built

- **First-run setup wizard** (`SetupWizard.tsx` over a pure state machine in `lib/wizard.ts`): Welcome > USB or Wi-Fi > Samsung (One UI), Huawei (EMUI, HarmonyOS 2-4) or other Android > phone steps with pictures > connect (live status from the core; Wi-Fi reuses the Phase 4 pairing dialog and saved phones; spots a phone on the other connection and offers to switch) > "Take a screenshot now" (confirmed when the core reports a newer `lastCopied`, i.e. after the clipboard write, plus a paste box to try Ctrl+V; resume if paused; 60 s timeout with Try again and help; can be skipped) > Done. Back on every step, Skip setup everywhere. Shown on first start (`setupDone` in `settings.json`); with `--minimized` the window stays hidden and the wizard waits for the first open. Settings > Run setup again.
- **Placeholder pictures** in `app/src/assets/wizard/` (12 SVGs) and a README listing every real phone screenshot needed.
- **Troubleshooting panel** (Help screen from the main window, Settings and the wizard): phone not found, stuck on "unauthorized", office/school Wi-Fi blocking (suggests the phone's hotspot), HarmonyOS NEXT not supported, and screenshots not copied. Opened from the wizard, the wizard keeps its place.
- **Wireless debugging reminder** (`reminder.rs`, FR-23): once per session, only after a phone was really connected over Wi-Fi, when ShotHop ends the Wi-Fi session (switch to USB, Disconnect Wi-Fi, forget the current phone) or quits. A banner with Got it / Don't remind me again in the window; a Windows notification when the window is hidden and at quit. Settings > Wi-Fi switch.
- **Logs** (`logging.rs`, `privacy.rs`): `tauri-plugin-log` writes `shothop.log` in the app's log folder, rotated at 1 MB with 4 old files kept; only ShotHop's own messages; every line scrubbed of the user name, home folder, computer name and inline images.
- **Export logs** (`support.rs`, Settings > Export logs): a zip with `about.txt` (app, Windows and adb versions; settings without paths) and the log files, scrubbed again, saved where the user picks and shown in Explorer.

See `docs/DECISIONS.md` for the reasons (reminder at quit as a notification, `setupDone` storage, redaction rules, test confirmation).

### FRs covered

- [x] FR-20 First-run wizard for Samsung and Huawei, ending with a test screenshot (real phone not checked yet)
- [x] FR-22 Export logs for bug reports
- [x] FR-23 Remind to turn off Wireless debugging; end Wi-Fi sessions on exit (sessions ended since Phase 4)

### Tests added

- Rust: lib tests 229 (up from 208): redactor (slash styles, case, JSON escaping, non-English names, short names, images), log line format and target filter, export zip (contents, scrubbing, missing log folder, 5 MB tail, failed write leaves no file), about details without paths, reminder (switch to USB, forget, quit, no Wi-Fi used, drops, once per session, Don't remind me again), settings defaults and old files.
- `tests/log_export.rs`: writes log lines through the app's formatter from messages built at run time from the **real** home folder and user name, exports, and scans the zip for the real user name, home folder (both slash styles, JSON-escaped), computer name and PNG/JPEG/WebP signatures, case-insensitively. No real name is written to the repo, fixtures or logs.
- UI: 159 tests (up from 108): wizard state machine (every path: USB, Wi-Fi, Allow, other connection, adb error, losing the phone, pipeline error, timeout and retry, skip, back through every step, old screenshots don't count), `SetupWizard` (every step, brands, connect states, paste check, pause, timeout), `Troubleshooting`/`HelpScreen`, `WifiReminder`, Settings additions, and App flows (first run and skip persisted, finish with a test screenshot, help keeps the wizard's place, tray pair over the wizard, run setup again, reminder event and Don't remind me again, export logs success, cancel and error).

### Gate results

All B5 gates pass locally: install, lint, UI tests, `cargo fmt --check`, clippy with and without `dev-cli`, `cargo test`, debug app build, site build. `e2e-device.ps1` skipped (no phone). Smoke run of the debug app with the simulated phone: starts in the tray and writes `shothop.log`.

### End-to-end results

No phone connected: wizard connect/test steps, the reminder and the notification at quit were not tried on a real phone; listed under "Needs a human check". Screens of every wizard step, help and the reminder are in `docs/screens/`.

### Known issues

- Wizard pictures are placeholders ("Capture wizard photos" in Needs a human check).
- The quit reminder is a notification without a "Don't remind me again" button (a notification can't run code after ShotHop exits); the banner and Settings have it.

🤖 Generated with [Claude Code](https://claude.com/claude-code)
