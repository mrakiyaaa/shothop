# ShotHop build progress
RUN: ACTIVE
CURRENT: Phase 2

Device tests: NOT RUNNING. On 2026-12-12 `adb devices -l` listed no phone and Windows showed no Android USB device. Every device check is skipped and listed under "Needs a human check".

| Phase | Status | PR | Merged | Notes |
|---|---|---|---|---|
| 1 Foundation | DONE | #1 | 2026-12-12 | Gates pass locally and in CI (Windows). Dev app shows bundled adb 1.0.41 (Platform-Tools 37.0.3). CI rustc 1.100 uses the new Cargo build-dir layout (test exes in `target/debug/build/<pkg>/<hash>/`). |
| 2 Device layer | TODO | | | |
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

## Blocked
- (none)
