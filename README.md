# ShotHop

**Take a screenshot on your phone. Paste it on your PC.**

ShotHop is a small Windows tray app. Connect your Android phone over USB or Wi-Fi, and every new screenshot you take lands on the Windows clipboard within about two seconds, ready for Ctrl+V into Excel, Word, Teams or anything else.

- Windows 10 and 11; Android 8+ over USB, Android 11+ over Wi-Fi pairing
- adb is bundled: nothing else to install
- No accounts, no cloud, no telemetry: screenshots never leave your PC
- Free and open source (MIT)

> **Status: pre-alpha.** ShotHop is under active development and not ready for everyday use yet.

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

Other commands: `pnpm dev:web` (landing page), `pnpm lint`, `pnpm test`, `pnpm format`, `pnpm build`, and for the Rust core `cargo fmt`, `cargo clippy` and `cargo test` in `app/src-tauri`. See [CONTRIBUTING.md](CONTRIBUTING.md).

## Repository layout

- `app/`: the Tauri 2 desktop app (Rust core in `app/src-tauri`, React UI in `app/src`)
- `web/`: the landing page (Next.js, deployed on Vercel; see [docs/deploying-web.md](docs/deploying-web.md))
- `scripts/`: helper scripts
- `docs/`: requirements and project notes

## License

[MIT](LICENSE) © Akila Lakshitha. ShotHop bundles [Android SDK Platform-Tools](https://developer.android.com/tools/releases/platform-tools) (adb), which is distributed under Google's terms.
