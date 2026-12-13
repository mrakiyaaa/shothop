# Releasing ShotHop

A release is a version tag on `master`. `.github/workflows/release.yml` builds it on Windows and leaves a **draft** GitHub Release. Nothing is public until a person presses **Publish**.

## What a release contains

| File | What it is |
| --- | --- |
| `ShotHop_<version>_x64-setup.exe` | NSIS installer, per user (no admin), Start menu shortcut. Keeps settings on uninstall unless the user ticks "Delete the application data" |
| `ShotHop_<version>_x64-setup.exe.sig` | Updater signature of the installer (minisign, from the updater key) |
| `ShotHop_<version>_x64-portable.zip` | `ShotHop.exe`, `adb.exe`, `AdbWinApi.dll`, `AdbWinUsbApi.dll`, `LICENSE.txt`, `README.txt`. Doesn't update itself |
| `ShotHop_x64-setup.exe` | Copy of the versioned installer, served as the stable landing-page download |
| `ShotHop_x64-portable.zip` | Copy of the versioned portable zip, served as the stable portable download |
| `latest.json` | What the built-in updater reads: version, installer URL and signature |
| `SHA256SUMS.txt` | SHA-256 of every file above, including the stable-name copies |

The notes list the commits since the previous `v*` tag and repeat the checksums. `scripts/package-release.ps1` makes all of this from a finished `tauri build`, so you can run it locally too.

## Ship an update in 4 steps

1. **Bump the version** on `develop`: `pnpm version:set 1.2.3`, commit (`chore: release 1.2.3`), open the PR into `master`, wait for CI and merge.
2. **Tag `vX.Y.Z` on `master`** and push the tag:
   ```bash
   git switch master && git pull --ff-only
   git tag -a v1.2.3 -m "ShotHop 1.2.3"
   git push origin v1.2.3
   ```
3. **Wait for the draft release.** The Release workflow builds it in about 10-20 minutes (`gh run watch`).
4. **Review the notes and click Publish** on the draft (leave "Set as a pre-release" unticked).

That's all. Every running copy of ShotHop sees the update banner **within 6 hours, or at its next start**. It shows "ShotHop 1.2.3 is available" with **Update now**, **What's new** and **Later**, the tray menu says "Update available (1.2.3)", and Windows shows one notification per new version. Nothing is downloaded until the user clicks **Update now**, and nothing is installed until they click **Restart now**.

Good to know:

