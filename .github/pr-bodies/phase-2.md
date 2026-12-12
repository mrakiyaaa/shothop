## Phase 2: Device layer

### What was built

- **`Adb` client** (`app/src-tauri/src/adb/client.rs`): typed commands (`version`, `start_server`, `kill_server`, `devices`, `run`, `run_ok`) with a 15 s default timeout per call. It runs adb through an `AdbRunner`: `SidecarRunner` (the bundled sidecar via `tauri-plugin-shell`, kills adb on timeout) in the app, and `ProcessRunner` (tokio process with `kill_on_drop`, no console window) for device tests and Phase 3's dev CLI.
- **Parser** (`devices.rs`): `adb devices -l` to `Device { serial, state (device | unauthorized | offline), transport (usb | wifi), model, product }`. It skips daemon notices and garbage lines, and fails when the device-list header is missing, so a failed call never looks like "no phones".
- **`DeviceManager`** (`manager.rs`): starts the adb server, polls every 1.5 s, picks the active phone (the user's choice, else the first ready USB phone) and emits `device-status` with the device list, active device, state (`waiting | needs_authorization | connected | error`) and a plain-English message. It emits only when the status changes. `stop()` ends polling before the app stops the adb server on exit, so no adb.exe is left running.
- **Commands** `list_devices`, `select_device(serial)`, `get_status`. Typed wrappers plus `onDeviceStatus` in `app/src/lib/api.ts`.
- **UI**: Tailwind CSS v4 and shadcn/ui set up (deferred from Phase 1). The status card shows the model, a USB or Wi-Fi badge and the message. A "Phone to use" picker appears when more than one phone is connected. Light and dark follow Windows.

### FRs covered

- [x] FR-01 Connect over USB; detect the phone as soon as it's plugged in (1.5 s poll)
- [x] FR-08 Show connection status (phone, USB/Wi-Fi, waiting, needs Allow)
- [x] FR-09 Pick the active phone when several are connected

### Tests added

- Rust (48 total, 38 new): parser samples for Samsung, Huawei, unauthorized, authorizing, offline/recovery/sideload/bootloader, Wi-Fi serials (IPv4, IPv6, mDNS), empty list, two phones, garbage and daemon lines, a missing header, and serialization. `DeviceManager` against a fake `AdbApi`: connect and disconnect, authorize, offline advice, two phones, select and remembered choice, an unknown serial, adb failure and recovery, server-start failure, the poll loop timing, no events when nothing changed, and stop (blocks calls, waits for a poll in progress). `Adb` client: arguments and timeouts, non-zero exit, `ProcessRunner` spawn failure, kill on timeout, and running the fetched adb.
- Device test (ignored without a phone): `cargo test --test device -- --ignored` checks the core reports the real model within 2 s.
- UI (26 total, 20 new): the status card in each state (loading, waiting, offline, needs_authorization, connected USB, connected Wi-Fi, error); the picker (labels, selection, no active phone); App (follows `device-status`, ignores an older `get_status` reply, picker with one or two phones, select errors and clearing them, unlisten on unmount); API wrappers.

### Gate results (local, Windows 11, rustc 1.99.1)

| Gate | Result |
| --- | --- |
| `pnpm install --frozen-lockfile` | pass |
| `pnpm lint` | pass |
| `pnpm test` | pass (26 tests, 5 runs) |
| `cargo fmt --check` | pass |
| `cargo clippy --all-targets -- -D warnings` | pass |
| `cargo test` | pass (48 tests, 5 runs; 1 device test ignored) |
| `pnpm --filter app tauri build --debug --no-bundle` | pass |
| `pnpm --filter site build` | pass |

### End-to-end results

- The debug build opens with "No phone connected" and the bundled adb version. One adb server process runs while the app is open, and none is left after closing the window.
- Device tests: not run, because no phone was connected. They are listed under "Needs a human check" in `docs/PROGRESS.md`.

### Known issues

- The app stops the adb server on exit, which also disconnects other tools sharing it, such as Android Studio (see `docs/DECISIONS.md`).
- The webview CSP is still `null` until Phase 5.

🤖 Generated with [Claude Code](https://claude.com/claude-code)
