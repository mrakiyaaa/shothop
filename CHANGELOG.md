# Changelog

Notable changes to ShotHop. Versions follow [semantic versioning](https://semver.org/). The [Releases page](https://github.com/mrakiyaaa/shothop/releases) has the downloads and the full list of commits.

## Unreleased

### Changed
- The iPhone panel treats building the shortcut from the setup guide as the normal way: step 1 is "Build the shortcut" with a QR code of the guide, and the website's Setup guide says the same. There is no "Shortcut link not set yet" message any more.

### Internal
- A release tag that isn't annotated now fails the release workflow (and `package-release.ps1`) at once with "Use an annotated tag: git tag -a vX.Y.Z -m '...'".

## 1.1.1

### New

- Interactive iPhone setup guide at [shothop.lakshitha.me/iphone-setup](https://shothop.lakshitha.me/iphone-setup): seven steps, each with a picture of the iPhone screen. The app's iPhone panel opens it and shows a QR code to open it on the phone.

### Fixed

- An iPhone could miss ShotHop's answer (for example "pair again") when ShotHop refused an upload before the image had fully arrived.

## 1.1.0

### New

- Receive screenshots from an iPhone: an Apple Shortcut sends each screenshot to ShotHop over the local Wi-Fi, by double-tapping the back of the phone (Back Tap) or from the Share sheet. They go to the clipboard, history and saved copies just like Android screenshots, and Android and iPhone work at the same time.
- iPhone setup in the app and the first-run wizard: scan one QR code to get the shortcut and another to pair. **Reset iPhone pairing** in Settings disconnects all paired iPhones.
- Setup steps for building the shortcut: [docs/iphone-shortcut.md](docs/iphone-shortcut.md).

### Changed

- The website's Download button now downloads the installer directly, and a portable zip link sits underneath it.

### Known limits

- iPhone and laptop must be on the same Wi-Fi. Office networks that block device-to-device traffic need the phone's hotspot instead.
- Windows Firewall asks once to allow ShotHop on private networks; on company laptops this may need admin rights.
- iPhone sending is off by default. Turn it on in Settings > Receive from iPhone.

## 1.0.0

First stable release.

### Features

- Copies every new Android screenshot to the Windows clipboard over USB or Wi-Fi, and keeps a copy in `Pictures\ShotHop` (optional).
- Wi-Fi pairing by QR code or 6-digit code, or with the cable once; saved phones reconnect on their own.
- Screenshots taken while the phone was disconnected are copied when it comes back, while ShotHop keeps running.
- Tray app with status icons, pause and resume, start with Windows, last 20 screenshots, notification with preview and sound, image shrinking, extra phone folders.
- First-run wizard for Samsung, Huawei and other phones, troubleshooting panel, log export, reminder to turn off Wireless debugging.
- Per-user installer and portable zip with adb bundled; in-app update banner with signed updates.

### Changed since 0.1.0-beta.1

- Updates: the banner downloads only on **Update now** and installs only on **Restart now**, checks every 6 hours, and offers **What's new**, **Later** and **Skip this version**.
- Closing the window frees its memory: idle in the tray ShotHop uses about 34 MB (measured with a simulated phone).
- The Wireless debugging reminder also tells cable-once users to restart the phone.

### Fixed since 0.1.0-beta.1

- A busy clipboard could leave an older screenshot on the clipboard.
- A change that only mentioned `[critical]` in the release notes could mark an update as one that can't be put off.
- The list of already-seen screenshots grew for as long as ShotHop ran.
- Clearer messages for a full or read-only save folder, a busy clipboard, and a missing or crashed adb.

### Known limits

- Not yet tested with real Android hardware.
- The installer isn't code-signed, so SmartScreen warns on first run.
- The open window uses more memory than the tray (WebView2, about 110 MB private).
