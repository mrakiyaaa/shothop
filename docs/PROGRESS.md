# ShotHop build progress
RUN: ACTIVE
CURRENT: Phase 4

Device tests: NOT RUNNING. On 2026-12-12 `adb devices -l` listed no phone and Windows showed no Android USB device. Every device check is skipped and listed under "Needs a human check".

| Phase | Status | PR | Merged | Notes |
|---|---|---|---|---|
| 1 Foundation | DONE | #1 | 2026-12-12 | Gates pass locally and in CI (Windows). Dev app shows bundled adb 1.0.41 (Platform-Tools 37.0.3). CI rustc 1.100 uses the new Cargo build-dir layout (test exes in `target/debug/build/<pkg>/<hash>/`). |
| 2 Device layer | DONE | #2 | 2026-12-12 | Gates pass locally and in CI. Polls `adb devices -l` every 1.5 s; app starts the adb server on launch and stops it on exit. Tailwind v4 + shadcn/ui set up. Device test not run (no phone). |
| 3 Screenshot pipeline | DONE | #3 | 2026-12-12 | Gates pass locally and in CI. Simulated (no phone): detection to clipboard median 493 ms, phone save to clipboard median 1,041 ms (release, 1080x2400). Soak: 1,000 simulated shots, 0 missed, 0 duplicates. `shothop-dev` needs `--features dev-cli`. Device tests not run (no phone). |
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
- Phase 3: with a phone connected, run `powershell -NoProfile -ExecutionPolicy Bypass -File scripts/e2e-device.ps1 -Iterations 20 -Reconnect -Release`: 20 passes in a row, median latency 2 s or less, and the disconnect (`adb reconnect`) test copies the screenshot taken during the gap. Only simulated latencies were measured.
- Phase 3: take real screenshots with the phone's buttons on Samsung (One UI) and Huawei (EMUI/HarmonyOS) and check `pnpm dev` copies each one; confirm their screenshot folders are among the watched ones (`/sdcard/Pictures/Screenshots`, `/sdcard/DCIM/Screenshots`, `/sdcard/Screenshots`).
- Phase 3: paste a copied screenshot into Excel, Word, Teams and Outlook and check it lands as a picture (the clipboard holds PNG + bitmap formats; checked only with the Windows Forms clipboard API).
- Phase 3: unplug the phone, take two screenshots, plug it back in and check both are copied (newest last on the clipboard).

## Blocked
- (none)
