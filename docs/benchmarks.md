# ShotHop benchmarks

## Idle CPU and memory (Phase 9, current)

**Method.** `scripts/perf-idle.ps1` copies the release `shothop.exe` (`tauri build --no-bundle`, LTO) into a temp folder next to the dev-only `fake-adb.exe` (renamed `adb.exe`: one simulated USB phone, no new screenshots), so all the normal loops run (device poll every 1.5 s, folder check every 1 s, Wi-Fi check, tray). Three runs, each sampled every 5 s with `Get-Process` and `Win32_PerfRawData_PerfProc_Process` after a warm-up:

- **window open**: started normally, window on screen;
- **closed to tray**: started normally, then the window is closed (`CloseMainWindow`, the same as the user's X) and left idle; afterwards ShotHop is started a second time, which opens the window again, and the time until its page has loaded is read from ShotHop's log (`main window ready in N ms`);
- **tray only**: started with `--minimized` (the start-with-Windows entry).

Memory columns: **WS** = working set; **private WS** = private working set (Task Manager's "Memory" column); **commit** = private bytes. "Tree" sums ShotHop and every process under it (WebView2's browser, GPU, network, renderer and utility processes, and the fake adb). Summed working sets count shared pages once per process, so tree WS overstates; tree private WS doesn't. CPU is a share of the whole machine (12 logical processors), as in Task Manager.

The target (idle CPU under 2%, memory under 150 MB) is checked in the tray, where a tray app idles: the script fails if ShotHop's own working set, or the tree's private working set, reaches 150 MB, or ShotHop's CPU averages 2%.

Date: 2026-12-13. Windows 11 Pro (10.0.26300). 2-minute runs (before: 1-minute runs).

**Before** (Phase 8 build: closing the window hid it):

| Run | Own CPU avg | Tree CPU avg | Own WS | Own private WS | Tree WS | Tree private WS | Tree commit | Processes |
|---|---|---|---|---|---|---|---|---|
| Window open | 0.06% | 0.12% | 40.5 MB | 5.6 MB | 398.5 MB | 106.3 MB | 172.9 MB | 7 |
| Closed to tray | 0.07% | 0.10% | 34.0 MB | 5.4 MB | 393.4 MB | 106.1 MB | 172.9 MB | 7 |
| Tray only (`--minimized`) | 0.06% | 0.10% | 34.1 MB | 5.6 MB | 396.2 MB | 109.3 MB | 176.4 MB | 7 |

**After** (Phase 9: closing the window destroys it, `create: false` at start, created again when opened; see `docs/DECISIONS.md`):

| Run | Own CPU avg | Tree CPU avg | Own WS | Own private WS | Tree WS | Tree private WS | Tree commit | Processes |
|---|---|---|---|---|---|---|---|---|
| Window open | 0.05% | 0.07% | 40.7 MB | 5.9 MB | 402.6 MB | 110.0 MB | 178.4 MB | 7 |
| Closed to tray | 0.06% | 0.06% | 34.4 MB | 5.5 MB | **34.4 MB** | **5.5 MB** | 7.1 MB | 1 |
| Tray only (`--minimized`) | 0.05% | 0.05% | 21.3 MB | 3.8 MB | **21.3 MB** | **3.8 MB** | 5.0 MB | 1 |

(Max values over each run; CPU max per 5 s sample stayed at or under 0.15%.) In the tray only ShotHop's own process is left (plus the short-lived fake adb calls), and memory stayed flat over each run. **Result: pass**, by every measure, with the window closed to the tray: 34 MB working set, 5.5 MB private, against 393 MB / 106 MB before.

**Opening the window** (page loaded, measured by the app): 380-490 ms at start, 350-355 ms when reopened from the tray (three runs). The window is shown only once its page has loaded, so it never flashes empty. With the window open, WebView2 still uses about 110 MB private (400 MB summed working set); that's the cost of showing the window, gone when it closes.

Reproduce: `powershell -NoProfile -ExecutionPolicy Bypass -File scripts/perf-idle.ps1` (add `-SkipBuild` to reuse the last release build). A real phone has not been measured yet (see "Needs a human check" in `docs/PROGRESS.md`).

## Soak (Phase 9)

`cargo test --test soak` (debug build): 10,000 simulated screenshots with random unplugs, failed listings and pulls, a busy clipboard, slow writes and USB/Wi-Fi switches with a new adb serial. Result (2026-12-13): **0 missed, 0 duplicates**, 6,750 ticks, 513 injected errors recovered from, the newest screenshot last on the clipboard, no temporary files left. Live heap (counted by the `cap` allocator wrapper), median over shots 2,000-3,000 vs 9,000-10,000: 254,865 B vs 255,492 B, **+0.25%** (target under 1%). The first run measured +2.67%: the baseline set kept its high-water capacity after a long unplugged stretch; it now shrinks after a big clear-out (`the_baseline_gives_memory_back_after_a_big_clear_out`). Takes about 3.5 minutes in a debug build.

**Phase 10.** The check failed once in CI at +1.47% (the soak passes under 1%): a `HashSet` that only loses entries keeps a table whose size depends on random hashing, one doubling being more than 1% of the heap. The set is now rebuilt after a removal, and three debug runs gave identical results: 253,312 B early, 253,814 B late, **+0.20%**, 0 missed, 0 duplicates.

## Idle CPU and memory (Phase 5, superseded)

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
