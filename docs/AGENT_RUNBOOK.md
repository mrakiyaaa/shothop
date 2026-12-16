# ShotHop: Autonomous Build Runbook for Claude Code

This file is the single source of instructions for building ShotHop from the Phase 0 scaffold to a v1.0 release candidate **without human input**. Claude Code reads it, works through every phase in order, tests and fixes its own work, and ships each phase through a pull request from `develop` into `master`.

- Product: **ShotHop**, a Windows tray app that copies every new Android screenshot to the Windows clipboard over USB or Wi-Fi.
- Owner: Akila Lakshitha (personal open-source project). App identifier: `com.lakshitha.shothop`.
- Repo layout: `app/` (Tauri 2 + React + TypeScript), `web/` (Next.js landing page, deployed on Vercel), `docs/`, `scripts/`.
- Plan change (after Phase 7): **Phase 7.1 adds an in-app update banner**, and the landing page moved from Astro in `site/` (GitHub Pages) to **Next.js in `web/` (Vercel)**. Phase 8 removes `site/` and builds `web/`. Phases 1–7 are unchanged.
- Plan change (after v1.0): **Phase 11 adds receiving screenshots from an iPhone** (Apple Shortcut over the local Wi-Fi) for v1.1.

---

## Part A: For the human (read once, then walk away)

### A1. Before you start

1. Phase 0 is finished: tools installed, repo scaffolded, committed and pushed to GitHub.
2. Save this file in the repo as `docs/AGENT_RUNBOOK.md` and commit it.
3. Optional but recommended: plug in an Android test phone with **USB debugging on**, tap **Allow** once, and leave it connected and unlocked (set screen timeout to the maximum). The phone should be on the same Wi-Fi as the laptop. With a phone attached, the agent runs real end-to-end tests; without one it runs simulated tests only and lists what it couldn't verify.
4. Check `gh auth status` shows you're logged in.
5. Create `.claude/settings.json` in the repo with the block below, so routine commands don't stop for approval.

```json
{
  "permissions": {
    "defaultMode": "auto",
    "allow": [
      "Bash(git *)",
      "Bash(gh *)",
      "Bash(pnpm *)",
      "Bash(npx *)",
      "Bash(node *)",
      "Bash(cargo *)",
      "Bash(rustup *)",
      "Bash(adb *)",
      "Bash(powershell *)",
      "WebFetch(domain:dl.google.com)",
      "WebFetch(domain:v2.tauri.app)",
      "WebFetch(domain:docs.rs)",
      "WebFetch(domain:nextjs.org)",
      "WebFetch(domain:vercel.com)",
      "WebFetch(domain:ui.shadcn.com)",
      "WebFetch(domain:github.com)",
      "WebFetch(domain:developer.android.com)"
    ],
    "deny": [
      "Bash(git push --force *)",
      "Bash(git push -f *)",
      "Bash(git push origin --delete master)",
      "Bash(gh repo delete *)",
      "Bash(gh repo edit --visibility *)",
      "Read(./.env)",
      "Read(./.env.*)"
    ]
  }
}
```

If auto mode isn't available on your plan, change `defaultMode` to `"acceptEdits"`; the allow list still covers the commands. Use `bypassPermissions` only inside a VM or container.

### A2. Start the build

**Recommended: one fresh Claude Code session per phase.** This keeps each phase's context clean. Run in PowerShell from the repo root:

```powershell
foreach ($n in @("1","2","3","4","5","6","7","7.1","8","9","10")) {
  claude -p "Read docs/AGENT_RUNBOOK.md. Follow Part B, then run Part C for Phase $n only. Do not ask me anything. Stop when Phase $n is merged into master and docs/PROGRESS.md is updated." --permission-mode auto
  if ($LASTEXITCODE -ne 0) { Write-Host "Phase $n exited with an error"; break }
  if (Select-String -Path docs/PROGRESS.md -Pattern "RUN: STOPPED" -Quiet) { Write-Host "Agent stopped the run. See docs/PROGRESS.md"; break }
}
```

**Alternative: one interactive session.** Run `claude`, then paste:

> Read docs/AGENT_RUNBOOK.md and execute it from the first unfinished phase to the end. Run each phase in a fresh subagent and keep only the phase summaries in this session. Never ask me questions; follow the decision rules in the runbook.

To resume after any interruption, run the same command again. The agent picks up from `docs/PROGRESS.md`.

### A3. What still needs you at the end

The agent stops short of these on purpose, because they're your decisions or need your hands:

- Making the repo public and publishing the v1.0 release (it leaves a **draft** release).
- Checking anything listed under "Needs a human check" in `docs/FINAL_REPORT.md` (for example QR pairing, which needs a person to scan the code).
- Buying a code-signing certificate, if you want signed installers.
- Taking real phone photos for the setup wizard.
- Connecting the repo to Vercel and adding your domain (steps in `docs/deploying-web.md`).

---

## Part B: Global rules for the agent

### B1. Autonomy

- **Never ask the human anything.** When a choice comes up, pick the option that best fits the requirements in Part D, record it in `docs/DECISIONS.md` (date, decision, reason, alternatives), and continue.
- Never wait for input. If a command would prompt, use its non-interactive flags.
- Work on Windows. Run PowerShell scripts with `powershell -NoProfile -ExecutionPolicy Bypass -File <script>`.

