# ShotHop build progress
RUN: ACTIVE
CURRENT: Phase 3

Device tests: NOT RUNNING. On 2026-12-12 `adb devices -l` listed no phone and Windows showed no Android USB device. Every device check is skipped and listed under "Needs a human check".

| Phase | Status | PR | Merged | Notes |
|---|---|---|---|---|
| 1 Foundation | DONE | #1 | 2026-12-12 | Gates pass locally and in CI (Windows). Dev app shows bundled adb 1.0.41 (Platform-Tools 37.0.3). CI rustc 1.100 uses the new Cargo build-dir layout (test exes in `target/debug/build/<pkg>/<hash>/`). |
| 2 Device layer | DONE | #2 | 2026-12-12 | Gates pass locally and in CI. Polls `adb devices -l` every 1.5 s; app starts the adb server on launch and stops it on exit. Tailwind v4 + shadcn/ui set up. Device test not run (no phone). |
| 3 Screenshot pipeline | TODO | | | |
| 4 Wi-Fi | TODO | | | |
| 5 App shell | TODO | | | |
| 6 Wizard, help and safety | TODO | | | |
| 7 Packaging and release | TODO | | | |
| 8 Landing page | TODO | | | |
| 9 Hardening | TODO | | | |
| 10 v1.0 release candidate | TODO | | | |

## Needs a human check
- No phone was connected at the start of the run, so all device tests (Phases 2–5, 10) are unverified on real hardware.
- Phase 1: no device checks in this phase. Optional: run `pnpm dev` with a phone plugged in to confirm the bundled adb loads its DLLs on another PC.
- Phase 2: with a phone connected and USB debugging allowed, run `cd app/src-tauri && cargo test --test device -- --ignored` (the core must report the phone's real model within 2 s of the adb server being up).
- Phase 2: plug in a phone with `pnpm dev` running and check the status card: "Waiting for you to tap Allow" until you tap Allow, then the model and "USB"; unplugging returns to "No phone connected".
- Phase 2: with two phones connected, check the "Phone to use" picker switches the active phone.
- Phase 2: confirm on Samsung and Huawei phones that `adb devices -l` output matches the parser's samples (model names, `usb:` field).

## Blocked
- (none)
