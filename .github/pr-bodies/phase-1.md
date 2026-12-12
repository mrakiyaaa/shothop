## Phase 1: Foundation

### What was built

- `CLAUDE.md` with the product summary, layout, commands, architecture and coding rules.
- Root scripts `dev`, `build`, `lint`, `test`, `format` (plus `build:debug`, `dev:site`, `fetch-adb`) using `pnpm --filter`.
- Tooling: ESLint (flat config) + Prettier for `app/` and `site/` (Astro plugins for the site), `tsc --noEmit` in the app lint, Vitest + Testing Library (jsdom) for the UI, rustfmt + clippy (`unwrap_used`/`expect_used` denied outside tests) and `cargo test`.
- Open-source files: `LICENSE` (MIT, Akila Lakshitha), `README.md`, `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md` (Contributor Covenant 2.1), `SECURITY.md`, bug and feature issue forms, PR template with an FR checklist. Private vulnerability reporting enabled on the repo.
- `scripts/fetch-adb.ps1`: downloads the latest Platform-Tools for Windows, checks adb.exe's Google Authenticode signature, and places `adb-x86_64-pc-windows-msvc.exe`, `AdbWinApi.dll` and `AdbWinUsbApi.dll` in `app/src-tauri/binaries/` (git-ignored except `.gitkeep`). Idempotent; `-Force` re-downloads; temp files cleaned up.
- `tauri.conf.json`: `externalBin: ["binaries/adb"]` and the two DLLs as resources mapped next to the exe (works in `target/<profile>/` and the install folder).
- `tauri-plugin-shell` (Rust only) and the `adb_version` command: runs the sidecar with a 15 s timeout (kills adb on timeout), parses the version, never exposes the install path. Typed wrapper in `app/src/lib/api.ts`; the placeholder screen shows the version or a clear error.
- `.github/workflows/ci.yml`: `windows-latest`, pnpm + Rust caches, `fetch-adb.ps1`, then every gate from B5 except the device test.

### FRs covered

- [x] FR-19 adb bundled; nothing else to install (sidecar wiring and version check)

### Tests added

- Rust (10): version parsing (current output, old output, garbage, empty, no path leak), error serialization, sidecar path resolution, fetched source binaries present, sidecar + DLLs copied into the build output, resolved sidecar runs `adb version`.
- UI (6): the version renders (with and without Platform-Tools release), loading state, error state, `errorMessage` helper.

### Gate results (local, Windows 11)

| Gate | Result |
| --- | --- |
| `pnpm install --frozen-lockfile` | pass |
| `pnpm lint` | pass |
| `pnpm test` | pass (6 tests) |
| `cargo fmt --check` | pass |
| `cargo clippy --all-targets -- -D warnings` | pass |
| `cargo test` | pass (10 tests) |
| `pnpm --filter app tauri build --debug --no-bundle` | pass |
| `pnpm --filter site build` | pass |

### End-to-end results

- The debug build (`target/debug/shothop.exe`) opens and shows "Bundled adb version 1.0.41 (Platform-Tools 37.0.3-16887417)".
- Device tests: none in this phase; no phone connected during the run.

### Known issues

- Tailwind/shadcn setup deferred to Phase 2; webview CSP still `null` until Phase 5 (see `docs/DECISIONS.md`).

🤖 Generated with [Claude Code](https://claude.com/claude-code)
