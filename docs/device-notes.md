# Device notes

Findings about adb and phones that shaped the code. Add to this file when a real device shows something new.

## mDNS with the bundled adb on Windows (Phase 4, 2026-12-12)

Checked on the build PC (Windows 11, build 26300) with the bundled adb 1.0.41 (Platform-Tools 37.0.3-16887417). No phone was connected and no phone was advertising Wireless debugging on the network.

| Command | Result |
|---|---|
| `adb mdns check` | Exit 0: `mdns daemon version [adb discovery 0.0.0]`. adb's built-in discovery backend (Openscreen) is running; Bonjour isn't needed. |
| `adb mdns services` | Exit 0: the header `List of discovered mdns services` and no services (nothing to find). |
| `adb pair 127.0.0.1:1 123456` | Exit 1: `error: protocol fault (couldn't read status message): No error`. |
| `adb connect 127.0.0.1:1` | **Exit 0** with `cannot connect to 127.0.0.1:1: No connection could be made because the target machine actively refused it. (10061)`. |
| `adb disconnect 127.0.0.1:1` | Exit 1: `error: no such device '127.0.0.1:1'`. |
| `adb disconnect` | Exit 0: `disconnected everything`. |

What this means for the code:

- mDNS discovery works with the bundled adb, so QR pairing and finding the connection port go through `adb mdns services`. Whether a phone's services actually show up still needs a real phone (see "Needs a human check" in `docs/PROGRESS.md`). Windows Firewall may ask to allow `adb.exe` on private networks the first time mDNS runs. If it's blocked, no services appear.
- Where mDNS finds nothing, the fallbacks are already in place: the pairing-code flow asks for the connection port (`NeedsConnectPort`), saved phones reconnect at their last address, and a typed `ip:port` connects directly.
- `adb connect` exits 0 even when it fails, so ShotHop reads its text (`connected to` / `already connected to` mean success) and never relies on the exit code.
- `adb mdns services` output without its header counts as a failure, never as "no phones".
- Expected service lines (from adb's source and Android Studio's behaviour, not yet seen on this PC): `adb-<serial>-<random>\t_adb-tls-connect._tcp\t<ip>:<port>` and `<qr-name>\t_adb-tls-pairing._tcp\t<ip>:<port>`. The parser also accepts a trailing dot on the service type and any amount of whitespace between fields.
