<div align="center">

<img src="app/src-tauri/icons/icon.png" width="96" height="96" alt="ShotHop icon">

# ShotHop

**Take a screenshot on your phone. Paste it on your PC.**

[![Latest release](https://img.shields.io/github/v/release/mrakiyaaa/shothop?label=release)](https://github.com/mrakiyaaa/shothop/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/mrakiyaaa/shothop/total?label=downloads)](https://github.com/mrakiyaaa/shothop/releases)
[![CI](https://img.shields.io/github/actions/workflow/status/mrakiyaaa/shothop/ci.yml?branch=master&label=CI)](https://github.com/mrakiyaaa/shothop/actions/workflows/ci.yml)
[![MIT license](https://img.shields.io/github/license/mrakiyaaa/shothop)](LICENSE)
![Windows 10/11](https://img.shields.io/badge/Windows-10%20%7C%2011-0078D4)

<br>

## [⬇ Download for Windows](https://shothop.lakshitha.me/download)

[Portable zip](https://shothop.lakshitha.me/download/portable) · [All releases](https://github.com/mrakiyaaa/shothop/releases)

<br>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/main-window-dark.png">
  <img src="docs/assets/main-window.png" width="320" alt="ShotHop's main window with a connected phone and recent screenshots">
</picture>

<!-- TODO: add a short demo GIF here (phone screenshot, then Ctrl+V on the PC). -->

</div>

## How it works

1. **Connect your phone** over USB or Wi-Fi.
2. **Take a screenshot.**
3. **Press Ctrl+V** on your PC.

## Features

- Android over USB or Wi-Fi, paired by QR code or code
- iPhone through an Apple Shortcut (Back Tap or the Share sheet)
- Pastes into Excel, Word, Teams and anything else that takes images
- Screenshots missed while disconnected are copied when the phone is back
- Tray app with history of the last 20 shots and notifications
- Update banner that installs only when you say so
- No accounts, no cloud: nothing leaves your PC

## Setup

<details>
<summary><b>Android over USB</b></summary>

1. In **Settings > About phone**, tap **Build number** 7 times.
2. In **Developer options**, turn on **USB debugging**.
3. Plug in the phone and tap **Allow** on it.

</details>

<details>
<summary><b>Android over Wi-Fi</b></summary>

1. Put the phone and PC on the same Wi-Fi.
2. In **Developer options**, turn on **Wireless debugging** (Android 11+).
3. In ShotHop, choose **Pair over Wi-Fi** and scan the QR code.

</details>

<details>
<summary><b>iPhone</b></summary>

1. In ShotHop, turn on **Receive from iPhone** and scan the first QR code to open the step-by-step [iPhone setup guide](https://shothop.lakshitha.me/iphone-setup) on your iPhone, and build the free **Send to ShotHop** shortcut once (the same steps are in [docs/iphone-shortcut.md](docs/iphone-shortcut.md)).
2. Scan the second QR code to pair.
3. In iPhone **Settings > Accessibility > Touch > Back Tap > Double Tap**, pick **Send to ShotHop**.

</details>

## FAQ

<details>
<summary><b>Windows SmartScreen shows a warning</b></summary>

The installer isn't code-signed yet. Choose **More info > Run anyway**.

</details>

<details>
<summary><b>My phone isn't detected</b></summary>

Use a data cable, check that **USB debugging** is on, and tap **Allow** on the phone. ShotHop has a troubleshooting panel with more steps.

</details>

<details>
<summary><b>Office Wi-Fi blocks the connection</b></summary>

Some networks stop devices from talking to each other. Use your phone's hotspot instead.

</details>

<details>
<summary><b>Which phones work?</b></summary>

Android 8+ over USB, Android 11+ for Wi-Fi pairing, and iPhones that have Shortcuts.

</details>

<details>
<summary><b>Is my data safe?</b></summary>

Yes. Screenshots go from your phone to your PC and nowhere else. See [Privacy](#privacy).

</details>

## Privacy

Everything stays on your PC and your local network. There are no accounts, analytics or cloud. The only internet request is the update check, which you can turn off in **Settings > About**.

## Build from source

<details>
<summary><b>Prerequisites and commands</b></summary>

You need Windows 10/11, [Node.js](https://nodejs.org/) 22.12+, [pnpm](https://pnpm.io/) and [Rust](https://rustup.rs/) (MSVC) with the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/).

```powershell
pnpm install
pnpm fetch-adb   # downloads adb into app/src-tauri/binaries
pnpm dev         # runs the app
pnpm lint        # checks the code
pnpm test        # runs the UI tests
```

More in [CONTRIBUTING.md](CONTRIBUTING.md) and [docs/releasing.md](docs/releasing.md). The requirements are in [docs/requirements.md](docs/requirements.md).

</details>

## Links

[MIT license](LICENSE) · Made by [Akila Lakshitha](https://github.com/mrakiyaaa) · [Website](https://shothop.lakshitha.me)
