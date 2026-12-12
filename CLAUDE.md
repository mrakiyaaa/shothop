# ShotHop: notes for Claude Code

**ShotHop** is a Windows 10/11 tray app that copies every new Android screenshot to the Windows clipboard over USB or Wi-Fi, ready for Ctrl+V. Free and open source (MIT), no accounts, no cloud, no telemetry. App identifier: `com.lakshitha.shothop`.

The full build plan, phase by phase, is in [`docs/AGENT_RUNBOOK.md`](docs/AGENT_RUNBOOK.md). Read it before any phase work. Requirements: [`docs/requirements.md`](docs/requirements.md). Progress: [`docs/PROGRESS.md`](docs/PROGRESS.md). Decisions: [`docs/DECISIONS.md`](docs/DECISIONS.md).

## Monorepo layout

| Path | What |
| --- | --- |
| `app/` | Tauri 2 desktop app: React + TypeScript + Vite UI |
| `app/src/lib/api.ts` | Typed wrappers for every Tauri command (the UI's only door to Rust) |
| `app/src/components/` | React components; `components/ui/` holds shadcn/ui components (add more with `pnpm dlx shadcn@latest add <name>` from `app/`) |
| `app/src/hooks/` | React hooks: `useDeviceStatus`, `usePipelineStatus`, `useWifiStatus` (each follows its core event) |
| `app/src-tauri/` | Rust core (crate `shothop`, lib `shothop_lib`) |
| `app/src-tauri/src/adb/` | Everything that runs the bundled adb: `client.rs` (`Adb`), `devices.rs` (parser), `manager.rs` (`DeviceManager`) |
| `app/src-tauri/src/screenshot/` | Screenshot pipeline: `ScreenshotSource` trait (`mod.rs`), `AdbSource`, phone shell scripts and parsers (`listing.rs`), `Pipeline` (watch, baseline, copy), clipboard, decode, save, and `sim.rs` (simulated phone + clipboard for tests) |
| `app/src-tauri/src/wifi/` | Wi-Fi: `parse.rs` (mdns, pair, connect, `ip` output), `qr.rs` (QR credentials + SVG), `flows.rs` (QR pairing, pairing code, cable once, reconnect over a `WifiAdb` trait), `saved.rs` (saved phones + mode), `manager.rs` (`WifiManager`: pairing, auto-reconnect, mode switch), `app.rs` (`tauri-plugin-store` + `DeviceView` glue), `fake.rs` (fake phone network for tests) |
| `app/src-tauri/src/bin/shothop-dev.rs` | Dev-only CLI, built with `--features dev-cli`: `shothop-dev watch --once --timeout 15`, `shothop-dev simulate --count 20`, `shothop-dev wifi cable`, `shothop-dev wifi drop-test --address IP:PORT` |
| `app/src-tauri/tests/` | `device.rs` (real phone, ignored by default: `cargo test --test device -- --ignored`), `pipeline.rs` (simulated harness + 1,000-shot soak), `clipboard.rs` (the one real-clipboard test) |
| `app/src-tauri/binaries/` | adb sidecar + DLLs, downloaded by `scripts/fetch-adb.ps1`, never committed |
| `site/` | Astro landing page |
| `scripts/` | PowerShell helper scripts |
| `docs/` | Runbook, requirements, progress, decisions |

pnpm workspaces (`pnpm-workspace.yaml`): packages `app` and `site`.

## Commands (from the repo root)

| Task | Command |
| --- | --- |
| Fetch adb (once, before any Rust build) | `pnpm fetch-adb` |
| Run the app in dev | `pnpm dev` |
| Run the site in dev | `pnpm dev:site` |
| Build everything (release) | `pnpm build` |
| Debug build of the app, no installer | `pnpm build:debug` |
| Lint (tsc, ESLint, Prettier check) | `pnpm lint` |
| UI tests (Vitest + Testing Library) | `pnpm test` |
| Format | `pnpm format` |
| Rust format / lint / test | `cd app/src-tauri && cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test` |
| Site build | `pnpm --filter site build` |
| Dev CLI lint / tests | `cd app/src-tauri && cargo clippy --all-targets --features dev-cli -- -D warnings && cargo test --features dev-cli --bin shothop-dev` |
| Device end-to-end test (phone attached; exits 0 with a message if none) | `powershell -NoProfile -ExecutionPolicy Bypass -File scripts/e2e-device.ps1 [-Iterations 20] [-Reconnect] [-Release] [-Serial S]` |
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
- Logs never contain screenshots, file contents, user names or local paths.

## Coding rules

- Work on `develop`; ship each phase with a PR from `develop` into `master`. Conventional Commits (`feat(scope): ...`, `fix: ...`, `test: ...`, `ci: ...`, `docs: ...`), one logical change per commit.
- Never force-push, rewrite `master`, use `--no-verify`, or delete `master`/`develop`.
- Run every quality gate (runbook B5) before each push and merge.
- No `unwrap()`/`expect()` outside tests (clippy warns, and warnings are errors).
- Never weaken tests or lints to make them pass: no module-wide `#[allow(...)]`, no `@ts-ignore` or `eslint-disable` without a reason on the same line.
- A fix to earlier code comes with a regression test.
- Record every non-obvious choice in `docs/DECISIONS.md`.
- Never commit secrets; keys live outside the repo.
