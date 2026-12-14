# Phase 11: Receive from iPhone

FR-24 (receive screenshots from an iPhone via Shortcuts over local Wi-Fi) and FR-25 (pair by QR, reset pairing), both Should, for v1.1. No version bump and no tag: 1.1.0 is released after testing on a real iPhone.

## What was built

**Rust receiver (`app/src-tauri/src/iphone/`)**
- `IphoneSource` implements `ScreenshotSource` as a push inbox. Uploads go through the new `Pipeline::deliver`, which uses the same copy, history, save and notification path as Android and is serialised with the Android tick. Android and iPhone work at the same time.
- HTTP server on hyper 1, **off by default** (Settings > Receive from iPhone). Port 47800 by default and configurable. If the port is busy, the next free one is used and shown.
  - IPv4 and IPv6-only sockets are separate: a dual-stack socket could bind a port already held on IPv4.
- `GET /v1/ping` returns app, version and PC name.
- `POST /v1/screenshots` takes a raw PNG or JPEG, or multipart with one image. The file type is decided by the bytes.
  - HEIC is refused with "convert to PNG".
  - Other types get `unsupported_type`, `not_an_image`, `too_large` (25 MB), `too_many_images` (2 per second), etc.
  - Responses are always JSON with `{ok, ms}` or `{error, message}`, `Cache-Control: no-store` and no CORS headers.
- Auth: `Authorization: Bearer <token>`. The token is 32 random bytes (base64url), compared in constant time and kept in `iphone.json` (tauri-plugin-store). A wrong or old token gets **401 `{"error":"pair_again"}`**. Reset iPhone pairing makes a new token and takes effect at once.
- Only private, link-local and loopback peers are accepted (10/8, 172.16/12, 192.168/16, 169.254/16, ::1, fc00::/7, fe80::/10, also as IPv4-mapped addresses). Other connections are closed before anything is read.
  - At most 4 connections, a 10 s header timeout and a 120 s connection timeout.
- The token and image data are never logged.
- Pairing data (QR 2): `{"v":1,"name","h":"<hostname>.local","ip":[...],"p","t"}`, with private IPv4 addresses ranked 192.168 first.
- Turning the toggle off closes the sockets and aborts open connections.

**UI (`app/src`)**
- iPhone panel, reachable from the status card ("iPhone: ..." line), Settings and the wizard (third choice after USB and Wi-Fi).
  - QR 1 is `iphoneShortcutUrl` (`app/src/config/iphone.ts`). It is empty for now, so the panel shows "Shortcut link not set yet" with a link to the recipe.
  - QR 2 is the pairing data. It hides after the first contact and has a "Show the pairing code again" button.
  - The panel includes the Back Tap steps and the off, waiting and "last received <time> from <phone>" states.
- Settings: a "Receive from iPhone" toggle, a port field, "Set up iPhone..." and "Reset iPhone pairing...". The new troubleshooting topic covers: same Wi-Fi, office networks (use a hotspot), the Windows Firewall prompt and the iPhone Local Network permission.

**Recipe:** `docs/iphone-shortcut.md` gives the exact Shortcuts actions, explains how to share the iCloud link and paste it into `iphoneShortcutUrl`, and lists known issues.

**Website:** an iPhone section in the Setup guide (plus nav link and troubleshooting), a "New in 1.1" feature card, and updates to the FAQ and the privacy page.

**Dev:** `shothop-dev iphone --token T` and `scripts/e2e-iphone-sim.ps1`, which is now a gate in runbook B5 and a step in the Windows CI job.

## Decisions worth a look (all in `docs/DECISIONS.md`)
- **Shortcut address choice:** the spec said to try `h`, then each `ip`. Shortcuts can't catch a failed connection, so the shortcut can't fall back after a failure. Instead it uses the saved IP on the iPhone's own /24 network, and if there is none, `<h>.local`.
- **No `_shothop._tcp` mDNS advertisement.** Windows already answers `<hostname>.local`, and UDP 5353 is shared with svchost and other apps, so a second responder would be unreliable. Findings are in `docs/device-notes.md`.
- **Loopback is accepted** (the e2e script and dev CLI use it). It still needs the token.

