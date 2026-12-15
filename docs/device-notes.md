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

## iPhone receiver: finding the PC on the network (Phase 11, 2026-12-14)

Checked on the build PC (Windows 11, build 26300). No iPhone was available.

| Check | Result |
|---|---|
| `[System.Net.Dns]::GetHostAddresses("<hostname>.local")` | Resolves to 1 IPv4 and 3 IPv6 addresses. Windows' own mDNS responder (the DNS Client service, `svchost` on UDP 5353) answers `<computer name>.local`; nothing extra runs on the PC. |
| Who holds UDP 5353 | `svchost` (DNS Client) on `0.0.0.0`, and the Copilot app on `::`. A second responder inside ShotHop would share the port with both. |
| This PC's host name | Has an underscore. mDNS (RFC 6762) allows it and Windows answers it, so `host_label` keeps `_` (it was dropped at first, which would have sent only IPs to the very PC the human tests with). |
| Port binding | Windows lets a dual-stack `[::]` socket bind a port another program holds on IPv4 only, and IPv4 traffic then goes to that program. The receiver binds IPv4 and IPv6-only sockets separately and moves to the next port if either is taken (tests `a_busy_ipv4_only_port_also_moves_on`, `a_busy_ipv6_port_also_moves_on`). |
| `scripts/e2e-iphone-sim.ps1` to the PC's Wi-Fi address | 5 of 5 uploads of a 1179x2556 PNG landed on the clipboard; round trip median 575 ms, 373 ms inside ShotHop (debug build). |

Decisions that follow (see `docs/DECISIONS.md`):

- **No `_shothop._tcp` advertisement.** Apple Shortcuts has no action to browse Bonjour services, so the shortcut couldn't use it; it would only add a second responder on 5353 next to Windows' own. The pairing payload carries `<hostname>.local` (answered by Windows) and the current private IPv4 addresses; the shortcut tries the host name first, then each address.
- **Expected on a real iPhone** (not yet seen): iOS resolves `.local` names through mDNS and may connect over IPv6 link-local first; both are allowed by the receiver's address filter. The first request from Shortcuts triggers iOS's **Local Network** prompt for Shortcuts; until it's allowed, requests fail with a network error. Windows Firewall asks once about `shothop.exe` the first time the receiver listens; it must be allowed on **private** networks (a company laptop may need an admin). These are in "Needs a human check".
