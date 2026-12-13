# Deploying the landing page (Vercel)

The landing page is the Next.js app in `web/`. It's built for Vercel, but the build agent never deploys it or signs in to Vercel: connecting the repo is a one-time step for the owner. Everything below happens in the Vercel dashboard; nothing needs to change in the repo.

## 1. Import the repo

1. Sign in at <https://vercel.com> with your GitHub account.
2. **Add New... > Project**, find `mrakiyaaa/shothop` and click **Import**. If it isn't listed, use **Adjust GitHub App Permissions** to give Vercel access to the repo.
3. On the configure screen:
   - **Root Directory**: click **Edit** and pick `web`.
   - **Framework Preset**: Next.js (detected automatically).
   - **Build and Output Settings**: leave the defaults. Vercel sees `pnpm-lock.yaml` at the repo root and installs with pnpm (the version in the root `package.json`'s `packageManager`).
   - **Environment Variables**: none are required. See step 3 for the optional ones.
4. Click **Deploy**. The first build takes a minute or two.

## 2. Don't rebuild the site for app-only changes

Vercel skips a deployment when nothing in the project's Root Directory (or the workspace packages it depends on) changed, as long as **Skip deployments when there are no changes to the root directory or its dependencies** is on.

1. Open the project's **Settings > Build and Deployment** (in older dashboards: **Settings > Git**).
2. Under **Root Directory**, check that **Skip deployments when there are no changes to the root directory or its dependencies** is turned **on** (it's on by default for new projects; keep it that way).

Commits that only touch `app/`, `docs/` or `scripts/` then show as "Skipped" instead of building the site again.

Which branch goes live: Vercel uses the repo's default branch (`master`) for **Production**. Pushes to `develop` and pull requests get **Preview** deployments with their own URLs. To skip previews, set **Settings > Git > Ignored Build Step** to the command `[ "$VERCEL_ENV" != "production" ]` (exit code 0 means "skip").

## 3. Optional environment variables

Set these under **Settings > Environment Variables** (Production, and Preview if you like), then redeploy.

| Name | What it does | Needed? |
| --- | --- | --- |
| `GITHUB_TOKEN` | Used only on the server to read the release list from the GitHub API. Unauthenticated requests are limited to 60 an hour per IP, which builds on shared machines can hit; a token raises the limit. Create a **fine-grained token** with **Public repositories (read-only)** access and no other permissions. Drafts are never shown, even if the token could see them. | No. Without it, the site still works; when the API refuses, the download button and changelog link to GitHub Releases instead. |
| `SITE_URL` | The site's public address, for example `https://shothop.app`. Used for canonical links, the sitemap, `robots.txt` and Open Graph tags. | No. Without it, Vercel's production domain (`VERCEL_PROJECT_PRODUCTION_URL`) is used. Set it once you add a custom domain. |

The site has no analytics, tracking or cookies. Don't turn on Vercel Web Analytics or Speed Insights unless you also update the privacy page.

## 4. Add a custom domain

1. **Settings > Domains > Add**, type the domain (for example `shothop.app`) and click **Add**.
2. Vercel shows the DNS records to create at your domain registrar: an `A` record for the apex domain and/or a `CNAME` (`cname.vercel-dns.com`) for `www`. Add them, then wait for the check mark (minutes to a few hours).
3. Choose which form is primary (`shothop.app` or `www.shothop.app`); Vercel redirects the other one.
4. Set `SITE_URL` to the primary address (step 3) and redeploy, so the sitemap and Open Graph tags use it.
5. Optional: put the address in the GitHub repo's **About > Website** and in `README.md`.

## How the release data stays fresh

- Pages are built as static HTML. The home page and the changelog read the release list from the GitHub API at build time and refresh it in the background at most once an hour (Incremental Static Regeneration, via `"use cache"` and `cacheLife("hours")` in `web/src/lib/github.ts`). If the API fails, the fallback is retried after a minute.
- Publishing a release on GitHub therefore shows up on the site within about an hour, without a redeploy. To show it at once, click **Redeploy** on the latest production deployment.
- The download button always points to `/download`, which redirects straight to the stable release's `ShotHop_x64-setup.exe` asset. `/download/portable` does the same for `ShotHop_x64-portable.zip`. Version and installer size are shown from GitHub Releases metadata when available; the links remain usable if that API lookup fails. Both stable-name assets are packaged and checksummed by the release workflow.

## Checking a build locally

```powershell
pnpm install
pnpm --filter web build
pnpm --filter web start          # http://localhost:3000
pnpm --filter web e2e            # Playwright smoke tests (builds first; uses installed Chrome)
pnpm --filter web lighthouse     # after a build: Lighthouse on Home and Setup, 95+ required
```

## Replacing the demo placeholder

The hero shows a drawn placeholder (`web/src/components/demo-placeholder.tsx`). To use a real recording, put a short, muted MP4 or WebM (under about 2 MB) in `web/public/`, and replace the placeholder's contents with a `<video autoPlay muted loop playsInline>` plus a text caption. Keep it lazy and small so the Lighthouse performance score stays above 95.
