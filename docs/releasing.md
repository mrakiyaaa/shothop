# Releasing ShotHop

A release is a version tag on `master`. `.github/workflows/release.yml` builds it on Windows and leaves a **draft** GitHub Release. Nothing is public until a person presses **Publish**.

## What a release contains

| File | What it is |
| --- | --- |
| `ShotHop_<version>_x64-setup.exe` | NSIS installer, per user (no admin), Start menu shortcut. Keeps settings on uninstall unless the user ticks "Delete the application data" |
| `ShotHop_<version>_x64-setup.exe.sig` | Updater signature of the installer (minisign, from the updater key) |
| `ShotHop_<version>_x64-portable.zip` | `ShotHop.exe`, `adb.exe`, `AdbWinApi.dll`, `AdbWinUsbApi.dll`, `LICENSE.txt`, `README.txt`. Doesn't update itself |
| `latest.json` | What the built-in updater reads: version, installer URL and signature |
| `SHA256SUMS.txt` | SHA-256 of every file above |

The notes list the commits since the previous `v*` tag and repeat the checksums. `scripts/package-release.ps1` makes all of this from a finished `tauri build`, so you can run it locally too.

## How updates reach users

- The app reads `https://github.com/mrakiyaaa/shothop/releases/latest/download/latest.json` about 10 s after it starts and then once a day (Settings > Updates can turn this off). It shows a banner. Nothing is installed until the user chooses **Install and restart**.
- GitHub's `releases/latest` skips drafts and pre-releases. A release reaches users only once it's **published and not marked as a pre-release**. Tags with a `-` (for example `v0.1.0-beta.1`) are created as pre-releases, so beta testers update by downloading a new installer by hand.
- The installer's signature must match the public key in `app/src-tauri/tauri.conf.json` (`plugins.updater.pubkey`), and it must carry the same version as `latest.json` (`requireSignedVersion`). A release built with any other key can't update existing installs.
- Before the installer runs, ShotHop stops its adb server, because a running `adb.exe` would block the installer from replacing it. The installer then runs in passive mode (a progress bar, no questions) and opens ShotHop again.

## Secrets

| Secret | Used for | Required |
| --- | --- | --- |
| `TAURI_SIGNING_PRIVATE_KEY` | Signs the installer for the updater (the content of the private key file) | Yes |
| `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | Password of that key | Yes |
| `WINDOWS_CERTIFICATE` | Code-signing certificate, a `.pfx` file as base64 | No: without it the build is unsigned |
| `WINDOWS_CERTIFICATE_PASSWORD` | Password of the `.pfx` | No |

The updater key pair is kept outside the repo, in `%USERPROFILE%\.shothop-keys\` on the maintainer's PC (`shothop-updater.key`, `.key.pub`, `.password`). Back it up somewhere safe. **If it's lost, existing installs can never update again.** Never commit it or paste it anywhere.

To add code signing later: `[Convert]::ToBase64String([IO.File]::ReadAllBytes("cert.pfx")) | gh secret set WINDOWS_CERTIFICATE`, then `gh secret set WINDOWS_CERTIFICATE_PASSWORD` (it reads the value from the prompt or stdin). The workflow imports the certificate and signs `ShotHop.exe` and the installer. It skips this step when either secret is missing.

## Checklist

1. **Pick the version** (semantic versioning: `1.2.3`, or `1.2.3-beta.1` for a pre-release).
2. On `develop`: `pnpm version:set 1.2.3`. This writes the version to `tauri.conf.json` (the one source) and copies it to `Cargo.toml`, `Cargo.lock` and both `package.json` files. Run `pnpm version:check`.
3. Update `CHANGELOG.md` if there is one, then commit: `chore: release 1.2.3`.
4. Run every quality gate (runbook B5). Optionally build locally with the updater key to check the bundle:
   ```powershell
   $env:TAURI_SIGNING_PRIVATE_KEY = Get-Content "$HOME\.shothop-keys\shothop-updater.key" -Raw
   $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = Get-Content "$HOME\.shothop-keys\shothop-updater.password" -Raw
   pnpm --filter app tauri build
   powershell -NoProfile -ExecutionPolicy Bypass -File scripts/package-release.ps1
   ```
5. Open the PR from `develop` into `master`, wait for CI to pass, and merge.
6. Tag the merge commit and push the tag:
   ```bash
   git switch master && git pull --ff-only
   git tag -a v1.2.3 -m "ShotHop 1.2.3"
   git push origin v1.2.3
   ```
   The workflow fails at once if the tag doesn't match the app version.
7. Watch it: `gh run watch` (pick the Release run). It takes about 10-20 minutes.
8. Check the draft: `gh release view v1.2.3`. All five files must be there (installer, `.sig`, portable zip, `latest.json`, `SHA256SUMS.txt`), plus the notes. Download the installer and check its hash against `SHA256SUMS.txt`.
9. **Install test** on a Windows PC:
   - `ShotHop_1.2.3_x64-setup.exe /S` installs silently to `%LOCALAPPDATA%\ShotHop`, with a Start menu shortcut.
   - Start ShotHop. `%LOCALAPPDATA%\com.lakshitha.shothop\logs\shothop.log` shows `ShotHop 1.2.3 started` and `bundled adb ... works`.
   - Connect a phone and take a screenshot. Check the notification says "ShotHop".
   - Quit from the tray (or stop it, then run `"%LOCALAPPDATA%\ShotHop\adb.exe" kill-server`), then run `"%LOCALAPPDATA%\ShotHop\uninstall.exe" /S`.
10. **Update test** (optional, recommended for big changes): install the previous release, publish the new one, start the old app and check the banner offers the new version; **Install and restart** should reopen the new version with settings kept. To test without publishing, see "Testing the updater locally" below.
11. Edit the draft notes if needed, then **Publish**. Leave "Set as a pre-release" ticked only for betas. Never publish from the workflow.
12. After publishing: check `https://github.com/mrakiyaaa/shothop/releases/latest/download/latest.json` serves the new version (non-pre-releases only), and that the landing page shows it after its next build.

## If the release workflow fails

Fix the workflow on `develop` through a normal PR. Then delete the draft and the tag, and tag the new `master` commit again:

```bash
gh release delete v1.2.3 --yes        # only if a draft was created
git push origin :refs/tags/v1.2.3 && git tag -d v1.2.3
```

Only do this for a draft that was never published.

## Testing the updater locally

1. Build a release bundle with the updater key (step 4), then run `scripts/package-release.ps1`.
2. Serve a folder with that installer and a `latest.json` whose `url` points at it, on `http://127.0.0.1:<port>/`.
3. Build a debug app that pretends to be older and reads that server:
   ```json
   { "version": "0.0.1",
     "plugins": { "updater": { "endpoints": ["http://127.0.0.1:<port>/latest.json"],
                               "dangerousInsecureTransportProtocol": true } } }
   ```
   `pnpm --filter app tauri build --debug --no-bundle --config override.json`
4. Run `app/src-tauri/target/debug/shothop.exe` (finish or skip the setup wizard first). About 10 s later the log shows `ShotHop <version> is available` and the window shows the banner. **Install and restart** downloads it, checks the signature, stops adb, runs the installer and opens the installed app.

Never ship a build with `dangerousInsecureTransportProtocol`. The override exists only for this test.
