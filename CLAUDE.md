# ShotHop: notes for Claude Code

**ShotHop** is a Windows 10/11 tray app that copies every new Android screenshot to the Windows clipboard over USB or Wi-Fi, ready for Ctrl+V. From v1.1 an iPhone can push screenshots too, through a Shortcut, to a local HTTP receiver (off by default). Free and open source (MIT), no accounts, no cloud, no telemetry. App identifier: `com.lakshitha.shothop`.

The full build plan, phase by phase, is in [`docs/AGENT_RUNBOOK.md`](docs/AGENT_RUNBOOK.md). Read it before any phase work. Requirements: [`docs/requirements.md`](docs/requirements.md). Progress: [`docs/PROGRESS.md`](docs/PROGRESS.md). Decisions: [`docs/DECISIONS.md`](docs/DECISIONS.md). Test matrix: [`docs/test-plan.md`](docs/test-plan.md).

## Monorepo layout

| Path | What |
| --- | --- |
| `app/` | Tauri 2 desktop app: React + TypeScript + Vite UI |
| `app/src/lib/api.ts` | Typed wrappers for every Tauri command (the UI's only door to Rust) |
| `app/src/components/` | React components; `components/ui/` holds shadcn/ui components (add more with `pnpm dlx shadcn@latest add <name>` from `app/`) |
| `app/src/hooks/` | React hooks: `useDeviceStatus`, `usePipelineStatus`, `useWifiStatus` (each follows its core event), `useHistory` (last 20 screenshots), `useSettings`, `useShellEvents` (tray asks for a screen), `useWifiReminder`, `useLogExport`, `useUpdates` (update banner and Settings > About), `useIphoneStatus` (iPhone receiver status + reset pairing) |
| `app/src/lib/wizard.ts` | First-run wizard state machine (pure reducer; `SetupWizard` renders it). Phone steps per brand in `lib/phoneGuides.ts`, troubleshooting topics in `lib/troubleshooting.ts` |
| `app/src/components/IphoneSetup.tsx` | iPhone panel (main window and wizard): shortcut QR, pairing QR (hidden after first contact), Back Tap steps, status; `IphoneScreen`, `ResetIphonePairing`; `lib/iphone.ts` (status line) |
| `app/src/config/iphone.ts` | `iphoneShortcutUrl`: the iCloud link of the Send to ShotHop shortcut (empty on purpose: everyone builds the shortcut from the setup guide; recipe in `docs/iphone-shortcut.md`), and `iphoneSetupUrl`: the website's iPhone setup guide (QR + button while the link is empty; equal to `IPHONE_GUIDE_URL` in `commands.rs`, tested) |
| `app/src/assets/wizard/` | Wizard pictures (placeholders until real phone screenshots replace them; see its README) |
| `app/scripts/screens.mjs` | Renders every screen into `docs/screens/` (`pnpm --filter app screens`; Vite + system Edge via `playwright-core`, fake Tauri core) |
| `app/src-tauri/` | Rust core (crate `shothop`, lib `shothop_lib`) |
| `app/src-tauri/src/adb/` | Everything that runs the bundled adb: `client.rs` (`Adb`), `devices.rs` (parser), `manager.rs` (`DeviceManager`) |
| `app/src-tauri/src/screenshot/` | Screenshot pipeline: `ScreenshotSource` trait (`mod.rs`), `AdbSource`, phone shell scripts and parsers (`listing.rs`), `Pipeline` (watch, baseline, copy, last-20 history), clipboard, decode, `resize.rs` (image size, previews), save, and `sim.rs` (simulated phone + clipboard for tests) |
| `app/src-tauri/src/settings.rs` | `AppSettings` (`settings.json` in `tauri-plugin-store`), validation, `SettingsManager`, applying settings to the pipeline |
| `app/src-tauri/src/tray.rs` | What the tray shows (`tray_view`, pure and tested) and the four status icons |
| `app/src-tauri/src/window.rs` | The main window's life cycle without Tauri: `WindowRequests` keeps tray requests until a new window's page listens (`take_shell_requests`), one window created at a time, last place this session |
| `app/src-tauri/src/shell.rs` | Tauri glue: tray icon + menu (`AppTray`), creating/showing the window, `shell-action`/`shell-error` events, the settings store |
| `app/src-tauri/src/logging.rs` | Rotating log files (`tauri-plugin-log`, `shothop.log` in the app's log folder) and the stderr logger for dev tools |
| `app/src-tauri/src/privacy.rs` | `Redactor`: replaces the user name, home folder, computer name and inline images in log lines and exports |
| `app/src-tauri/src/support.rs` | Export logs: zip with the logs and `about.txt` (app, Windows, adb versions) |
| `app/src-tauri/src/reminder.rs` | `WifiReminder`: when to remind to turn off Wireless debugging (once per session) |
| `app/src-tauri/src/updater.rs` | Updates (FR-21): `UpdateManager` over an `UpdateSource` trait (`TauriUpdates` = `tauri-plugin-updater`): checks on start and every 6 hours, Update now (download + signature check) then Restart now (stops adb, runs the installer), Later (24 h) and Skip this version kept in `updates.json`, one notification per version, `[critical]` notes, pre-releases ignored |
| `app/src-tauri/src/notify.rs` | "Screenshot copied" notification with preview (`tauri-winrt-notification`) and the chime (`rodio`), each switchable, one per burst |
| `app/src-tauri/src/wifi/` | Wi-Fi: `parse.rs` (mdns, pair, connect, `ip` output), `qr.rs` (QR credentials + SVG), `flows.rs` (QR pairing, pairing code, cable once, reconnect over a `WifiAdb` trait), `saved.rs` (saved phones + mode), `manager.rs` (`WifiManager`: pairing, auto-reconnect, mode switch), `app.rs` (`tauri-plugin-store` + `DeviceView` glue), `fake.rs` (fake phone network for tests) |
| `app/src-tauri/src/iphone/` | Receive from iPhone (FR-24, FR-25): `token.rs` (32-byte token, constant-time compare), `net.rs` (allowed peers: private, link-local, loopback; addresses, `<host>.local`), `request.rs` (25 MB cap, PNG/JPEG sniffing, multipart, 2/s rate limit, JSON errors), `server.rs` (hyper 1, separate IPv4/IPv6 sockets, port fallback, `/v1/ping`, `/v1/screenshots`), `source.rs` (`IphoneSource`: push inbox behind `ScreenshotSource`), `manager.rs` (`IphoneReceiver`: want/sync on/off, pairing payload + QR, reset, `iphone-status` event; token in `iphone.json`) |
| `app/src-tauri/src/bin/fake-adb.rs` | Dev-only stand-in for `adb.exe` (one simulated USB phone) used by `scripts/perf-idle.ps1`; `--features dev-cli` |
| `app/src-tauri/src/bin/shothop-dev.rs` | Dev-only CLI, built with `--features dev-cli`: `shothop-dev watch --once --timeout 15`, `shothop-dev simulate --count 20`, `shothop-dev wifi cable`, `shothop-dev wifi drop-test --address IP:PORT`, `shothop-dev iphone --token T [--port P] [--count N]` (real receiver + real clipboard) |
| `app/src-tauri/tests/` | `device.rs` (real phone, ignored by default: `cargo test --test device -- --ignored`), `pipeline.rs` (simulated harness + 1,000-shot soak), `clipboard.rs` (the one real-clipboard test), `log_export.rs` (export zip scanned for the real user name and home folder, read at run time), `faults.rs` (adb crash mid-pull, adb missing, corrupt image), `clipboard_locked.rs` (another process holds the real clipboard), `unicode_paths.rs` (folders with spaces and non-English letters), `soak.rs` (10,000 shots, heap growth under 1%; ~3.5 min), `iphone.rs` (receiver over real HTTP: auth, limits, errors, pipeline handoff) |
| `app/src-tauri/binaries/` | adb sidecar + DLLs, downloaded by `scripts/fetch-adb.ps1`, never committed |
| `web/` | Landing page: Next.js (App Router, Cache Components) + Tailwind v4 + shadcn/ui, deployed on Vercel (Root Directory `web`; the human connects it, see [`docs/deploying-web.md`](docs/deploying-web.md)) |
| `web/src/config/brand.ts` | Name, links, colours (from the app's theme and icon) and `siteUrl()`; the only place to change them |
| `web/src/lib/releases.ts` | GitHub Releases API: parse, pick the installer, `fetchReleases` (injectable fetch, null on any failure); `lib/github.ts` wraps it in `"use cache"` + `cacheLife("hours")` (ISR) and reads the optional `GITHUB_TOKEN` |
| `web/src/content/iphone-setup.ts` | The 7 iPhone setup steps: the one source for `/iphone-setup` (`components/iphone-setup/`: guide with hash steps, keys, swipe; drawn phone screens) and the generated part of `docs/iphone-shortcut.md` (`UPDATE_IPHONE_DOC=1 pnpm --filter web test` rewrites it; a test keeps them equal) |
| `web/src/lib/changelog.ts` | Small Markdown reader for release notes; `components/markdown.tsx` renders it as elements (never raw HTML) |
| `web/src/app/` | Pages: `/`, `/setup`, `/iphone-setup` (`/iphone` redirects there), `/privacy`, `/changelog`, plus `sitemap.ts`, `robots.ts`, `opengraph-image.tsx`, `icon.svg` (a copy of the app icon; a test keeps them equal) |
| `web/e2e/` | Playwright smoke tests against `next build && next start` (system Chrome); `web/scripts/lighthouse.mjs` runs Lighthouse on Home and Setup |
| `scripts/` | Helper scripts: `fetch-adb.ps1`, `version.mjs` (one app version), `package-release.ps1` (installer, portable zip, latest.json, checksums, notes), e2e and perf scripts |
| `.github/workflows/release.yml` | On `v*` tags: build, optional code signing, draft GitHub Release. Checklist: [`docs/releasing.md`](docs/releasing.md) |
| `docs/` | Runbook, requirements, progress, decisions |

pnpm workspaces (`pnpm-workspace.yaml`): packages `app` and `web`.

## Commands (from the repo root)

| Task | Command |
| --- | --- |
| Fetch adb (once, before any Rust build) | `pnpm fetch-adb` |
| Run the app in dev | `pnpm dev` |
| Run the landing page in dev | `pnpm dev:web` |
| Build everything (release) | `pnpm build` |
| Debug build of the app, no installer | `pnpm build:debug` |
| Lint (tsc, ESLint, Prettier check; app and web) | `pnpm lint` |
| UI tests (Vitest + Testing Library; app and web) | `pnpm test` |
| Format | `pnpm format` |
| Rust format / lint / test | `cd app/src-tauri && cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test` |
| Landing page lint / build | `pnpm --filter web lint && pnpm --filter web build` |
| Landing page smoke tests (builds, starts `next start` on port 3100, system Chrome) | `pnpm --filter web e2e` |
| Landing page Lighthouse (after `pnpm --filter web build`; 95+ in all four categories) | `pnpm --filter web lighthouse` |
| Dev CLI lint / tests | `cd app/src-tauri && cargo clippy --all-targets --features dev-cli -- -D warnings && cargo test --features dev-cli --bin shothop-dev --bin fake-adb` |
| Idle CPU/memory check (release build, simulated phone) | `powershell -NoProfile -ExecutionPolicy Bypass -File scripts/perf-idle.ps1 [-Seconds 120] [-SkipBuild]` |
| Check / set the app version (source: `tauri.conf.json`) | `pnpm version:check` / `pnpm version:set 1.2.3` |
| Regenerate icons from `icons/icon.svg` | `pnpm --filter app icons` |
| Render screens into `docs/screens/` | `pnpm --filter app screens` |
| Updater integration test (local server, throwaway key, debug build; quit ShotHop first, rebuild after) | `powershell -NoProfile -ExecutionPolicy Bypass -File scripts/e2e-updater.ps1` |
| Device end-to-end test (phone attached; exits 0 with a message if none) | `powershell -NoProfile -ExecutionPolicy Bypass -File scripts/e2e-device.ps1 [-Iterations 20] [-Reconnect] [-Release] [-Serial S]` |
| iPhone receiver end-to-end (no phone; real HTTP upload of a 1179x2556 PNG to the real clipboard; a gate) | `powershell -NoProfile -ExecutionPolicy Bypass -File scripts/e2e-iphone-sim.ps1 [-Iterations 3] [-Port 47850]` |
| Wi-Fi device test (USB phone on the PC's Wi-Fi; exits 0 if none) | `powershell -NoProfile -ExecutionPolicy Bypass -File scripts/e2e-wifi.ps1 [-Iterations 3] [-ReconnectLimit 10]` |

The Rust build fails if `app/src-tauri/binaries/` is empty: run `pnpm fetch-adb` first.

## Architecture rules

- The **Rust core owns all ADB, file and clipboard work.** The UI never runs processes or touches files.
- The UI talks to Rust **only through typed Tauri commands and events**. Each command has a typed wrapper in `app/src/lib/api.ts` whose types mirror the Rust structs (`serde(rename_all = "camelCase")`).
- Every adb call goes through the `adb::Adb` client (the bundled sidecar in the app, never a system adb) with a timeout; on timeout the process is killed. The app starts the adb server on launch and stops it on exit.
- Wi-Fi flows go through the **`WifiAdb` trait** and are tested against `wifi::fake::FakeNet`; `adb connect` exits 0 on failure, so read its text. The screenshot baseline is keyed by the phone's hardware serial (`ro.serialno`), so it survives Wi-Fi port changes and USB/Wi-Fi switches. Device findings go in `docs/device-notes.md`.
- Screenshot sources sit behind a **`ScreenshotSource` trait** so an iPhone source can be added in v2. The pipeline takes the active phone from `DeviceManager::status().active` and must never treat a failed adb call as an empty folder (phone scripts end with a marker).
- Tests never touch the real clipboard except the single test in `tests/clipboard.rs`; use `screenshot::sim::MemoryClipboard`.
- Command errors reach the UI as plain-English strings.
- The app is a tray app: closing the window **destroys** it (frees WebView2's ~100 MB; `create: false` in `tauri.conf.json`) and opening ShotHop creates it again; anything sent to the window must survive that (go through `WindowRequests`, or have a `get_*` command the page calls on mount). The app never quits when the window closes, Quit is in the tray menu, `--minimized` starts it hidden (the start-with-Windows entry). Tray updates go through `AppTray::update`, which posts to the main thread; never call tray or menu methods from core threads directly.
- The webview has a strict CSP (`img-src 'self' data:`): images reach the UI as `data:` URLs from Rust, never as file paths.
- Logs never contain screenshots, file contents, user names or local paths. Use `log::info!`/`warn!` (they go to `shothop.log`); every line also passes through `privacy::Redactor`, but don't rely on it: log error kinds, not error text. The webview has no `log:` permission.
- Updates: the version lives in `tauri.conf.json` only (`pnpm version:set`). The updater is driven from Rust; the webview has no `updater:` permission. The banner (`UpdateBanner`) downloads only on Update now and installs only on Restart now; never restart without the user's click. Only the public key is in the repo; the private key lives in `%USERPROFILE%\.shothop-keys\` and the `TAURI_SIGNING_PRIVATE_KEY(_PASSWORD)` secrets. Releases are drafts; never publish one.
- Landing page (`web/`): every page is static or ISR (`"use cache"` with `cacheLife`); no analytics, tracking or cookies; the GitHub API is read only on the server, and every failure shows the Releases page link instead. The agent never deploys to or logs in to Vercel.
- iPhone receiver: off unless `iphoneReceiver` is on; toggling calls `IphoneReceiver::want` then `sync` (the latest wish wins), and off means the listening sockets are closed. It accepts only private, link-local and loopback peers and a `Bearer` token compared in constant time; replies are JSON with no CORS headers. Never log or send the token to the UI except inside the pairing payload/QR; never log image data. Pushed screenshots go through `Pipeline::deliver` (same copy, history, save and notification path as Android).
- First run: `setupDone` in `settings.json` decides whether the window opens on the setup wizard. With `--minimized` the window stays hidden; the wizard waits for the first time the user opens it.

## Coding rules

- Work on `develop`; ship each phase with a PR from `develop` into `master`. Conventional Commits (`feat(scope): ...`, `fix: ...`, `test: ...`, `ci: ...`, `docs: ...`), one logical change per commit.
- Never force-push, rewrite `master`, use `--no-verify`, or delete `master`/`develop`.
- Run every quality gate (runbook B5) before each push and merge.
- No `unwrap()`/`expect()` outside tests (clippy warns, and warnings are errors).
- Never weaken tests or lints to make them pass: no module-wide `#[allow(...)]`, no `@ts-ignore` or `eslint-disable` without a reason on the same line.
- A fix to earlier code comes with a regression test.
- Record every non-obvious choice in `docs/DECISIONS.md`.
- Never commit secrets; keys live outside the repo.
