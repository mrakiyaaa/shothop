# Contributing to ShotHop

Thanks for helping. Bug reports, ideas and pull requests are all welcome.

## Ground rules

- Be kind. This project follows the [Code of Conduct](CODE_OF_CONDUCT.md).
- Report security problems privately, as described in [SECURITY.md](SECURITY.md), not in public issues.
- ShotHop never sends screenshots or data anywhere. Contributions must keep it that way: no telemetry, no cloud services.

## Getting started

Follow the "Build from source" section of the [README](README.md). In short:

```powershell
pnpm install
pnpm fetch-adb
pnpm dev
```

## Making a change

1. Fork the repo and branch from `develop`.
2. Keep each commit to one logical change, with a [Conventional Commits](https://www.conventionalcommits.org/) message, for example `feat(core): watch custom folders` or `fix(ui): keep focus on the pause button`.
3. Add or update tests for what you change. Bug fixes come with a test that would have caught the bug.
4. Run the checks before you push:

   ```powershell
   pnpm install --frozen-lockfile
   pnpm lint
   pnpm test
   cd app/src-tauri; cargo fmt --check; cargo clippy --all-targets -- -D warnings; cargo test; cd ../..
   pnpm --filter app tauri build --debug --no-bundle
   pnpm --filter web build
   pnpm --filter web e2e           # Playwright smoke tests (uses the installed Chrome)
   ```

5. Open a pull request into `develop` and fill in the template, including which requirements (FR-xx in [docs/requirements.md](docs/requirements.md)) it touches.

## Architecture in one minute

- The Rust core (`app/src-tauri`) does all the work: running adb, reading files, writing the clipboard.
- The React UI (`app/src`) only calls typed Tauri commands through `app/src/lib/api.ts` and listens to events.
- adb is the bundled sidecar downloaded by `scripts/fetch-adb.ps1`; never rely on a system adb.

## Code style

- TypeScript: ESLint and Prettier (`pnpm lint`, `pnpm format`).
- Rust: `rustfmt` and `clippy` with warnings as errors. No `unwrap()` or `expect()` outside tests.
- Don't silence lints or skip tests to get a green build.
