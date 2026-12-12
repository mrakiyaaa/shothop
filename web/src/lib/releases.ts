// Reads ShotHop's releases from the GitHub REST API.
// Pure functions with an injectable fetch, so tests run without the network.
// The cached wrappers the pages use live in ./github.ts.

import { brand } from "@/config/brand";

export interface ReleaseAsset {
  name: string;
  size: number;
  url: string;
}

export interface Release {
  tag: string;
  version: string;
  name: string;
  url: string;
  publishedAt: string | null;
  prerelease: boolean;
  body: string;
  installer: ReleaseAsset | null;
  portable: ReleaseAsset | null;
}

/** What the download button needs: the release to offer, if any. */
export interface Download {
  release: Release;
  asset: ReleaseAsset;
}

export interface FetchOptions {
  fetch?: typeof fetch;
  token?: string;
  apiUrl?: string;
  timeoutMs?: number;
}

const INSTALLER = /_x64-setup\.exe$/i;
const PORTABLE = /_x64-portable\.zip$/i;

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function str(value: unknown): string | null {
  return typeof value === "string" && value.length > 0 ? value : null;
}

function isGitHubUrl(value: string): boolean {
  try {
    const url = new URL(value);
    return url.protocol === "https:" && url.hostname === "github.com";
  } catch {
    return false;
  }
}

/** One asset from the API, or null if it's malformed or not a github.com download. */
export function toAsset(raw: unknown): ReleaseAsset | null {
  if (!isRecord(raw)) return null;
  const name = str(raw.name);
  const url = str(raw.browser_download_url);
  const size = raw.size;
  if (!name || !url || typeof size !== "number" || !Number.isFinite(size) || size < 0) return null;
  if (!isGitHubUrl(url)) return null;
  return { name, url, size };
}

/** The Windows installer (`ShotHop_<v>_x64-setup.exe`), never its `.sig`. */
export function pickInstaller(assets: ReleaseAsset[]): ReleaseAsset | null {
  return assets.find((a) => INSTALLER.test(a.name)) ?? null;
}

export function pickPortable(assets: ReleaseAsset[]): ReleaseAsset | null {
  return assets.find((a) => PORTABLE.test(a.name)) ?? null;
}

/** One release from the API. Drafts and malformed entries give null. */
export function toRelease(raw: unknown): Release | null {
  if (!isRecord(raw)) return null;
  if (raw.draft === true) return null;
  const tag = str(raw.tag_name);
  const url = str(raw.html_url);
  if (!tag || !url || !isGitHubUrl(url)) return null;
  const assets = Array.isArray(raw.assets)
    ? raw.assets.map(toAsset).filter((a): a is ReleaseAsset => a !== null)
    : [];
  const version = tag.replace(/^v/i, "");
  return {
    tag,
    version,
    name: str(raw.name) ?? `${brand.name} ${version}`,
    url,
    publishedAt: str(raw.published_at),
    prerelease: raw.prerelease === true,
    body: typeof raw.body === "string" ? raw.body : "",
    installer: pickInstaller(assets),
    portable: pickPortable(assets),
  };
}

/** The API's release list, newest first; malformed entries and drafts dropped. */
export function parseReleases(raw: unknown): Release[] | null {
  if (!Array.isArray(raw)) return null;
  return raw.map(toRelease).filter((r): r is Release => r !== null);
}

/**
 * The release the download button offers: the newest stable release with an installer,
 * else the newest pre-release with one. Null means "show the Releases page link".
 */
export function pickDownload(releases: Release[] | null): Download | null {
  if (!releases) return null;
  const withInstaller = releases.filter((r) => r.installer !== null);
  const release = withInstaller.find((r) => !r.prerelease) ?? withInstaller[0];
  if (!release || !release.installer) return null;
  return { release, asset: release.installer };
}

/**
 * Fetches the newest releases. Returns null on any failure (network, rate limit,
 * private repo, bad JSON), so callers show the fallback; an empty list means
 * the repo has no published releases.
 */
export async function fetchReleases(options: FetchOptions = {}): Promise<Release[] | null> {
  const doFetch = options.fetch ?? fetch;
  const api = (options.apiUrl ?? "https://api.github.com").replace(/\/+$/, "");
  const headers: Record<string, string> = {
    Accept: "application/vnd.github+json",
    "X-GitHub-Api-Version": "2022-11-28",
    "User-Agent": "shothop-web",
  };
  if (options.token) headers.Authorization = `Bearer ${options.token}`;
  try {
    const response = await doFetch(
      `${api}/repos/${brand.repo.owner}/${brand.repo.name}/releases?per_page=30`,
      { headers, signal: AbortSignal.timeout(options.timeoutMs ?? 10_000) },
    );
    if (!response.ok) return null;
    return parseReleases(await response.json());
  } catch {
    return null;
  }
}