### B2. Decisions already made (don't revisit)

| Topic | Decision |
| --- | --- |
| Stack | Tauri 2, Rust core, React + TypeScript + Vite, pnpm workspaces; Next.js (App Router) for `web/` |
| License | MIT, copyright Akila Lakshitha |
| UI kit | Tailwind CSS + shadcn/ui |
| Clipboard | Rust side (`arboard` + `image` crates, or Tauri clipboard plugin if better) |
| ADB | Bundled `adb.exe` as a Tauri sidecar, downloaded by `scripts/fetch-adb.ps1`, never committed |
| Installer | NSIS, per-user (no admin) + portable zip |
| Signing | Unsigned builds; signing step runs only when signing secrets exist |
| Updater | `tauri-plugin-updater` with GitHub Releases `latest.json` |
| Landing page hosting | Vercel, Root Directory `web`. The human connects the repo to Vercel; the agent never deploys to or logs in to Vercel |
| Branches | Work on `develop`; release branch is `master` |

### B3. Progress file (`docs/PROGRESS.md`)

Create it in Part C step 0 if missing. Keep this shape and update it after every phase:

```markdown
# ShotHop build progress
RUN: ACTIVE            (ACTIVE | STOPPED | COMPLETE)
CURRENT: Phase 3

| Phase | Status | PR | Merged | Notes |
|---|---|---|---|---|
| 1 Foundation | DONE | #1 | 2026-12-12 | |
| 2 Device layer | DONE | #2 | 2026-12-12 | |
| 3 Screenshot pipeline | IN PROGRESS | | | |

## Needs a human check
- ...

## Blocked
- ...
```

At the start of every run: read `docs/PROGRESS.md`, find the first phase that isn't `DONE`, and continue there. If `develop` has uncommitted work from a crashed run, inspect it, keep what's valid and finish the phase.

### B4. Git workflow (every phase)

```bash
# 1. Start from an up-to-date develop
git switch develop
git pull --ff-only origin develop
git merge --ff-only origin/master   # develop must contain everything in master

# 2. Build the phase in small commits (Conventional Commits)
git add -A
git commit -m "feat(core): add screenshot watcher"   # example
git push origin develop

# 3. Open the PR from develop into master
gh pr create --base master --head develop \
  --title "Phase N: <name>" \
  --body-file .github/pr-bodies/phase-N.md

# 4. Wait for CI and heal it if red (see B6)
gh pr checks <PR_NUMBER> --watch --fail-fast

# 5. Merge, then sync both branches
gh pr merge <PR_NUMBER> --merge
git switch master && git pull --ff-only origin master
git switch develop && git merge --ff-only master && git push origin develop
```

Rules:
- Commit early and often; one logical change per commit. Messages like `feat(scope): ...`, `fix(scope): ...`, `test(scope): ...`, `ci: ...`, `docs: ...`.
- The PR body (`.github/pr-bodies/phase-N.md`) lists: what was built, FRs covered, tests added, gate results, end-to-end results, known issues.
- Never force-push, never rewrite history on `master`, never use `--no-verify`, never delete `master` or `develop`.
- If `gh pr checks` reports no checks (before CI exists in Phase 1), rely on the local gates in B5 and merge.

### B5. Quality gates (run all before every push and before every merge)

```bash
pnpm install --frozen-lockfile
pnpm lint
pnpm test
cd app/src-tauri && cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test && cd ../..
pnpm --filter app tauri build --debug --no-bundle
pnpm --filter web lint && pnpm --filter web build   # before Phase 8 replaces site/: pnpm --filter site build
# From Phase 3 on, when a phone is connected (adb devices shows "device"):
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/e2e-device.ps1
# From Phase 11 on (Windows; no phone needed, uses the real clipboard):
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/e2e-iphone-sim.ps1
```

A phase is **DONE** only when every gate passes, CI is green, its "Done when" checks pass, and the PR is merged.

### B6. Self-healing protocol

When a gate, test, build or CI job fails:

1. **Read the full error.** For CI: `gh run view <RUN_ID> --log-failed`.
2. **Reproduce locally** with the smallest command that shows the failure.
3. **Write a one-line hypothesis** of the root cause in your working notes.
4. **Make the smallest fix** that addresses the cause, then rerun that check, then all gates.
5. **Repeat up to 5 attempts.** If it's still failing, switch strategy (a different crate, API or design), up to 2 strategy switches.
6. **Still stuck:** add the item to `Blocked` in `docs/PROGRESS.md` with the error, what you tried and your best diagnosis. Open an issue: `gh issue create --label blocked --title "..." --body "..."`.
   - If the blocked item is a **Should** or **Could** requirement and later phases don't depend on it, continue with the next task.
   - If it blocks a **Must** requirement or a later phase, set `RUN: STOPPED`, commit and push `PROGRESS.md`, and end the run.

Fixes that are **never allowed**: deleting, skipping or weakening tests to make them pass; `#[allow(...)]` across a whole module; `@ts-ignore` or `eslint-disable` without a written reason on the same line; lowering lint levels; removing a requirement; hard-coding test outcomes; catching and hiding errors.

