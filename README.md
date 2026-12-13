# ShotHop

**Take a screenshot on your phone. Paste it on your PC.**

ShotHop is a small Windows tray app. Connect your Android phone over USB or Wi-Fi, and every new screenshot you take lands on the Windows clipboard within about two seconds, ready for Ctrl+V into Excel, Word, Teams or anything else.

- Windows 10 and 11; Android 8+ over USB, Android 11+ over Wi-Fi pairing
- adb is bundled: no Android tools to install
- No accounts, no cloud, no telemetry: screenshots never leave your PC
- Free and open source (MIT)

> **Status: 1.0.0, first release.** ShotHop has so far been tested with a simulated phone, not yet with real Android hardware. The two-second target is measured in that simulation (median about 1 s). If something doesn't work with your phone, please [open an issue](https://github.com/mrakiyaaa/shothop/issues).

<p>
  <img src="docs/screens/main-connected.png" width="240" alt="Main window: a connected phone and the recent screenshots">
  <img src="docs/screens/wizard-welcome.png" width="240" alt="The first-run setup wizard">
  <img src="docs/screens/settings.png" width="240" alt="The settings screen">
</p>

*Screens are rendered from the app with sample data.*

## Features

- **Copies new screenshots only**, the newest last, so Ctrl+V pastes the one you just took. Screenshots taken while the cable was out or Wi-Fi dropped are copied when the phone comes back (while ShotHop keeps running).
- **USB or Wi-Fi.** Pair by QR code, by 6-digit code, or with the cable once (Android 10 and older). ShotHop remembers the phone and reconnects on its own.
- **Saves a copy** to `Pictures\ShotHop` (choose another folder or turn it off).
- **Last 20 screenshots** in the window: click one to copy it again, right-click to show the file.
- Notification with a preview and a short sound (each can be turned off), pause and resume, optional shrinking to 75% or 50%, extra phone folders, start with Windows.
- **First-run wizard** with steps for Samsung, Huawei and other Android phones, and a troubleshooting panel.
- **Update banner:** ShotHop tells you when a new version is out and installs it only when you say so.

## Install

1. Get the latest version from the [Releases page](https://github.com/mrakiyaaa/shothop/releases):
   - `ShotHop_<version>_x64-setup.exe`: installs for your account only, no administrator rights needed.
   - `ShotHop_<version>_x64-portable.zip`: no installation; unzip and run `ShotHop.exe`. It doesn't update itself.
2. The files aren't code-signed yet, so Windows SmartScreen may warn the first time: choose **More info > Run anyway**.
3. Optional: check the download against `SHA256SUMS.txt` with `Get-FileHash <file>`.

ShotHop needs the WebView2 runtime, which Windows 11 and up-to-date Windows 10 already have. Some phones also need their maker's USB driver on Windows (Samsung: *Samsung USB Driver for Mobile Phones*).

To remove it, use **Settings > Apps** in Windows. Your settings are kept unless you tick **Delete the application data**.

## Set up your phone

The wizard in the app walks you through this.

1. **Turn on Developer options:** in your phone's Settings, find **About phone** and tap **Build number** 7 times (Samsung: **About phone > Software information**).
2. **USB:** in **Developer options**, turn on **USB debugging**. Plug the phone in with a data cable and tap **Allow** on the phone.
3. **Wi-Fi (same network as the PC):** turn on **Wireless debugging** (Android 11+), then in ShotHop choose **Pair over Wi-Fi** and scan the QR code or type the pairing code. On older phones, connect the cable and choose **Use cable once**.
4. **Take a screenshot**, then press Ctrl+V on the PC.

When you're done with Wi-Fi, turn **Wireless debugging** off. A phone set up with **Use cable once** keeps listening for debugging connections until you restart it.

## Privacy

- Screenshots travel from your phone to your PC over your USB cable or your own network. Nothing is uploaded.
- No accounts, no analytics, no crash reports.
- The only internet request is the update check (a small file from GitHub Releases, at start-up and every 6 hours). Turn it off in **Settings > About**.
- Logs stay on your PC and hold no screenshots, user names or file paths. You decide whether to export and share them.

While ShotHop runs it uses its own copy of adb, and it stops the adb server when you quit it, which also disconnects other tools that share that server (for example Android Studio).

## Development setup

You need:

- Windows 10 or 11 with WebView2 (included in Windows 11)
- [Node.js](https://nodejs.org/) 22.12 or newer and [pnpm](https://pnpm.io/) (the version in `package.json` is downloaded automatically)
- [Rust](https://rustup.rs/) stable with the MSVC toolchain, plus the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/)

Then:

```powershell
pnpm install
pnpm fetch-adb      # downloads Android Platform-Tools into app/src-tauri/binaries
pnpm dev            # runs the app with hot reload
```

Other commands: `pnpm dev:web` (landing page), `pnpm lint`, `pnpm test`, `pnpm format`, `pnpm build`, and for the Rust core `cargo fmt`, `cargo clippy` and `cargo test` in `app/src-tauri`. See [CONTRIBUTING.md](CONTRIBUTING.md) and [docs/releasing.md](docs/releasing.md).

## Repository layout

- `app/`: the Tauri 2 desktop app (Rust core in `app/src-tauri`, React UI in `app/src`)
- `web/`: the landing page (Next.js, deployed on Vercel; see [docs/deploying-web.md](docs/deploying-web.md))
- `scripts/`: helper scripts
- `docs/`: requirements and project notes

## License

[MIT](LICENSE) © Akila Lakshitha. ShotHop bundles [Android SDK Platform-Tools](https://developer.android.com/tools/releases/platform-tools) (adb), which is distributed under Google's terms.
