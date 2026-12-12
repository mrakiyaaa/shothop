## Phase 4: Wi-Fi

### What was built

- **QR pairing** (Android 11+, `wifi/flows.rs`, `wifi/qr.rs`): works the way Android Studio does it. ShotHop makes a random service name (`shothop-` + 10 characters) and a 12-character password from the OS random source, and shows the QR code `WIFI:T:ADB;S:<name>;P:<password>;;` (an SVG drawn in Rust). It then watches `adb mdns services` for the matching `_adb-tls-pairing._tcp` service and runs `adb pair`. Next it either finds the phone that adb already connected by itself, or finds the phone's `_adb-tls-connect._tcp` service (matched by the pairing `guid`, else by IP) and runs `adb connect`. After 2 minutes it stops with a clear message. It can be cancelled, and a new code replaces the old one.
- **Pairing-code fallback**: the user types the `ip:port` and the 6-digit code. ShotHop pairs, then finds the connection port by mDNS. If it can't find one within 15 s, the dialog asks for the port.
- **Cable once** (Android 10 and older): the phone's Wi-Fi IP comes from `ip -f inet addr show wlan0`, falling back to `ip route` (`wlan*` first; mobile data is skipped). Then `adb tcpip 5555` runs, followed by `adb connect <ip>:5555` with retries.
- **Saved phones** in `tauri-plugin-store` (`wifi.json`): `{ mode, phones: [{ id, model, lastAddress, method }] }`, newest first. On launch in Wi-Fi mode, ShotHop reconnects to the last phone, by mDNS first and then at the last address.
- **Auto-reconnect**: when the Wi-Fi phone drops, ShotHop tries at once and then every 4 s. After 2 minutes it slows to every 15 s. Each try runs `adb disconnect` on the stale serial, looks the phone up by mDNS (its port may have changed) and then tries the last address. The status card shows "Reconnecting to <phone> over Wi-Fi...". A phone that comes back by itself (adb auto-connect, or the same IP on a new port) counts as reconnected.
- **Baseline fix (Phase 3 code)**: the screenshot baseline is now keyed by the phone's hardware serial (`ro.serialno`, read in the same listing call), not the adb serial. Before this fix, a Wi-Fi reconnect on a new port, or a switch between USB and Wi-Fi, started a fresh baseline and lost the screenshots taken during the gap. Regression tests are included.
- **Mode switch** (`set_connection_mode`, `usb | wifi`):
  - **USB** disconnects the Wi-Fi phones, stops reconnecting and returns phones that the cable-once setup switched this session to USB mode.
  - **Wi-Fi** uses the phone on the cable (reconnecting it if it's saved, otherwise running the cable-once setup), else the last saved phone.
  - When the app quits, Wi-Fi sessions end (`adb disconnect`) before the adb server stops.
- **mDNS check**: `adb mdns check` and `adb mdns services` work with the bundled adb on Windows (built-in discovery backend; Bonjour isn't needed). Details and the `adb connect` exit-code finding are in `docs/device-notes.md`. Manual `ip:port` is the fallback.
- **Commands**: `get_wifi_status`, `start_qr_pairing`, `cancel_pairing`, `pair_with_code`, `connect_wifi`, `setup_wifi_with_cable`, `connect_saved_phone`, `forget_phone`, `set_connection_mode`, plus the `wifi-status` event. Each has a typed wrapper in `api.ts`.
- **UI**:
  - A "Pair over Wi-Fi" dialog with three tabs: QR code, Pairing code and Use cable once.
  - A list of saved phones, with Connect and Forget buttons.
  - A USB / Wi-Fi switch.
  - A reconnecting state on the status card.
- **Device-test tooling**:
  - `shothop-dev wifi cable` and `shothop-dev wifi drop-test --address IP:PORT [--timeout 10]` drive the app's own `WifiManager`.
  - `scripts/e2e-wifi.ps1` runs the cable-once setup, runs `e2e-device.ps1 -Serial <wifi>`, runs the drop test (10 s limit) and always restores USB mode.

### FRs covered

- [x] FR-02 Pair over Wi-Fi by QR code (simulated; real phone needs a human)
- [x] FR-03 Pair over Wi-Fi with the 6-digit code (simulated; real phone needs a human)
- [x] FR-04 Set up Wi-Fi with the cable once (simulated; device test written, not run)
- [x] FR-05 Remember paired phones; reconnect automatically on start
- [x] FR-06 Reconnect after a drop; copy screenshots taken while disconnected (also across a Wi-Fi port change)
- [x] FR-07 Switch between USB and Wi-Fi (command and UI switch; the tray menu comes in Phase 5)
- [x] FR-23 (part) End Wi-Fi sessions on exit and when switching to USB (the reminder comes in Phase 6)

### Tests added

- Rust: 176 lib tests (up from 111), plus 6 dev CLI tests.
  - Parsers: `adb mdns services` (adb 37 format, a trailing dot, garbage, a missing header), `host:port` validation, typed address and code checks, `adb pair` (success with and without a guid, wrong password, protocol fault), `adb connect` (the exit-0 failures), `ip addr`, `ip route`.
  - QR: payload format; credentials are random and use letters and digits only; the SVG renders.
  - Pairing flows against a fake phone network (`wifi/fake.rs`):
    - QR happy path, other pairing services ignored, 2-minute timeout, mDNS errors survived, cancel, wrong password.
    - Code pairing with mDNS, wrong code, no mDNS (asks for the port), already auto-connected, device list failing.
    - Cable once, and a phone not on Wi-Fi.
    - Reconnect by mDNS address and by last address; a cancelled reconnect runs no `adb connect`.
    - Phone identity, and matching a known phone.
  - `WifiManager`:
    - Saving phones on pairing; pairing errors shown in the status; typed values checked before adb runs.
    - QR pairing in the background, timeout, cancel, and a new code replacing the old one.
    - A drop, then a reconnect on a new port with the saved address updated; reconnect within 10 s of the phone returning (simulated clock); adb's own auto-reconnect noticed without a try.
    - Launch reconnect (mDNS first, then the last address); USB mode leaves Wi-Fi alone.
    - Cable once, then back to USB (`adb disconnect` and `adb usb`), skipping a phone that was unplugged.
    - The mode switch with a cable phone, a saved phone or no phone; forget; a failing store; shutdown; the status JSON shape.
    - The reconnect backoff.
  - `DeviceManager`: the reconnecting state, the preferred transport, and an adb error kept until the next poll.
  - Pipeline: baseline across a Wi-Fi port change and across USB/Wi-Fi switches; baseline keys.
- UI: 67 tests (up from 54).
  - `PairDialog`: the QR code and progress, timeout then "Make a new code", a start error, closing cancels, closing before the code arrives cancels, the code flow to connected, the code flow asking for the port, wrong code, the cable tab with and without a USB phone, a cable failure.
  - `WifiPanel`: the mode switch, saved phones (Connect, Forget, connected badge, busy state).
  - `StatusCard`: reconnecting and Wi-Fi states.
  - `App`: `wifi-status` events, mode switch errors and results, connecting and forgetting saved phones, opening the dialog.
  - `api.ts`: every Wi-Fi wrapper.
- Flakiness check: Rust lib tests ran 5 times and UI tests 3 times, with identical results.

### Gate results (local, Windows 11, rustc 1.99.1)

- `pnpm install --frozen-lockfile`, `pnpm lint`, `pnpm test`: pass (67 UI tests).
- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` (with and without `dev-cli`), `cargo test`, `cargo test --features dev-cli --bin shothop-dev`: pass.
- `pnpm --filter app tauri build --debug --no-bundle`, `pnpm --filter site build`: pass. The debug app starts and runs with the store plugin.

### End-to-end results

- No phone was connected, so no device tests ran. `scripts/e2e-wifi.ps1` and `scripts/e2e-device.ps1` both detect that no phone is connected and exit 0 without testing.
- mDNS on this PC: `adb mdns check` reports `mdns daemon version [adb discovery 0.0.0]`, and `adb mdns services` lists no services, because no phone was advertising.

### Known issues and human checks

- Unverified on real hardware: QR pairing on a real phone, the pairing-code flow on a real phone, the cable-once flow, Wi-Fi e2e (median ≤ 3 s), and drop then reconnect within 10 s. All are added to "Needs a human check" in `docs/PROGRESS.md`.
- Windows Firewall may ask to allow `adb.exe` the first time mDNS runs; if it's blocked, QR pairing can't find the phone (the pairing-code flow and typed port still work).
- The Wireless debugging reminder (FR-23) and the tray's "Switch to USB / Wi-Fi" come in Phases 5 and 6.

🤖 Generated with [Claude Code](https://claude.com/claude-code)
