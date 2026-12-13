# Changelog

Notable changes to ShotHop. Versions follow [semantic versioning](https://semver.org/). The [Releases page](https://github.com/mrakiyaaa/shothop/releases) has the downloads and the full list of commits.

## 1.0.0

First stable release candidate.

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
