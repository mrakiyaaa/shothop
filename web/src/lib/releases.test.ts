import { describe, expect, it } from "vitest";
import { apiRelease, asset, fakeFetch, json } from "@/test/fixtures";
import {
  fetchReleases,
  parseReleases,
  pickDownload,
  pickInstaller,
  pickPortable,
  toAsset,
  toRelease,
} from "./releases";

describe("toAsset", () => {
  it("reads name, size and download URL", () => {
    expect(toAsset(asset("a.exe", 10))).toEqual({
      name: "a.exe",
      size: 10,
      url: "https://github.com/mrakiyaaa/shothop/releases/download/v1.0.0/a.exe",
    });
  });

  it("rejects malformed assets and non-GitHub URLs", () => {
    expect(toAsset(null)).toBeNull();
    expect(
      toAsset({ name: "a.exe", size: -1, browser_download_url: "https://github.com/x" }),
    ).toBeNull();
    expect(toAsset({ name: "a.exe", size: 1 })).toBeNull();
    expect(
      toAsset({ name: "a.exe", size: 1, browser_download_url: "https://evil.example/a.exe" }),
    ).toBeNull();
    expect(
      toAsset({ name: "a.exe", size: 1, browser_download_url: "http://github.com/a.exe" }),
    ).toBeNull();
  });
});

describe("pickInstaller / pickPortable", () => {
  const assets = apiRelease("1.0.0")
    .assets.map(toAsset)
    .filter((a) => a !== null);

  it("picks the setup exe, never its signature", () => {
    expect(pickInstaller(assets)?.name).toBe("ShotHop_1.0.0_x64-setup.exe");
    expect(pickInstaller(assets.filter((a) => !a.name.endsWith(".exe")))).toBeNull();
  });

  it("picks the portable zip", () => {
    expect(pickPortable(assets)?.name).toBe("ShotHop_1.0.0_x64-portable.zip");
    expect(pickPortable([])).toBeNull();
  });
});

describe("toRelease", () => {
  it("maps an API release", () => {
    const release = toRelease(apiRelease("1.2.0"));
    expect(release).toMatchObject({
      tag: "v1.2.0",
      version: "1.2.0",
      name: "ShotHop 1.2.0",
      prerelease: false,
      publishedAt: "2026-12-13T10:00:00Z",
    });
    expect(release?.installer?.size).toBe(7_002_738);
    expect(release?.portable?.name).toBe("ShotHop_1.2.0_x64-portable.zip");
  });

  it("drops drafts, so a token with push access never leaks one", () => {
    expect(toRelease(apiRelease("1.2.0", { draft: true }))).toBeNull();
  });

  it("fills in a missing name and body", () => {
    const raw = { ...apiRelease("2.0.0"), name: null, body: null };
    expect(toRelease(raw)).toMatchObject({ name: "ShotHop 2.0.0", body: "" });
  });

  it("rejects releases without a tag or with a foreign page URL", () => {
    expect(toRelease({ ...apiRelease("1.0.0"), tag_name: "" })).toBeNull();
    expect(toRelease({ ...apiRelease("1.0.0"), html_url: "javascript:alert(1)" })).toBeNull();
    expect(toRelease("nope")).toBeNull();
  });
});

describe("parseReleases", () => {
  it("keeps order and skips drafts and junk", () => {
    const list = parseReleases([
      apiRelease("1.1.0", { draft: true }),
      apiRelease("1.0.0"),
      42,
      apiRelease("0.9.0", { prerelease: true }),
    ]);
    expect(list?.map((r) => r.version)).toEqual(["1.0.0", "0.9.0"]);
  });

  it("returns null when the payload isn't a list", () => {
    expect(parseReleases({ message: "Not Found" })).toBeNull();
  });
});

describe("pickDownload", () => {
  const parse = (raw: unknown[]) => parseReleases(raw);

  it("prefers the newest stable release", () => {
    const d = pickDownload(
      parse([apiRelease("2.0.0-beta.1", { prerelease: true }), apiRelease("1.0.0")]),
    );
    expect(d?.release.version).toBe("1.0.0");
    expect(d?.asset.name).toBe("ShotHop_1.0.0_x64-setup.exe");
  });

  it("falls back to the newest pre-release when there is no stable one", () => {
    const d = pickDownload(parse([apiRelease("0.1.0-beta.2", { prerelease: true })]));
    expect(d?.release.version).toBe("0.1.0-beta.2");
  });

  it("skips releases without an installer", () => {
    const d = pickDownload(
      parse([
        apiRelease("1.1.0", { assets: [asset("notes.txt", 1, "v1.1.0")] }),
        apiRelease("1.0.0"),
      ]),
    );
    expect(d?.release.version).toBe("1.0.0");
  });

  it("gives null with no releases or a failed fetch", () => {
    expect(pickDownload([])).toBeNull();
    expect(pickDownload(null)).toBeNull();
  });
});

describe("fetchReleases", () => {
  it("asks the GitHub API for this repo's releases", async () => {
    const fake = fakeFetch(() => json([apiRelease("1.0.0")]));
    const list = await fetchReleases({ fetch: fake.fetch });
    expect(list?.[0]?.version).toBe("1.0.0");
    expect(fake.calls[0]?.url).toBe(
      "https://api.github.com/repos/mrakiyaaa/shothop/releases?per_page=30",
    );
    const headers = fake.calls[0]?.init?.headers as Record<string, string>;
    expect(headers.Accept).toBe("application/vnd.github+json");
    expect(headers.Authorization).toBeUndefined();
  });

  it("sends GITHUB_TOKEN as a bearer token when given", async () => {
    const fake = fakeFetch(() => json([]));
    await fetchReleases({ fetch: fake.fetch, token: "t0ken" });
    const headers = fake.calls[0]?.init?.headers as Record<string, string>;
    expect(headers.Authorization).toBe("Bearer t0ken");
  });

  it("returns an empty list when nothing is published", async () => {
    expect(await fetchReleases({ fetch: fakeFetch(() => json([])).fetch })).toEqual([]);
  });

  it.each([
    ["not found (private repo)", () => json({ message: "Not Found" }, 404)],
    ["rate limited", () => json({ message: "API rate limit exceeded" }, 403)],
    ["server error", () => new Response("oops", { status: 502 })],
    ["bad JSON", () => new Response("<html>", { status: 200 })],
    [
      "network failure",
      () => {
        throw new TypeError("fetch failed");
      },
    ],
  ])("returns null on %s", async (_name, respond) => {
    expect(await fetchReleases({ fetch: fakeFetch(respond).fetch })).toBeNull();
  });

  it("gives up after the timeout", async () => {
    const hang = ((_url: RequestInfo | URL, init?: RequestInit) =>
      new Promise<Response>((_resolve, reject) => {
        init?.signal?.addEventListener("abort", () => reject(init.signal?.reason));
      })) as typeof fetch;
    expect(await fetchReleases({ fetch: hang, timeoutMs: 20 })).toBeNull();
  });
});