**Flaky tests:** run the test 5 times. If results differ, find and fix the cause (timing, shared state, ordering). Retries are not a fix.

**Regressions:** every phase runs the full test suite. A bug in an earlier phase's code gets fixed in the current phase with a `fix:` commit **and** a regression test that would have caught it.

### B7. Bug sweep (end of every phase, before the PR)

1. Review the diff of the whole phase (`git diff master...develop`) as a strict reviewer: error handling, panics/`unwrap()` outside tests, blocking work on the UI thread, leaked `adb` processes, temp files left behind, secrets or personal data in logs.
2. Fix what you find, with tests.
3. Run the gates again.

### B8. Real-device testing

- Detect a phone with `adb devices`. A line ending in `device` means it's usable.
- With a phone: run the device tests named in each phase. Trigger screenshots without touching the phone: `adb shell screencap -p /sdcard/Pictures/Screenshots/shothop_e2e_<timestamp>.png`. Delete test files afterwards: `adb shell rm /sdcard/Pictures/Screenshots/shothop_e2e_*`.
- Without a phone: run the simulated tests and add each skipped device check to "Needs a human check".
- Never change phone settings beyond what a test needs, and always restore USB mode at the end of Wi-Fi tests: `adb -s <usb-serial> usb`.

### B9. Safety limits

