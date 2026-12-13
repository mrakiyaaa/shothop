# Phase 10: v1.0 release candidate

## What was built
- Version **1.0.0** everywhere, from `tauri.conf.json` (`pnpm version:set`).
- `README.md` (features, screenshots, install, phone setup, privacy, license), new `CHANGELOG.md`, `SECURITY.md` no longer says pre-alpha, bug form placeholder.
- **Fix (FR-23):** a phone set up with *Use cable once* keeps listening for debugging connections until it restarts, and turning off Wireless debugging doesn't stop that. The reminder notification, the window banner and the site's setup guide now say to restart the phone.
- **Fix (tooling):** the screen renderer had no answer for `take_shell_requests` since Phase 9, so rendered screens showed an error line. Unanswered commands now fail the render; `docs/screens/` re-rendered.
- **Fix (tooling):** `scripts/e2e-updater.ps1` was flaky (3 of 5 runs passed): a button invoked on the first UI Automation query of a new WebView2 could lose the click. It now attaches when the window loads (5 of 5 runs passed, 15 of 15 cases). Removed its broken `-SkipBuild`.

## FRs covered
FR-23 (fix). No new features: this is the release candidate of FR-01 to FR-23.

## Tests added
- `reminder::tests::the_notification_also_covers_phones_set_up_with_the_cable`
- `WifiReminder.test.tsx`: "tells cable-once users to restart the phone"

## Gate results (local, Windows 11)
`pnpm install --frozen-lockfile`, `pnpm lint`, `pnpm test` (app 183, web 53), `pnpm version:check`, `cargo fmt --check`, `cargo clippy --all-targets -D warnings` (also `--features dev-cli`), `cargo test` (296 passed incl. the 10,000-shot soak; 1 real-phone test ignored), dev-CLI tests (9), `tauri build --debug --no-bundle`, `pnpm --filter web lint` + `build`, Playwright smoke tests (28): all pass.

## End-to-end
No phone was connected, so no device test ran on real hardware. The release run, install test and release-build checks come after the merge and are recorded in `docs/FINAL_REPORT.md`.

## Known issues
None of high severity. The installer is unsigned (no certificate).

🤖 Generated with [Claude Code](https://claude.com/claude-code)
