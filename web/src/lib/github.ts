import { cacheLife } from "next/cache";
import { fetchReleases, pickDownload, type Download, type Release } from "@/lib/releases";

/**
 * ShotHop's releases, fetched on the server at build time and refreshed in the
 * background at most once an hour (ISR). A failed fetch is retried after a minute.
 * `GITHUB_TOKEN` is optional: it only raises the API rate limit.
 */
export async function getReleases(): Promise<Release[] | null> {
  "use cache";
  const releases = await fetchReleases({
    token: process.env.GITHUB_TOKEN || undefined,
  });
  if (releases) cacheLife("hours");
  else cacheLife("minutes");
  return releases;
}

export async function getDownload(): Promise<Download | null> {
  return pickDownload(await getReleases());
}
