import { render, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { fetchReleases, pickDownload } from "@/lib/releases";
import { apiRelease, fakeFetch, json } from "@/test/fixtures";
import { DownloadButton } from "./download-button";

const RELEASES_PAGE = "https://github.com/mrakiyaaa/shothop/releases";

/** What the page does: fetch (here through a fake GitHub API), pick, render. */
async function renderWith(respond: () => Response) {
  const download = pickDownload(await fetchReleases({ fetch: fakeFetch(respond).fetch }));
  return render(<DownloadButton download={download} />);
}

describe("DownloadButton", () => {
  it("links to the direct download route and shows the latest version and size", async () => {
    await renderWith(() =>
      json([apiRelease("1.3.0-beta.1", { prerelease: true }), apiRelease("1.2.0")]),
    );
    const link = screen.getByRole("link", { name: /download for windows/i });
    expect(link).toHaveAttribute("href", "/download");
    expect(link).toHaveAccessibleDescription("Version 1.2.0 · 6.7 MB · Windows 10 and 11");
    expect(screen.getByRole("link", { name: "Portable zip (8.7 MB)" })).toHaveAttribute(
      "href",
      "/download/portable",
    );
    expect(screen.getByRole("link", { name: /all releases/i })).toHaveAttribute(
      "href",
      RELEASES_PAGE,
    );
  });

  it("marks a pre-release as beta when it's the only one", async () => {
    await renderWith(() => json([apiRelease("0.1.0-beta.1", { prerelease: true })]));
    expect(screen.getByText(/Version 0\.1\.0-beta\.1 \(beta\)/)).toBeInTheDocument();
  });

  it("keeps the portable link available when API metadata has no zip", async () => {
    const release = apiRelease("1.0.0");
    release.assets = release.assets.filter(
      (a) => !String((a as { name: string }).name).endsWith(".zip"),
    );
    await renderWith(() => json([release]));
    expect(screen.getByRole("link", { name: "Portable zip" })).toHaveAttribute(
      "href",
      "/download/portable",
    );
  });

  it("keeps the direct download and secondary links when nothing is published", async () => {
    const { container } = await renderWith(() => json([]));
    const link = screen.getByRole("link", { name: /download for windows/i });
    expect(link).toHaveAttribute("href", "/download");
    expect(within(container).getByRole("link", { name: "Portable zip" })).toHaveAttribute(
      "href",
      "/download/portable",
    );
    expect(within(container).getByRole("link", { name: /all releases/i })).toHaveAttribute(
      "href",
      RELEASES_PAGE,
    );
    expect(screen.queryByText(/Version/)).toBeNull();
  });

  it("keeps the direct download when only drafts exist", async () => {
    await renderWith(() => json([apiRelease("0.1.0-beta.1", { draft: true, prerelease: true })]));
    expect(screen.getByRole("link", { name: /download for windows/i })).toHaveAttribute(
      "href",
      "/download",
    );
  });

  it("keeps the direct download without version details when the API fails", async () => {
    await renderWith(() => json({ message: "API rate limit exceeded" }, 403));
    expect(screen.getByRole("link", { name: /download for windows/i })).toHaveAttribute(
      "href",
      "/download",
    );
    expect(screen.queryByText(/Version/)).toBeNull();
  });

  it("gives each button on a page its own description id", () => {
    const download = pickDownload([
      {
        tag: "v1.0.0",
        version: "1.0.0",
        name: "ShotHop 1.0.0",
        url: "https://github.com/mrakiyaaa/shothop/releases/tag/v1.0.0",
        publishedAt: null,
        prerelease: false,
        body: "",
        installer: { name: "ShotHop_1.0.0_x64-setup.exe", size: 1024, url: "https://github.com/a" },
        portable: null,
      },
    ]);
    render(
      <>
        <DownloadButton download={download} />
        <DownloadButton download={download} id="download-bottom" />
      </>,
    );
    const [top, bottom] = screen.getAllByRole("link", { name: /download for windows/i });
    expect(top).toHaveAttribute("aria-describedby", "download-details");
    expect(bottom).toHaveAttribute("aria-describedby", "download-bottom-details");
  });
});