- Never commit secrets. Keys live outside the repo (for example `$HOME\.shothop-keys\`) and in GitHub secrets.
- Never make the repo public, publish a non-draft release, delete releases you didn't create, or change account-level settings.
- Never run destructive commands outside the repo folder.

---

## Part C: Phases

### Step 0 (once): repository bootstrap

Skip anything already done.

1. If the default branch is `main`, rename it to `master`:
   ```bash
   git branch -m main master
   git push -u origin master
   gh repo edit --default-branch master
   git push origin --delete main
   ```
2. Create `develop` from `master` and push it: `git switch -c develop && git push -u origin develop`.
3. If `docs/requirements.md` doesn't exist, write it from Part D.
4. Create `docs/PROGRESS.md` (B3) and `docs/DECISIONS.md`. Commit to `develop` with `docs: add progress and decisions logs`.

Each phase below lists its goal, what to build, the tests to write and its "Done when" checks. Follow B4–B7 for every phase.

---

### Phase 1: Foundation (FR-19)

**Build**
1. `CLAUDE.md` at the root: product summary; monorepo layout; commands (dev, build, lint, test, format for app and site); architecture rules (the Rust core owns all ADB, file and clipboard work; the UI talks to Rust only through typed Tauri commands and events; screenshot sources sit behind a `ScreenshotSource` trait so an iPhone source can be added in v2); coding rules (from B4–B7); and a pointer to this runbook.
2. Root `package.json` scripts: `dev`, `build`, `lint`, `test`, `format`, using `pnpm --filter`.
3. Tooling: ESLint + Prettier for `app/` and `site/`; rustfmt + clippy; Vitest + Testing Library for the UI; `cargo test` for Rust.
4. Open-source files: `LICENSE` (MIT, Akila Lakshitha), `README.md` (what it is, status: pre-alpha, dev setup), `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md` (Contributor Covenant), `SECURITY.md`, issue templates (bug, feature), PR template with an FR checklist.
5. `scripts/fetch-adb.ps1`: download the latest Windows Platform-Tools zip from `dl.google.com`, put `adb.exe` in `app/src-tauri/binaries/` as `adb-x86_64-pc-windows-msvc.exe`, and place `AdbWinApi.dll` and `AdbWinUsbApi.dll` so adb loads them both in dev and in the installed app. Add `app/src-tauri/binaries/.gitkeep`. Configure `externalBin` and `resources` in `tauri.conf.json`.
6. Add `tauri-plugin-shell`. Add a Rust command `adb_version` that runs the sidecar and returns the version; show it on the placeholder screen.
7. `.github/workflows/ci.yml` on pull requests to `master` and pushes to `develop`: `windows-latest`, pnpm and Rust caches, run `fetch-adb.ps1`, then all gates from B5 except the device test.

**Tests:** a Rust test that the sidecar path resolves; a UI test that the version renders; CI runs green on the Phase 1 PR.

**Done when:** all gates pass locally and in CI, and the dev app shows the bundled adb version.

---

### Phase 2: Device layer (FR-01, FR-08, FR-09)

**Build** in `app/src-tauri/src/adb/`:
- An `Adb` client that runs the sidecar with timeouts (default 15 s) and returns typed results. Start the adb server on launch.
- A parser for `adb devices -l` producing `Device { serial, state (device | unauthorized | offline), transport (usb | wifi), model, product }`.
- A `DeviceManager` background task (poll every 1.5 s, or `adb track-devices` if reliable) that emits a `device-status` event: device list, active device, state (`waiting | needs_authorization | connected | error`) and a plain-English message.
- Active device: first USB device by default; command `select_device(serial)`. Commands: `list_devices`, `select_device`, `get_status`. Typed TS wrappers in `app/src/lib/api.ts`.
- UI: a minimal status card (model, USB or Wi-Fi, message) and a device picker when more than one phone is connected.

**Tests**
- Parser unit tests with sample outputs: Samsung, Huawei, unauthorized, offline, Wi-Fi serials, empty list, garbage lines.
- `DeviceManager` tests against a fake `Adb` trait: connect, disconnect, authorize, two phones.
- UI tests for each status state.
- Device test (if a phone is connected): the app's core reports the phone's real model within 2 s.

**Done when:** all of the above pass, plus the gates and CI.

---

### Phase 3: Screenshot pipeline over USB (FR-10 to FR-13, FR-16, USB part of FR-06)

**Build**
- **Watcher:** for the active phone, list `/sdcard/Pictures/Screenshots`, `/sdcard/DCIM/Screenshots`, `/sdcard/Screenshots` and user-added folders about once a second, in one `adb shell` call per tick. A missing folder counts as empty. End the shell output with a marker, so a failed call is never mistaken for an empty folder.
- **Baseline:** on first connect, record existing files so only new screenshots are copied. Keep the baseline per phone serial across disconnects, so screenshots taken while disconnected are copied after reconnecting.
- **New file:** wait until its size is stable (two `stat` calls 300 ms apart), `adb pull` to a temp folder, decode, put it on the clipboard as an image that pastes as a picture in Excel, Word and Teams, then save a copy to `%USERPROFILE%\Pictures\ShotHop` (can be turned off). Clean up temp files.
- Several new files at once: process oldest first, so the newest ends on the clipboard.
- Pause and resume: while paused, new files join the baseline and aren't copied.
- Events: `screenshot-copied { file, localPath, time, device }` and `pipeline-error`. Log the time from detection to clipboard ready.
- Put the phone side behind a `ScreenshotSource` trait.
- A dev-only CLI binary `shothop-dev` (Cargo `[[bin]]`, excluded from the installer) that runs the pipeline headlessly: `shothop-dev watch --once --timeout 15` exits 0 after the first screenshot reaches the clipboard and prints the latency.
- `scripts/e2e-device.ps1`: start `shothop-dev watch --once`, create a screenshot on the phone with `adb shell screencap`, verify an image is on the clipboard (`powershell -STA` with `System.Windows.Forms.Clipboard.ContainsImage()` and matching width and height), print the latency, clean up phone and temp files, and exit non-zero on any failure.
- UI: show the last copied file name and a Pause toggle.

**Tests**
- Unit tests: folder diffing, baseline, ordering, marker parsing, paused behaviour, size-stable wait.
- Integration harness with a fake `ScreenshotSource` that simulates bursts, slow writes and disconnects.
- Soak test (simulated): 1,000 screenshots, 0 missed, 0 duplicates.
- Device tests (if a phone is connected): `e2e-device.ps1` passes 20 times in a row; median latency 2 s or less; a disconnect test using `adb reconnect` copies the screenshots created during the gap.

**Done when:** all of the above pass, plus the gates and CI. Record the measured latencies in the PR body.

---

### Phase 4: Wi-Fi (FR-02 to FR-07)

**Build** in the Rust core:
1. **QR pairing** (Android 11+), the way Android Studio does it: generate a service name and password, show a QR code with the payload `WIFI:T:ADB;S:<name>;P:<password>;;`, watch `adb mdns services` for the matching `_adb-tls-pairing._tcp` service, run `adb pair <host:port> <password>`, then find the phone's `_adb-tls-connect._tcp` service and `adb connect` to it. Time out after 2 minutes with a clear message.
2. **Pairing-code fallback:** the user types the IP:port and 6-digit code from the phone; pair, then connect (find the connect port by mdns, otherwise ask for it in the UI).
3. **Cable-once setup** for Android 10 and older: with a USB phone, read its Wi-Fi IP (`ip -f inet addr show wlan0`, falling back to `ip route`), run `adb tcpip 5555`, then `adb connect <ip>:5555`.
4. **Saved phones** in `tauri-plugin-store`: `{ id, model, lastAddress, method }`. On launch, reconnect to the last phone (mdns first, then the last address).
5. **Auto-reconnect:** when a Wi-Fi phone drops, retry every 4 s (`adb disconnect` + `adb connect`, mdns lookup in case the port changed) and show "Reconnecting...". The Phase 3 baseline must survive.
6. **Mode switch** command (`usb | wifi`). End Wi-Fi sessions when asked and when the app quits.
7. If mdns doesn't work with the bundled adb on Windows, fall back to manual IP:port and record the finding in `docs/device-notes.md`.
8. UI: a Pair over Wi-Fi dialog with three tabs (QR code, Pairing code, Use cable once), a saved phones list, and Wi-Fi and reconnecting states on the status card.

**Tests**
- Unit tests: QR payload format, mdns output parsing, the pairing state machine (including timeouts and wrong code), IP parsing for both commands, saved-phone storage, the reconnect backoff.
- Integration tests with a fake adb that simulates mdns services, pairing results and drops.
- Device tests (if a phone is connected over USB and is on Wi-Fi): run the cable-once flow automatically; run `e2e-device.ps1` against the Wi-Fi serial; simulate a drop with `adb disconnect <ip>:5555` and verify reconnection within 10 s; restore USB mode with `adb -s <usb-serial> usb`.
- Add "QR pairing on a real phone" and "pairing-code flow on a real phone" to "Needs a human check".

**Done when:** all of the above pass, plus the gates and CI.

---

### Phase 5: App shell (FR-07, FR-14, FR-15, FR-17, FR-18)

**Build**
- **Tray:** icon states (connected, waiting, paused, error); left-click opens the window; menu with status line, Pause/Resume, Switch to USB / Wi-Fi, Pair new phone, Open window, Settings, Quit. Closing the window hides it to the tray.
- **Single instance** (`tauri-plugin-single-instance`): a second launch focuses the existing window.
- **Main window** (about 400 x 560): status card, connect/disconnect, mode switch, Pause, grid of the last 20 screenshots. Click a thumbnail to copy it again; right-click to open its folder.
- **Notifications** (`tauri-plugin-notification`): "Screenshot copied. Press Ctrl+V to paste." with a thumbnail where supported, plus a short sound. Both can be turned off.
- **Settings** (`tauri-plugin-store`): save folder and keep copies on/off, sound, notifications, start with Windows (`tauri-plugin-autostart`), image size (100%, 75%, 50%) applied before copying, custom screenshot folders.
- **Design:** clean and calm; follows the Windows light/dark theme; keyboard accessible with visible focus; works at 125% and 150% scaling; the window opens fast.

**Tests**
- Component tests for every screen and state; settings persistence tests; image-resize tests (output size and quality).
- Performance check: run the release build for 2 minutes idle with a connected (or simulated) phone and sample with `Get-Process`. Idle CPU must stay under 2% and memory under 150 MB. Record the numbers in `docs/benchmarks.md`.
- Device test (if a phone is connected): `e2e-device.ps1` still passes with the full app running.

**Done when:** all of the above pass, plus the gates and CI. Save screenshots of each screen to `docs/screens/` (render with a Playwright script or the Tauri webview dev URL).

---

### Phase 6: Wizard, help and safety (FR-20, FR-22, FR-23)

**Build**
- **First-run wizard** (also in Settings > Run setup again): Welcome > choose USB or Wi-Fi > phone setup steps for Samsung (One UI), Huawei (EMUI and HarmonyOS 2–4) and other Android > connect (reuse the Phase 2 and 4 flows) > "Take a screenshot now", then confirm it reached the clipboard > Done.
- Placeholder images in `app/src/assets/wizard/`, plus a README listing each real phone screenshot needed. Add "Capture wizard photos" to "Needs a human check".
- **Troubleshooting panel:** phone not found, stuck on "unauthorized", office Wi-Fi blocking the connection (suggest the phone's hotspot), HarmonyOS NEXT not supported.
- **Safety:** when Wi-Fi is disconnected or the app quits, remind the user to turn off Wireless debugging (once per session, with "Don't remind me again").
- **Logs:** rotating log files (`tauri-plugin-log`). Settings > Export logs makes a zip with logs and app, Windows and adb versions. No screenshots, file contents or personal data in logs.

**Tests**
- A wizard state-machine test covering every path, including going back and failures.
- Component tests for each wizard step and the troubleshooting panel.
- A log-export test: the zip contains the expected files and nothing sensitive (scan for user names, paths with the user's name and image data).

**Done when:** all of the above pass, plus the gates and CI.

---

### Phase 7: Packaging and release pipeline (FR-21; install and security NFRs)

**Build**
- **Bundles:** an NSIS installer that installs per user (no admin), with a Start menu shortcut, and keeps settings on uninstall unless the user chooses otherwise; plus a portable zip. Verify `adb.exe` and its DLLs are included and work from the installed location.
- Icons and version info from one source of truth (the version in `tauri.conf.json`).
- **Updater:** `tauri-plugin-updater` reading `latest.json` from GitHub Releases; check on launch and once a day; ask before installing.
- **Updater keys:** generate non-interactively (check `pnpm --filter app tauri signer generate --help`), store them in `$HOME\.shothop-keys\` (outside the repo), and set the GitHub secrets with `gh secret set TAURI_SIGNING_PRIVATE_KEY` and `gh secret set TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. Record where the key is in `docs/PROGRESS.md` (the location only, never the key).
- **Code signing:** a workflow step that runs only when signing secrets exist; it's skipped otherwise.
- `.github/workflows/release.yml` on tags `v*`: fetch adb, build, sign if possible, write SHA-256 checksums, and create a **draft** GitHub Release with the installer, portable zip, `latest.json` and notes generated from the commits.
- `docs/releasing.md`: a step-by-step release checklist.

**Tests**
- After merging the phase, tag `master` with `v0.1.0-beta.1` and push the tag. Watch the run with `gh run watch`, then check the draft with `gh release view v0.1.0-beta.1` (all files present).
- Download the installer and install it silently for the current user (`/S`). Start the installed app, check it runs and that the bundled adb works (`shothop-dev` isn't needed here; use the app's log), then uninstall silently.
- Updater test: point a local build at a test `latest.json` with a higher version and verify the update prompt.

**Done when:** all of the above pass, plus the gates and CI. The draft beta release stays a draft.

---

### Phase 7.1: Update banner (FR-21)

Goal: when a new version is published on GitHub Releases, every installed copy of ShotHop shows a clear banner so the user can update in one click. Shipping an update must be as simple as publishing a release.

**Step 1: check what Phase 7 already built.** Read the updater code and UI from Phase 7 and compare it with the list below. If a requirement is already met and tested, keep it and don't rebuild it. Build only what's missing, and record what was already there in the PR body. Add a row "7.1 Update banner" to `docs/PROGRESS.md`.

**Build**
- **Checks:** on app start, then every 6 hours while running, plus a "Check for updates" button in Settings > About and in the tray menu. Uses `tauri-plugin-updater` and the `latest.json` from Phase 7. Network errors fail quietly (logged, no banner), and the manual check shows "You're up to date" or the error.
- **Banner** at the top of the main window when a newer version exists: "ShotHop 1.2.0 is available" with **Update now**, **What's new** (opens the release notes from `latest.json` in a small dialog) and **Later**.
- **Tray:** the menu shows "Update available (1.2.0)" while one is waiting. Show one Windows notification per new version, never repeated.
- **Update now:** download with a progress bar inside the banner, verify the signature (the updater does this), then show "Restart to finish updating" with a **Restart now** button. Never restart without the user's click.
- **Later:** hides the banner for 24 hours, or until a newer version appears. **Skip this version** (in the What's new dialog) hides it until the next version.
- **Critical updates:** if the release notes contain the marker `[critical]`, the banner can't be dismissed with Later for the rest of the session, and it explains why in one line taken from the notes.
- **Errors:** download or install failures show a short message in the banner with **Try again** and a link to the release page for a manual download.
- **Only real releases count:** draft and pre-release GitHub releases never trigger the banner, so a draft can be reviewed safely first.
- **`docs/releasing.md`:** add a section "Ship an update in 4 steps": bump the version, tag `vX.Y.Z` on `master`, wait for the draft release, review the notes and click **Publish**. Every running copy sees the banner within 6 hours, or at next start. Note that the update endpoint needs the repo to be public (private repo release files need sign-in), and how to mark a release `[critical]`.

**Tests**
- Component tests for every banner state: hidden, available, downloading (with progress), ready to restart, error with Try again, critical.
- Logic tests with fake timers and a mocked updater: start-up check, the 6-hour interval, Later (24 h), Skip this version, one notification per version, critical marker, drafts and pre-releases ignored, network failure stays quiet.
- Integration test: serve a test `latest.json` and a signed test bundle from a local HTTP server, point a debug build at it, and check that the app finds the update, downloads it and verifies the signature. A bundle with a bad signature must be refused.

**Done when:** all of the above pass, plus the gates and CI.

---

### Phase 8: Landing page (Next.js in `web/`, deployed on Vercel)

**Step 1: update the runbook and remove the Astro scaffold**
- If this runbook isn't already the version in `docs/AGENT_RUNBOOK.md`, commit it there first (`docs: switch landing page to Next.js on Vercel`) and record the change in `docs/DECISIONS.md`.
- Delete `site/`, remove it from `pnpm-workspace.yaml`, and remove every reference to `site/` in CI, lint configs, root scripts, `.gitignore`, `README.md` and `CLAUDE.md`. Update `CLAUDE.md` with the `web/` layout and commands.
- Rename Phase 8 in `docs/PROGRESS.md` to "Landing page (Next.js)".

**Build**
- Scaffold `web/` non-interactively with create-next-app: TypeScript, Tailwind, ESLint, App Router, `src/` dir, pnpm (check `pnpm create next-app@latest --help` for the right flags). Add `web` to `pnpm-workspace.yaml`. Add shadcn/ui.
- **Home:** a hero with the one-line promise "Take a screenshot on your phone. Paste it on your PC.", a demo video/GIF placeholder, how it works in 3 steps, features, a Download for Windows button, an FAQ and a GitHub link.
- **Setup guide page:** Samsung, Huawei and other Android phones; USB and Wi-Fi.
- **Privacy page:** no accounts, no cloud, screenshots never leave your PC.
- **Changelog page** from GitHub Releases.
- **Download button and changelog:** fetch the latest release from the GitHub API on the server with revalidation (for example once an hour). Show version and file size. Fall back to a link to the Releases page when the API returns nothing (private repo, no releases, rate limit). Support an optional `GITHUB_TOKEN` env var, never required.
- **Static-first:** every page builds as static or ISR. No analytics, no tracking, no cookies.
- **SEO:** the Next.js metadata API, an Open Graph image (`next/og`), `sitemap.ts`, `robots.ts`.
- **Brand:** name, logo and colours in one config file, matching the desktop app's theme colours. Footer: "Made by Akila Lakshitha" with a link to his GitHub profile.
- Responsive, light and dark, accessible (keyboard, contrast).
- **CI:** lint and build `web/` in the existing workflow, with a pnpm cache for the Next.js build.
- **`docs/deploying-web.md`:** step-by-step Vercel setup for the human: import the GitHub repo, set Root Directory to `web`, framework Next.js (auto-detected), keep skipping of unaffected projects on so desktop-app-only commits don't redeploy the site, the optional `GITHUB_TOKEN` env var, and adding a custom domain.

**Tests**
- Vitest + Testing Library: the download button (latest release, no release, API failure) and the changelog parser.
- Playwright smoke tests against `next build && next start`: every page loads with no console errors, all internal links work, and the download button shows a working link or the fallback.
- Lighthouse (headless Chrome) on Home and Setup guide: 95+ on all four scores. Record the scores in the PR body.

**Done when:** `site/` is gone, all of the above pass, plus the gates and CI. The agent doesn't deploy; Vercel deployment is the human's step.

---

### Phase 9: Hardening and bug bash

**Build and test**
1. `docs/test-plan.md`: a test matrix covering every FR and NFR on Windows 10 and 11, Samsung and Huawei, USB and Wi-Fi. Include laptop sleep and resume, phone lock, Wi-Fi network change, two phones, a 100-shot run, very large screenshots, and Windows user names with spaces or non-English letters. Mark each row automated, device-tested or needs a human.
2. Close the gaps: add automated tests for any untested FR where automation is possible.
3. Soak test: 10,000 simulated screenshots plus random disconnects; 0 missed, 0 duplicates, no memory growth over 1%.
4. Fault injection: adb crashes mid-pull, adb missing, disk full on the save folder, clipboard locked by another app, corrupt image file. Each must produce a clear message and recovery, never a crash.
5. A full review against B7 across the whole codebase (`app/` and `web/`), not just the last diff. Include `web/` in `docs/test-plan.md`.
6. Re-measure performance (`docs/benchmarks.md`).
7. Fix everything found, each fix with a regression test.

**Done when:** all of the above pass, plus the gates and CI, and there are no open bugs of high severity.

---

### Phase 10: v1.0 release candidate

1. Bump the version to `1.0.0` everywhere from the single source of truth. Update `CHANGELOG.md` and `README.md` (features, screenshots, install, setup, privacy, license).
2. Merge through the normal PR. Tag `master` with `v1.0.0` and push the tag; verify the **draft** release and its files as in Phase 7.
3. Run the full gates and the device tests one last time against the release build.
4. Write `docs/FINAL_REPORT.md`:
   - A table of every FR and NFR: pass, fail or needs a human, with evidence (test name, benchmark, or device test log).
   - Benchmarks (latency USB and Wi-Fi, idle CPU, memory).
   - Open issues by severity.
   - "Needs a human check" list, copied from `PROGRESS.md`.
   - **Human launch checklist:** review the draft release, make the repo public (`gh repo edit --visibility public --accept-visibility-change-consequences`), publish the release, connect the repo to Vercel following `docs/deploying-web.md`, add the custom domain, and post the landing page link.
5. Set `RUN: COMPLETE` in `docs/PROGRESS.md`, commit and push through the normal PR.

### Phase 11: Receive from iPhone (FR-24, FR-25), v1.1

Goal: an iPhone sends screenshots to ShotHop over the local Wi-Fi with an Apple Shortcut (no App Store app). Each received image goes through the existing pipeline (clipboard, saved copy, history, notification), exactly like Android. Android and iPhone work at the same time.

Before starting: sync as in B4 (`develop` must contain `master`). Merge the PR with `gh pr merge --merge`, never squash. Don't bump the version or tag a release; the human releases 1.1.0 after testing on an iPhone.

**Receiver (Rust core)**
- `IphoneSource` implements `ScreenshotSource` (push-based: received images wait in an inbox until the pipeline pulls them).
- A small HTTP server, off by default, turned on by Settings > "Receive from iPhone". Port 47800 (configurable); if it's busy, use the next free port and show the real one.
- `GET /v1/ping` (app name, version, PC name) and `POST /v1/screenshots` (raw PNG or JPEG body, or multipart with one image). Both need `Authorization: Bearer <token>`, compared in constant time.
- Token: 32 random bytes in `tauri-plugin-store`. Settings > "Reset iPhone pairing" makes a new one; old phones must pair again.
- Limits: only private and link-local peers (10/8, 172.16/12, 192.168/16, 169.254/16, IPv6 ULA and link-local); 25 MB at most; at most 2 uploads per second; other content types get a clear JSON error (HEIC senders are told to convert to PNG). No CORS. Never log image data or the token.
- Responses: `{ ok, ms }` on success; 401 `{ error: "pair_again" }` for a bad token.
- Discovery: the pairing data holds `<hostname>.local` and the PC's current private IPv4 addresses. Advertise `_shothop._tcp` over mDNS only if it's reliable on Windows; record findings in `docs/device-notes.md`.

**Pairing and setup UI**
- An "iPhone" setup panel, reachable from the main window and as the wizard's third choice next to USB and Wi-Fi.
- QR 1: the shortcut's iCloud link from the config value `iphoneShortcutUrl`; when it's empty (the shipped state: everyone builds the shortcut), a QR code of the setup guide and an "Open the setup guide" button instead.
- QR 2: the pairing payload `{"v":1,"name":"<PC name>","h":"<hostname>.local","ip":["192.168.x.x"],"p":47800,"t":"<token>"}`.
- Steps: scan QR 1, scan QR 2 when the shortcut asks, turn on Back Tap (Settings > Accessibility > Touch > Back Tap > Double Tap > Send to ShotHop).
- The status card shows the iPhone state: off, waiting, "last received <time> from <phone name>".
- Troubleshooting: same Wi-Fi; networks that block device-to-device traffic (use the phone's hotspot); the Windows Firewall prompt (allow on private networks; company laptops may need an admin); the iPhone's Local Network permission for Shortcuts.

**Shortcut recipe:** `docs/iphone-shortcut.md`, the exact actions to build once on an iPhone and share as an iCloud link (Share sheet input or its own screenshot; config in Files `Shortcuts/ShotHop/config.json` or scan QR 2; convert to PNG; POST to `http://<h>:<p>/v1/screenshots`, then each saved IP; on 401 `pair_again` delete the config and scan again; a short notification).

**Website:** an iPhone section in the Setup guide and the features list, marked "new in 1.1".

**Tests (no iPhone needed)**
- Rust: auth (good, bad, missing), constant-time compare, size limit, content types, rate limit, private-address filter, port fallback, 401 `pair_again`, token reset, handoff into the pipeline; an integration test that POSTs a real PNG and checks the pipeline copied it.
- `scripts/e2e-iphone-sim.ps1`: receiver on with a test token, a PNG sent the way the shortcut sends it (`Invoke-WebRequest`), an image of the same size on the clipboard, latency measured, cleaned up. Part of the gates on Windows.
- UI: setup panel with and without `iphoneShortcutUrl`, QR payload contents, status states, reset pairing. Web: Playwright check of the iPhone section.

**Bug sweep (B7), security focus:** nothing reachable from outside the local network, no token in logs or in the UI after pairing, the server fully stops when the toggle is off.

**Done when:** all of the above pass, plus the gates and CI. Device checks on a real iPhone go to "Needs a human check".

---

## Part D: Requirements summary

Use this to write `docs/requirements.md` if it's missing. If it exists, it takes priority over this summary.

**Product:** ShotHop, a Windows 10/11 tray app. Connect an Android phone (USB on Android 8+, Wi-Fi pairing on Android 11+). Every new screenshot on the phone lands on the Windows clipboard within about 2 seconds, ready for Ctrl+V into Excel. Free and open source (MIT). No accounts, no cloud, no telemetry. macOS and Linux are out of scope. iPhones send screenshots through an Apple Shortcut over the local Wi-Fi from v1.1 (Phase 11).

**Functional requirements**

| ID | Requirement | Priority |
| --- | --- | --- |
| FR-01 | Connect over USB; detect the phone as soon as it's plugged in | Must |
| FR-02 | Pair over Wi-Fi by QR code (Android 11+) | Must |
| FR-03 | Pair over Wi-Fi with the 6-digit code, as a fallback | Must |
| FR-04 | Set up Wi-Fi with the cable once, for Android 10 and older | Should |
| FR-05 | Remember paired phones; reconnect automatically on start | Must |
| FR-06 | Reconnect after a drop or unplug; copy screenshots taken while disconnected | Must |
| FR-07 | Switch between USB and Wi-Fi at any time | Must |
| FR-08 | Show connection status (phone, USB/Wi-Fi, waiting, needs Allow) | Must |
| FR-09 | Pick the active phone when several are connected | Should |
| FR-10 | Copy only screenshots taken after connecting; watch each brand's folders | Must |
| FR-11 | Put the newest screenshot on the clipboard as an image | Must |
| FR-12 | Custom screenshot folders | Should |
| FR-13 | Save a copy locally (folder configurable, can be off) | Should |
| FR-14 | Sound and notification with thumbnail on each copy (each can be off) | Should |
| FR-15 | Last 20 screenshots in the window; click to copy again | Should |
| FR-16 | Pause and resume | Should |
| FR-17 | Optional image shrinking before copying | Could |
| FR-18 | Run in the system tray; optional start with Windows | Must |
| FR-19 | adb bundled; nothing else to install | Must |
| FR-20 | First-run wizard for Samsung and Huawei, ending with a test screenshot | Must |
| FR-21 | Update check via GitHub Releases with an in-app update banner; install after the user agrees | Should |
| FR-22 | Export logs for bug reports | Should |
| FR-23 | Remind to turn off Wireless debugging; end Wi-Fi sessions on exit | Should |
| FR-24 | Receive screenshots from an iPhone via Shortcuts over local Wi-Fi (v1.1) | Should |
| FR-25 | Pair an iPhone by QR code; reset pairing (v1.1) | Should |

**Non-functional requirements**

| Area | Target |
| --- | --- |
| Speed | Clipboard ready 2 s (USB) / 3 s (Wi-Fi) after the phone saves the file, median |
| Resources | Idle CPU under 2%, memory under 150 MB |
| Reliability | 0 missed screenshots in a 100-shot session; survives sleep, phone lock, Wi-Fi changes |
| Install | Per-user installer, no admin; portable zip |
| Privacy | Screenshots never leave the laptop; no telemetry |
| Security | Local network only; no secrets in the repo or logs; signed installer when a certificate exists |
| Compatibility | Pasted image works in Excel, Word, Teams, Outlook and browser tools |
| Accessibility | Full keyboard use; readable at 125% and 150% scaling |
