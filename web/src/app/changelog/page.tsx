import type { Metadata } from "next";
import { ExternalLink } from "lucide-react";
import { Markdown } from "@/components/markdown";
import { Badge } from "@/components/ui/badge";
import { brand } from "@/config/brand";
import { formatDate } from "@/lib/format";
import { getReleases } from "@/lib/github";

export const metadata: Metadata = {
  title: "Changelog",
  description: "What's new in each ShotHop release, from GitHub Releases.",
  alternates: { canonical: "/changelog" },
};

export default async function ChangelogPage() {
  const releases = await getReleases();
  return (
    <div className="mx-auto max-w-3xl px-4 py-12 sm:px-6">
      <h1 className="text-4xl font-bold tracking-tight">Changelog</h1>
      <p className="mt-4 text-lg text-muted-foreground">
        Every ShotHop release, newest first. The app shows these notes too, in its update banner.
      </p>

      {releases === null ? (
        <p className="mt-10 rounded-xl border p-5" data-testid="changelog-fallback">
          The release list couldn’t be loaded right now. See every release on{" "}
          <a href={brand.repo.releasesUrl} className="text-brand underline underline-offset-4">
            GitHub Releases
          </a>
          .
        </p>
      ) : releases.length === 0 ? (
        <p className="mt-10 rounded-xl border p-5" data-testid="changelog-empty">
          No releases have been published yet. Follow{" "}
          <a href={brand.repo.releasesUrl} className="text-brand underline underline-offset-4">
            GitHub Releases
          </a>{" "}
          for the first one.
        </p>
      ) : (
        <ol className="mt-10 space-y-10" data-testid="changelog-list">
          {releases.map((release) => {
            const date = formatDate(release.publishedAt);
            return (
              <li key={release.tag}>
                <article className="rounded-xl border p-5 sm:p-6">
                  <header className="flex flex-wrap items-baseline gap-x-3 gap-y-1">
                    <h2 className="text-2xl font-bold tracking-tight">{release.name}</h2>
                    {release.prerelease ? <Badge variant="secondary">Beta</Badge> : null}
                    {date && release.publishedAt ? (
                      <time
                        dateTime={release.publishedAt}
                        className="text-sm text-muted-foreground"
                      >
                        {date}
                      </time>
                    ) : null}
                  </header>
                  <div className="mt-4">
                    <Markdown markdown={release.body} title={release.name} />
                  </div>
                  <p className="mt-4 text-sm">
                    <a
                      href={release.url}
                      className="inline-flex items-center gap-1 text-brand underline underline-offset-4"
                    >
                      {release.tag} on GitHub
                      <ExternalLink aria-hidden="true" className="size-3.5" />
                    </a>
                  </p>
                </article>
              </li>
            );
          })}
        </ol>
      )}
    </div>
  );
}
