## Phase 7.1: Update banner

When a new version is published on GitHub Releases, every installed copy shows a banner so the user can update in a few clicks. Shipping an update is now: bump, tag, wait for the draft, Publish.

### Step 1: what Phase 7 already had (kept, not rebuilt)

- `tauri-plugin-updater` driven from Rust only (`src/updater.rs`): no webview `updater:` permission, no CSP change.
- `UpdateManager` over an `UpdateSource` trait (fake in tests), reading `latest.json` from `releases/latest/download`.
- A check 10 s after start; automatic failures are quiet (logged only); manual checks explain the error.
- Signature check against the public key with `requireSignedVersion`.
- Stopping adb and hiding the tray icon before the installer runs, and restarting if the installer fails to start.
- Download progress events, a basic banner (Install and restart / What's new opening the browser / Later for the session) and Settings > Updates (version, Check for updates, "up to date", errors, automatic checks switch).
- Betas don't auto-update, because tags with `-` are drafted as pre-releases.

### What was added or changed

- **Checks** every **6 hours** (was daily), plus **Check for updates** in Settings > **About** (was "Updates") and in the **tray menu**. The tray item opens Settings > About and runs a check there, which shows "You're up to date" or the error.
- **Banner**: "ShotHop 1.2.0 is available" with **Update now**, **What's new** and **Later**.
  - What's new is now an in-app dialog with the release notes from `latest.json`, **Skip this version** and a link to the release page.
- **Two steps instead of one**: **Update now** only downloads the update and checks its signature, with a progress bar and percentage in the banner. The banner then shows "Restart to finish updating" with **Restart now**. Nothing restarts without that click, and a check never throws away a downloaded update.
- **Later** hides the banner for 24 hours, or until a newer version appears. **Skip this version** hides it until the next version. Both are kept in a new `updates.json` store, so they survive restarts.
- **Tray**: shows "Update available (1.2.0)" while an update is waiting. **One Windows notification per version**, never repeated (also kept in `updates.json`).
- **Critical updates**: notes containing `[critical]` give a banner without Later or Skip that explains why, using the line from the notes.
- **Errors**: a failed download or signature check shows a short message in the banner with **Try again** and "Download it from the release page".
- **Only real releases**: drafts and pre-releases are never offered. GitHub's `releases/latest` skips them (checked: the URL returns 404 while only the draft beta exists), and the app also ignores any `-` version.
- **Release notes in `latest.json`**: `package-release.ps1` now writes the tag message and the commit subjects (it used to write only a link). `release.yml` fetches the annotated tag so a `[critical]` tag message reaches the notes.
- **`docs/releasing.md`**: new section "Ship an update in 4 steps". It covers: the repo must be public; drafts and pre-releases are safe; how to mark `[critical]` (in the tag message, or by editing the draft's `latest.json`).
- `scripts/e2e-updater.ps1`: the integration test below. New screens in `docs/screens/main-update-*.png`.
- FR-21 wording in `docs/requirements.md` now matches the runbook.

### FRs covered

- [x] FR-21 Update check via GitHub Releases with an in-app update banner; install after the user agrees

### Tests added

- **Rust** (`updater` module, fake source, settable wall clock, paused tokio time; 30 tests):
  - start-up check and the 6-hour interval
  - quiet network failure, and the explained manual failure
  - pre-releases ignored
  - Update now then Restart now, and never installing without Restart now
  - a check doesn't replace a downloaded update, and Update now waits for a running check
  - Try again after a signature or network failure
  - installer start failure
  - Later (hidden 23 h, back at 24 h through the clock tick, kept across restarts, a newer version shows at once)
  - Skip this version (kept, next version shows)
  - one notification per version across restarts, and none for a skipped version
  - critical marker and reason parsing (ignores earlier Later and Skip)
  - unreadable or unsaveable store
- **Rust** tray (`Update available (1.2.0)` / `Check for updates`) and notification text.
- **UI** component tests for every banner state:
  - hidden (no update, checking, error, Later, Skip)
  - available, including What's new with notes, no notes, Skip and Release page
  - downloading with progress, and with an unknown size
  - ready (Restart now), installing
  - failed with Try again and the release page
  - critical (no Later, no Skip)
- **UI** Settings > About: checking, "You're up to date", errors, offer, Restart now, Try again, and scrolling to About from the tray.
- **UI** App flows: Later, Update now, progress events, Restart now, Skip from What's new, and the tray's `about` action.

### Integration test (`scripts/e2e-updater.ps1`)

The test serves a test `latest.json` (9.9.0) and a signed test bundle from `http://127.0.0.1:18765`. The bundle is the locally built installer, signed with a throwaway key made for the run. A debug build that thinks it is 0.0.1 and trusts that key is pointed at the server. UI Automation clicks **Update now**, and the test stops at **Restart now**, so nothing is installed. ShotHop's store files are restored afterwards.

| Case | Expected | Result |
|---|---|---|
| good signature | found, downloaded, signature verified, **Restart now** shown | PASS |
| signed by another key | refused (`signature`), **Try again** shown | PASS |
| bundle changed after signing | refused (`signature`), **Try again** shown | PASS |

### Gate results

All pass locally (runbook B5):
- `pnpm install --frozen-lockfile`, `pnpm lint` (tsc, ESLint, Prettier for app and site)
- `pnpm test`: 179 UI tests
- `cargo fmt --check`, `cargo clippy --all-targets -D warnings` (also with `--features dev-cli`), `cargo test`: 260 lib tests plus integration tests, all green
- `pnpm --filter app tauri build --debug --no-bundle`, `pnpm --filter site build`, `pnpm version:check`
- CI: see the checks on this PR

### Device tests

No phone connected; this phase has no device checks.

### Known issues / needs a human check

- After the first stable release is published, check a real update from GitHub end to end. Check the banner, the tray item, the notification (shown once) and that Restart now reopens the new version. Only a local server was used.
- The update notification is a plain toast; clicking it doesn't open ShotHop (`tauri-winrt-notification` activation isn't wired up).

🤖 Generated with [Claude Code](https://claude.com/claude-code)
