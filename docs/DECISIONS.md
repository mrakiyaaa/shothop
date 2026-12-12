# ShotHop decisions log

Decisions made during the autonomous build (runbook Part B1). Decisions fixed in Part B2 are not repeated here.

| Date | Decision | Reason | Alternatives |
|---|---|---|---|
| 2026-12-12 | Keep `master` as the default branch; no rename step | The repo was created with `master` as its default branch | — |
| 2026-12-12 | Run without device tests | No phone attached at the start of the run (`adb devices` empty) | Wait for a phone (rejected: the run must not wait for input) |
| 2026-12-12 | Note that the GitHub repo is already public | Found public at the start of the run; the runbook assumed private. Visibility was not changed; releases stay drafts | Make it private (rejected: changing visibility is outside the agent's limits) |
| 2026-12-12 | Call `gh` by adding `C:\Program Files\GitHub CLI` to PATH in Git Bash | `gh` is installed but not on Git Bash's PATH | — |
| 2026-12-12 | Rename the Rust crate to `shothop` (lib `shothop_lib`) and the product to `ShotHop`; window 400 x 560 | The scaffold used the template names `app`/`app_lib`; the exe and window should carry the product name | Keep `app` (rejected: confusing exe and log names) |
| 2026-12-12 | Ship `AdbWinApi.dll` and `AdbWinUsbApi.dll` as `resources` mapped to the resource root | On Windows the resource root is the exe folder (dev `target/<profile>/` and the install dir), so the DLLs sit next to `adb.exe` where Windows loads them from; a Rust test checks this | Copy DLLs in a build script (rejected: duplicates what Tauri already does) |
| 2026-12-12 | `fetch-adb.ps1` checks adb.exe's Authenticode signature (valid, `O=Google LLC`) instead of a checksum | Google publishes no checksum for the `platform-tools-latest` zip, and the runbook asks for the latest version | Pin a version and its SHA-256 (rejected: the runbook asks for latest; can revisit for releases) |
| 2026-12-12 | Run adb with `spawn` + raw output + a 15 s timeout that kills the process, not `Command::output()` | `output()` can't be cancelled, so a hung adb would leak; this is the base for Phase 2's `Adb` client | — |
| 2026-12-12 | `tauri-plugin-shell` is used from Rust only; the webview gets no `shell:` permission and the JS shell package isn't installed | Architecture rule: the UI reaches Rust only through typed commands | — |
| 2026-12-12 | Clippy `unwrap_used`/`expect_used` set to warn (errors under `-D warnings`), allowed in tests via `clippy.toml` | Enforces "no unwrap outside tests" (B7) automatically | Review only (rejected: easy to miss) |
| 2026-12-12 | ESLint (flat config) and Prettier per package, sharing a root `.prettierrc.json`; `lint` = `tsc --noEmit` + ESLint `--max-warnings 0` + `prettier --check` | Each package keeps its own plugins (React vs Astro); one style everywhere | One root ESLint config (rejected: mixes React and Astro plugins) |
| 2026-12-12 | Defer Tailwind CSS + shadcn/ui setup to Phase 2, when the first real component (status card) is built | Phase 1 has only a placeholder screen; avoids carrying unused styling setup | Add now (fine too; no benefit yet) |
| 2026-12-12 | Leave the webview CSP at the template's `null` for now; set a strict CSP in Phase 5 (app shell) | The UI has no external content yet; Phase 5 finalises the UI and can test the CSP against it | Set now (rejected: would need retesting every phase) |
| 2026-12-12 | Code of Conduct and SECURITY.md point to GitHub private vulnerability reporting, which was enabled on the repo | Gives a private contact without publishing a personal email | Personal email (rejected: privacy) |
| 2026-12-12 | CI: `windows-latest`, `pnpm/action-setup@v6` (version from `packageManager`), `actions/setup-node@v7` with Node `lts/*` and pnpm cache, `dtolnay/rust-toolchain@stable`, `Swatinem/rust-cache@v2` | Current major versions; Node LTS satisfies both packages' engines | — |
