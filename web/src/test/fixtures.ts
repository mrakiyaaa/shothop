// GitHub API release objects shaped like the real ones (trimmed to the fields ShotHop reads).

export function asset(name: string, size: number, tag = "v1.0.0") {
  return {
    name,
    size,
    browser_download_url: `https://github.com/mrakiyaaa/shothop/releases/download/${tag}/${name}`,
  };
}

export function apiRelease(
  version: string,
  options: { prerelease?: boolean; draft?: boolean; body?: string; assets?: unknown[] } = {},
) {
  const tag = `v${version}`;
  return {
    tag_name: tag,
    name: `ShotHop ${version}`,
    html_url: `https://github.com/mrakiyaaa/shothop/releases/tag/${tag}`,
    draft: options.draft ?? false,
    prerelease: options.prerelease ?? false,
    published_at: "2026-12-13T10:00:00Z",
    body: options.body ?? `## ShotHop ${version}\r\n\r\n- First change\r\n- Second change`,
    assets: options.assets ?? [
      asset("latest.json", 975, tag),
      asset("SHA256SUMS.txt", 388, tag),
      asset(`ShotHop_${version}_x64-portable.zip`, 9_099_117, tag),
      asset(`ShotHop_${version}_x64-setup.exe`, 7_002_738, tag),
      asset(`ShotHop_${version}_x64-setup.exe.sig`, 456, tag),
    ],
  };
}

/** A fetch stand-in that answers every request with one response. */
export function fakeFetch(respond: () => Response | Promise<Response>) {
  const calls: { url: string; init?: RequestInit }[] = [];
  const fn = (async (input: RequestInfo | URL, init?: RequestInit) => {
    calls.push({ url: String(input), init });
    return respond();
  }) as typeof fetch;
  return { fetch: fn, calls };
}

export function json(body: unknown, status = 200): Response {
  return new Response(JSON.stringify(body), {
    status,
    headers: { "Content-Type": "application/json" },
  });
}
