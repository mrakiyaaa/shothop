# ShotHop requirements (v1, plus v1.1)

Source: docs/AGENT_RUNBOOK.md Part D.

## Product

ShotHop is a Windows 10/11 tray app. Connect an Android phone (USB on Android 8+, Wi-Fi pairing on Android 11+). Every new screenshot on the phone lands on the Windows clipboard within about 2 seconds, ready for Ctrl+V into Excel. Free and open source (MIT). No accounts, no cloud, no telemetry. macOS and Linux are out of scope. From v1.1 an iPhone can send screenshots too, through an Apple Shortcut over the local Wi-Fi (no App Store app).

## Functional requirements

| ID | Requirement | Priority |
| --- | --- | --- |
| FR-01 | Connect over USB; detect the phone as soon as it's plugged in | Must |
| FR-02 | Pair over Wi-Fi by QR code (Android 11+) | Must |
| FR-03 | Pair over Wi-Fi with the 6-digit code, as a fallback | Must |
| FR-04 | Set up Wi-Fi with the cable once, for Android 10 and older | Should |
| FR-05 | Remember paired phones; reconnect automatically on start | Must |
| FR-06 | Reconnect after a drop or unplug; copy screenshots taken while disconnected | Must |
| FR-07 | Switch between USB and Wi-Fi at any time | Must |
| FR-08 | Show connection status (phone, USB/Wi-Fi, waiting, needs Allow) | Must |
| FR-09 | Pick the active phone when several are connected | Should |
| FR-10 | Copy only screenshots taken after connecting; watch each brand's folders | Must |
| FR-11 | Put the newest screenshot on the clipboard as an image | Must |
| FR-12 | Custom screenshot folders | Should |
| FR-13 | Save a copy locally (folder configurable, can be off) | Should |
| FR-14 | Sound and notification with thumbnail on each copy (each can be off) | Should |
| FR-15 | Last 20 screenshots in the window; click to copy again | Should |
| FR-16 | Pause and resume | Should |
| FR-17 | Optional image shrinking before copying | Could |
| FR-18 | Run in the system tray; optional start with Windows | Must |
| FR-19 | adb bundled; nothing else to install | Must |
| FR-20 | First-run wizard for Samsung and Huawei, ending with a test screenshot | Must |
| FR-21 | Update check via GitHub Releases with an in-app update banner; install after the user agrees | Should |
| FR-22 | Export logs for bug reports | Should |
| FR-23 | Remind to turn off Wireless debugging; end Wi-Fi sessions on exit | Should |
| FR-24 | Receive screenshots from an iPhone via Shortcuts over local Wi-Fi (v1.1) | Should |
| FR-25 | Pair an iPhone by QR code; reset pairing (v1.1) | Should |

## Non-functional requirements

| Area | Target |
| --- | --- |
| Speed | Clipboard ready 2 s (USB) / 3 s (Wi-Fi) after the phone saves the file, median |
| Resources | Idle CPU under 2%, memory under 150 MB |
| Reliability | 0 missed screenshots in a 100-shot session; survives sleep, phone lock, Wi-Fi changes |
| Install | Per-user installer, no admin; portable zip |
| Privacy | Screenshots never leave the laptop; no telemetry |
| Security | Local network only; no secrets in the repo or logs; signed installer when a certificate exists |
| Compatibility | Pasted image works in Excel, Word, Teams, Outlook and browser tools |
| Accessibility | Full keyboard use; readable at 125% and 150% scaling |
