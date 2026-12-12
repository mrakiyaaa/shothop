# ShotHop benchmarks

## Idle CPU and memory (Phase 5)

**Simulated phone.** No phone was connected on the build PC, so the check ran with a simulated phone: `scripts/perf-idle.ps1` puts the release `shothop.exe` in a temp folder next to the dev-only `fake-adb.exe` (renamed `adb.exe`), which reports one USB phone ("Simulated Phone") with one old screenshot and nothing new. The app runs all its normal loops: the device poll every 1.5 s, the folder check every 1 s (one `adb shell` per tick), the Wi-Fi check, the tray and the window. Re-run with a real phone attached to confirm (see "Needs a human check" in `docs/PROGRESS.md`).

- Date: 2026-12-12. Windows 11 Pro (10.0.26300), 12 logical processors. Release build (`tauri build --no-bundle`, LTO).
- Each run: 15 s warm-up, then 2 minutes sampled every 5 s with `Get-Process`.
- CPU is a share of the whole machine (as in Task Manager). "Own" is `shothop.exe`; "with WebView2" adds the WebView2 processes ShotHop starts (and the fake adb while it runs).

| Run | Own CPU avg | Own CPU max (5 s) | CPU with WebView2, avg | Own working set (max) | Own private bytes (max) | Working set with WebView2 (max) |
|---|---|---|---|---|---|---|
| Window open | 0.05% | 0.13% | 0.10% | 33.9 MB | 6.1 MB | 407.6 MB |
| Tray only (`--minimized`) | 0.07% | 0.18% | 0.15% | 28.6 MB | 6.1 MB | 405.1 MB |

Target: idle CPU under 2% and memory under 150 MB. **ShotHop's own process passes** with a wide margin. Memory stayed flat over both runs (no growth).

The WebView2 total is reported for honesty: WebView2 is the shared Edge runtime (browser, GPU, network, renderer and utility processes), and per-process working sets count shared pages more than once, so the sum overstates what ShotHop adds. Reducing WebView2's footprint while the window is hidden (for example its memory-usage target) is a candidate for Phase 9.

Reproduce: `powershell -NoProfile -ExecutionPolicy Bypass -File scripts/perf-idle.ps1` (add `-SkipBuild` to reuse the last release build).

## Screenshot latency (Phase 3)

Simulated phone, release build, 1080 x 2400 screenshots: detection to clipboard median 493 ms; phone save to clipboard median 1,041 ms. Real-phone numbers are still to be measured (see `docs/PROGRESS.md`).
