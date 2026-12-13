# Phase 9: Hardening and bug bash

## What was built and fixed
- **Memory (open issue from Phase 5)**: closing the window now destroys it (`create: false`; no `prevent_close`; exit without a code is prevented) and opening ShotHop creates it again at its last place this session, shown once its page has loaded. Tray requests made before the new page listens (screen, tray error, Wi-Fi reminder) are kept in `window::WindowRequests` and collected with the new `take_shell_requests` command. Closing the window cancels a QR pairing.
  - Idle in the tray (simulated phone, release, 2 min): **34.4 MB working set / 5.5 MB private working set / 7.1 MB commit** for ShotHop and everything under it, against 393 / 106 / 173 MB before. `--minimized`: 21 / 3.8 / 5 MB. CPU 0.05-0.06%. Window ready in 350-490 ms (reopen ~350 ms). Details: `docs/benchmarks.md`.
- **Bug: busy clipboard reordered screenshots.** A clipboard failure moved on to the next file, so an older screenshot could overwrite a newer one. It now stops the tick and retries for ~10 s (`MAX_CLIPBOARD_ATTEMPTS`).
- **Bug: baseline grew for ever / reused names missed.** Files deleted from listed folders are forgotten (missing folders keep theirs), and the set shrinks after a big clear-out (found by the soak: +2.7% heap).
- Plain-English messages: busy clipboard, full or read-only save folder, adb missing ("reinstall ShotHop"), adb crashed ("stopped unexpectedly (exit code N)").
- `docs/test-plan.md`: FR/NFR matrix (Win 10/11, Samsung/Huawei, USB/Wi-Fi, sleep, phone lock, network change, two phones, 100-shot run, large screenshots, unusual user names, `web/`).
- `scripts/perf-idle.ps1`: private working set, commit, a closed-to-tray run, open/reopen times.

## Tests added
- `tests/soak.rs`: 10,000 shots, random unplugs, USB/Wi-Fi switches, failed listings/pulls, busy clipboard: **0 missed, 0 duplicates, heap +0.25%** (cap allocator).
- `tests/faults.rs`: adb crash mid-pull and killed (partial file removed, retried, order kept), corrupt image via adb, adb missing (status card, version, watcher).
- `tests/clipboard_locked.rs`: another process holds the real clipboard: clear message in <5 s, works once released.
- `tests/unicode_paths.rs`: bundled adb from `Jörg Müller 张伟\AppData Local\ShotHop`; copy/save/copy-again under such a user; log redaction.
- Unit: `window::tests` (9), busy-clipboard order and give-up, save problems, baseline pruning and shrink, tall 1080x16,000 screenshot, image too large to decode, adb error messages; UI: pending tray requests in `App.test.tsx`, `takeShellRequests`.

## Gate results (local)
`pnpm install --frozen-lockfile`, `pnpm lint`, `pnpm test` (app 182, web 53), `pnpm version:check`, `cargo fmt --check`, `cargo clippy --all-targets -D warnings` (also `--features dev-cli`), `cargo test` (282 unit + integration incl. soak), dev-CLI tests, `tauri build --debug --no-bundle`, `pnpm --filter web lint` + `build`: all pass. `perf-idle.ps1`: PASS. Device tests skipped (no phone).

## Review (B7, whole codebase incl. `web/`)
Checked error handling, panics, blocking work, adb process cleanup (timeouts kill; `kill_on_drop`), temp files (TempDir; stale-folder cleanup), logs (error kinds; Redactor), `web/` (server-only API, safe links, no cookies). Fixed: the two bugs above.

## Known issues
None of high severity. Real-phone checks remain under "Needs a human check".

🤖 Generated with [Claude Code](https://claude.com/claude-code)