## Tests
- Rust unit tests for the token (format, constant-time compare, bearer parsing), the address filter, sniffing, multipart, size limit, rate limit, device names, the busy-port fallback (IPv4-only, dual-stack, IPv6), the pairing payload, the status never carrying the token, `Debug` hiding the token, and pipeline delivery (copied, paused, stopped).
- `tests/iphone.rs` has 14 integration tests over real HTTP:
  - ping auth
  - a real PNG reaching the clipboard, history and save folder
  - multipart and JPEG
  - JSON errors (HEIC, text, garbage, empty, multipart)
  - more than 25 MB (chunked) gives 413
  - rate limit
  - a bad token gives 401 `pair_again`
  - paused gives 409
  - a corrupt image gives 500
  - reset pairing
  - the token surviving off and on
  - off closes the port
  - unknown paths and methods, and no CORS
  - Android and iPhone at once
- UI tests:
  - the panel with and without the URL
  - the QR payload
  - QR hidden after contact and shown again after a reset
  - every status state
  - reset confirmation
  - the Settings section and port validation
  - the wizard iPhone path
  - the App status line
- Web: a Playwright check that the iPhone section, its nav link and the "New in 1.1" card render.
  - Also fixed: the internal link check followed `/download` redirects into multi-MB GitHub downloads and hit the 60 s timeout on a slow line. It now stops at the redirect; the targets keep their own HEAD tests.

## Gate results (local, Windows 11)
All pass:
- `pnpm install --frozen-lockfile`, `pnpm lint`, `pnpm version:check` (1.0.0, unchanged)
- `pnpm test`: app 216, web 55
- `cargo fmt --check` and `cargo clippy --all-targets -D warnings`, with and without `--features dev-cli`
- `cargo test`: 321 unit tests, plus integration tests including 14 iPhone tests and the 10,000-shot soak. Dev CLI tests also pass.
- `tauri build --debug --no-bundle`
- `pnpm --filter web lint`, `build` and `e2e` (32 smoke tests)
- `e2e-iphone-sim.ps1`: 3 of 3 uploads of a 1179 x 2556 PNG reached the real clipboard. Median round trip 559 ms (370 ms inside ShotHop), debug build, sent to this PC's own LAN address.
- `e2e-device.ps1`: skipped (no Android phone connected)

## Review (B7, security focus)
- **Reachable only from the LAN:** every accepted connection's source address is checked before any byte is read. Public IPv4 addresses, CGNAT 100.64/10 and global IPv6 are closed. With no CORS headers and the Bearer header required, a browser page can't use the receiver (the preflight gets 405).
- **Token:** it is never logged, never in `IphoneStatus` or events, and never in `Debug`. **Fixed in this PR:** a derived `Debug` on `IphonePairing` could have printed the token (`1ae856a`, with a regression test). In the UI the token exists only inside QR 2, which hides after the first contact. No text shows the token.
- **Off means off:** the receiver doesn't bind until it is switched on. Off drops both sockets and aborts open connections (`turning_it_off_closes_the_port`). Quitting shuts it down before adb.
- **Logs:** they hold only error kinds, codes, ports, sizes and timings, never phone names, addresses, tokens or image data.
- **Accepted risk:** a device on the same LAN can hold the 4 connection slots for up to 120 s (local denial of service only). It can't read or send anything without the token.

## Needs a human check (in `docs/PROGRESS.md`)
Build the shortcut on the iPhone 14 Pro and share its iCloud link into `iphoneShortcutUrl`. Then check:
- Back Tap
- whether the Shortcuts "running" banner appears in the screenshot (if it does, add Wait 1 s)
- the Local Network permission
- the Windows Firewall prompt
- a real paste into Excel
- the phone name, the `.local` fallback, `pair_again` after a reset
- hotspot advice on isolated Wi-Fi

## Known issues
- The shortcut link is empty until the human builds and shares the shortcut.
- iOS 16+ may report the device name as just "iPhone".
- The shortcut's IP choice assumes a /24 network. On other networks it uses `<hostname>.local`.
- Commit `e89f1e9`, the merge commit that finished the earlier unfinished merge, has the editor's comment lines in its subject. Fixing that would need a force-push, so it was left as is.

🤖 Generated with [Claude Code](https://claude.com/claude-code)
