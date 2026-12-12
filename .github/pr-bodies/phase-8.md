# Phase 8: Landing page (Next.js)

## What was built
- **Removed the Astro scaffold**: `site/` deleted from git and from `pnpm-workspace.yaml`, CI, root scripts, `.gitignore`, Prettier ignores, README, CONTRIBUTING and CLAUDE.md (now documents `web/`).
- **`web/`**: Next.js 16.5 (App Router, Cache Components, TypeScript, Tailwind v4, ESLint, `src/`) from create-next-app, plus shadcn/ui (`radix-nova`, same style as the app).
  - **Home**: hero with "Take a screenshot on your phone. Paste it on your PC.", a drawn demo placeholder, how it works in 3 steps, 9 features, Download for Windows, FAQ (native `<details>`), GitHub links.
  - **Setup guide** (`/setup`): install, Developer options, USB and Wi-Fi (QR, pairing code, cable once) for Samsung, Huawei and other Android phones, screenshot, troubleshooting. Same steps as the app's wizard.
  - **Privacy** (`/privacy`): no accounts, no cloud, no telemetry; the update check is the only internet request; the site has no cookies or analytics.
  - **Changelog** (`/changelog`): from GitHub Releases, Markdown notes rendered as elements (never HTML), beta badge, fallbacks for "none published" and "API failed".
  - **Download button**: newest stable release's `*_x64-setup.exe` (else newest pre-release, marked beta), with version, size, portable zip and release notes links; falls back to the Releases page when the API returns nothing usable. Drafts are always dropped.
  - Release data: one server-side API call in `"use cache"` + `cacheLife("hours")` (ISR, 1 h; failures retried after a minute), optional `GITHUB_TOKEN`.
  - **SEO**: metadata API (title template, canonical, Open Graph, Twitter), `opengraph-image.tsx` (`next/og`), `sitemap.ts`, `robots.ts`, app icon as favicon.
  - **Brand**: `web/src/config/brand.ts` holds name, links and colours (app theme + icon blue, AA in light and dark). Footer: "Made by Akila Lakshitha" linking to his GitHub profile.
  - Static-first: every route is static or ISR; no analytics, tracking or cookies. Light/dark follows the system, as in the app; skip link, visible focus, keyboard-only FAQ.
- **CI**: the gates job builds `web/` with an `actions/cache@v6` cache of `web/.next/cache` and runs the Playwright smoke tests (web lint and Vitest run through `pnpm lint` / `pnpm test`).
- **`docs/deploying-web.md`**: Vercel import (Root Directory `web`, Next.js preset), skipping unaffected deployments, optional `GITHUB_TOKEN` / `SITE_URL`, custom domain, how release data refreshes.

## Requirements
Landing page for the product (runbook Phase 8); links FR-21 (releases) and the Privacy NFR (no telemetry, no cookies on the site).

## Tests added
- **Vitest (53)**: release parsing and asset picking (installer, never the `.sig`; portable; drafts dropped; foreign URLs rejected), `fetchReleases` with a fake GitHub API (success, token header, empty, 404, 403 rate limit, 502, bad JSON, network error, timeout), `pickDownload` (stable first, beta fallback, no installer), **download button** (latest release, beta only, no zip, nothing published, drafts only, API failure, unique ids), **changelog parser** (the real v0.1.0-beta.1 body, lists, headings, unsafe links, HTML kept as text), Markdown renderer, formatters, favicon equals the app icon, `siteUrl`.
- **Playwright (28, light desktop + dark mobile)** against `next build && next start` on the system Chrome: every page loads with one h1 and no console errors; every internal link and fragment works; the download button links to the installer or to GitHub Releases and that link answers 200; setup guide sections; FAQ opens with the keyboard; 404 page; sitemap, robots and Open Graph image; no cookies.

## Gate results (local)
- `pnpm install --frozen-lockfile`, `pnpm lint` (app + web), `pnpm test` (app 179, web 53), `pnpm version:check`
- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` (260 + integration), dev-CLI clippy and tests
- `pnpm --filter app tauri build --debug --no-bundle`, `pnpm --filter web lint`, `pnpm --filter web build` (all routes static; `/` and `/changelog` revalidate 1 h)
- `pnpm --filter web e2e`: 28 passed. `e2e-device.ps1` skipped (no phone).

## Lighthouse (`pnpm --filter web lighthouse`, headless Chrome)
| Page | Form factor | Scheme | Performance | Accessibility | Best practices | SEO |
|---|---|---|---|---|---|---|
| Home | mobile | light | 100 | 100 | 100 | 100 |
| Setup guide | mobile | light | 100 | 100 | 100 | 100 |
| Home | desktop | light | 100 | 100 | 100 | 100 |
| Setup guide | desktop | light | 100 | 100 | 100 | 100 |
| Home / Setup guide | mobile + desktop | dark | 100 | 100 | 100 | 100 |

## Known issues / human steps
- Not deployed: the owner connects Vercel (`docs/deploying-web.md`). The agent never logged in to Vercel.
- The only release is a draft, so the live download button shows the fallback (Releases page). The latest-release path is tested with a fake API.
- An `astro dev` process started outside this run keeps the empty `site/` folder on disk; it's untracked.
- Demo video is a placeholder.

🤖 Generated with [Claude Code](https://claude.com/claude-code)