- **The repo must be public.** The app downloads `latest.json` and the installer from `https://github.com/mrakiyaaa/shothop/releases/latest/download/...` without signing in. Release files of a private repo need sign-in, so updates would silently find nothing.
- **Only real releases count.** Drafts and pre-releases never show the banner (GitHub's `releases/latest` skips them, and the app also ignores any version with a `-`, such as `1.2.3-beta.1`). So a draft can be reviewed safely.
- **What's new** shows the notes inside `latest.json`: the tag message (if it says more than "ShotHop 1.2.3") and the list of changes. Editing the release text on GitHub doesn't change them (see below).
- **Mark an update critical** when users must not put it off: start a line of the tag message with `[critical]` and a one-line reason, for example `git tag -a v1.2.3 -m "[critical] Fixes screenshots not being copied after sleep"`. The banner then has no **Later** (and What's new no **Skip this version**) and shows the reason. The marker counts only at the start of a line, and commit subjects that mention it lose their brackets, so only the tag message (or your edit) can mark a release. To mark a draft critical after it was built, download its `latest.json`, add a line `[critical] <reason>` to the start of `notes`, and upload it again before publishing: `gh release upload v1.2.3 latest.json --clobber`. Changing the notes doesn't affect the signature, which covers only the installer.
- **Later** hides the banner for 24 hours (a newer version shows at once); **Skip this version** hides it until the next version. Both are kept in `updates.json` in ShotHop's settings folder.

## How updates reach users

- The app reads `https://github.com/mrakiyaaa/shothop/releases/latest/download/latest.json` about 10 s after it starts, then every 6 hours, and when the user chooses **Check for updates** (Settings > About, or the tray menu). Settings > About can turn the automatic checks off. Offline or failed automatic checks are silent (logged only); a check the user asked for shows "You're up to date" or the error.
- GitHub's `releases/latest` skips drafts and pre-releases. A release reaches users only once it's **published and not marked as a pre-release**. Tags with a `-` (for example `v0.1.0-beta.1`) are created as pre-releases, so beta testers update by downloading a new installer by hand.
- **Update now** downloads the installer and checks its signature: it must match the public key in `app/src-tauri/tauri.conf.json` (`plugins.updater.pubkey`) and carry the same version as `latest.json` (`requireSignedVersion`). A release built with any other key can't update existing installs; the banner says the signature didn't match and offers **Try again** and the release page.
- **Restart now** stops ShotHop's adb server (a running `adb.exe` would block the installer from replacing it), then runs the installer in passive mode (a progress bar, no questions), which opens ShotHop again.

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
8. Check the draft: `gh release view v1.2.3`. The versioned installer and `.sig`, portable zip, both stable-name copies, `latest.json`, and `SHA256SUMS.txt` must be there, plus the notes. Download the installer and check its hash against `SHA256SUMS.txt`.
9. **Install test** on a Windows PC:
   - `ShotHop_1.2.3_x64-setup.exe /S` installs silently to `%LOCALAPPDATA%\ShotHop`, with a Start menu shortcut.
   - Start ShotHop. `%LOCALAPPDATA%\com.lakshitha.shothop\logs\shothop.log` shows `ShotHop 1.2.3 started` and `bundled adb ... works`.
   - Connect a phone and take a screenshot. Check the notification says "ShotHop".
   - Quit from the tray (or stop it, then run `"%LOCALAPPDATA%\ShotHop\adb.exe" kill-server`), then run `"%LOCALAPPDATA%\ShotHop\uninstall.exe" /S`.
10. **Update test** (optional, recommended for big changes): install the previous release, publish the new one, start the old app and check the banner offers the new version; **Update now** then **Restart now** should reopen the new version with settings kept. To test without publishing, see "Testing the updater locally" below.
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

`scripts/e2e-updater.ps1` does this automatically: it makes a throwaway key pair, signs a test bundle (version 9.9.0), serves it with a `latest.json` from `http://127.0.0.1:18765`, builds a debug app that pretends to be 0.0.1 and trusts the throwaway key, clicks **Update now** through UI Automation, and checks that a good signature reaches **Restart now** while a bundle signed by another key, or changed after signing, is refused with **Try again**. It never installs anything and puts ShotHop's settings files back afterwards. Quit ShotHop before running it, and rebuild the normal debug app afterwards (`pnpm build:debug`).

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/e2e-updater.ps1
```

To test a real install by hand:

1. Build a release bundle with the updater key (checklist step 4), then run `scripts/package-release.ps1`.
2. Serve a folder with that installer and a `latest.json` whose `url` points at it, on `http://127.0.0.1:<port>/`.
3. Build a debug app that pretends to be older and reads that server:
   ```json
   { "version": "0.0.1",
     "plugins": { "updater": { "endpoints": ["http://127.0.0.1:<port>/latest.json"],
                               "dangerousInsecureTransportProtocol": true } } }
   ```
   `pnpm --filter app tauri build --debug --no-bundle --config override.json`
4. Run `app/src-tauri/target/debug/shothop.exe` (finish or skip the setup wizard first). About 10 s later the log shows `ShotHop <version> is available` and the window shows the banner. **Update now** downloads it and checks the signature; **Restart now** stops adb, runs the installer and opens the installed app.

Never ship a build with `dangerousInsecureTransportProtocol`. The override exists only for these tests.
