import { expect, test, type Page } from "@playwright/test";
import { pages } from "../src/lib/pages";

const RELEASES_PAGE = "https://github.com/mrakiyaaa/shothop/releases";

/** Collects console errors and uncaught exceptions while a page is open. */
function watchErrors(page: Page): string[] {
  const errors: string[] = [];
  page.on("console", (msg) => {
    if (msg.type() === "error") errors.push(msg.text());
  });
  page.on("pageerror", (err) => errors.push(err.message));
  return errors;
}

for (const path of pages) {
  test(`${path} loads without console errors`, async ({ page }) => {
    const errors = watchErrors(page);
    const response = await page.goto(path);
    expect(response?.status()).toBe(200);
    await expect(page.locator("h1")).toHaveCount(1);
    await expect(page.locator("h1")).toBeVisible();
    await expect(page).toHaveTitle(/ShotHop/);
    await expect(page.getByRole("link", { name: "Akila Lakshitha" })).toHaveAttribute(
      "href",
      "https://github.com/mrakiyaaa",
    );
    await page.waitForLoadState("networkidle");
    expect(errors).toEqual([]);
  });

  test(`${path} has only working internal links`, async ({ page, request }) => {
    await page.goto(path);
    const hrefs = await page
      .locator("a[href]")
      .evaluateAll((links) => links.map((a) => a.getAttribute("href") ?? ""));
    const internal = [...new Set(hrefs.filter((h) => h.startsWith("/") || h.startsWith("#")))];
    expect(internal.length).toBeGreaterThan(0);
    for (const href of internal) {
      const [target, hash] = href.split("#");
      if (target) {
        // Don't follow redirects: /download and /download/portable point at multi-MB release
        // assets (checked with HEAD in their own tests), and downloading them hit the timeout.
        const res = await request.get(target, { maxRedirects: 0 });
        const redirect = res.status() >= 300 && res.status() < 400;
        expect(redirect ? 200 : res.status(), href).toBe(200);
        if (redirect) expect(res.headers()["location"], href).toMatch(/^https:\/\//);
      }
      if (hash) {
        // Fragment links must point at an element on the target page.
        const url = target || path;
        if (url === path) {
          await expect(page.locator(`[id="${hash}"]`), href).toHaveCount(1);
        } else {
          const other = await request.get(url);
          expect(await other.text(), href).toContain(`id="${hash}"`);
        }
      }
    }
  });
}

test("the download button redirects directly to the latest installer", async ({
  page,
  request,
}) => {
  await page.goto("/");
  const button = page.getByRole("link", { name: "Download for Windows" }).first();
  await expect(button).toBeVisible();
  const href = (await button.getAttribute("href")) ?? "";
  const kind = await button.getAttribute("data-testid");
  expect(href).toBe("/download");
  if (kind === "download-latest") {
    await expect(
      page.getByText(/^Version \S+.* · .+ MB · Windows 10 and 11$/).first(),
    ).toBeVisible();
  } else {
    expect(kind).toBe("download-fallback");
    await expect(page.getByText("Windows 10 and 11").first()).toBeVisible();
  }
  await expect(page.getByRole("link", { name: "Portable zip" }).first()).toHaveAttribute(
    "href",
    "/download/portable",
  );
  await expect(page.getByRole("link", { name: "All releases" }).first()).toHaveAttribute(
    "href",
    RELEASES_PAGE,
  );
  const res = await request.fetch(new URL(href, page.url()).toString(), {
    method: "HEAD",
    maxRedirects: 0,
  });
  expect(res.status()).toBe(302);
  expect(res.headers()["location"]).toMatch(
    /^https:\/\/github\.com\/mrakiyaaa\/shothop\/releases\/latest\/download\/ShotHop_x64-setup\.exe$/,
  );
  const asset = await request.fetch(res.headers()["location"], { method: "HEAD" });
  expect(asset.status()).toBe(200);
});

test("portable zip download redirects directly to the stable GitHub asset", async ({
  page,
  request,
}) => {
  await page.goto("/");
  const res = await request.fetch(new URL("/download/portable", page.url()).toString(), {
    method: "HEAD",
    maxRedirects: 0,
  });
  expect(res.status()).toBe(302);
  expect(res.headers()["location"]).toMatch(
    /^https:\/\/github\.com\/mrakiyaaa\/shothop\/releases\/latest\/download\/ShotHop_x64-portable\.zip$/,
  );
  const asset = await request.fetch(res.headers()["location"], { method: "HEAD" });
  expect(asset.status()).toBe(200);
});

test("the setup guide covers Samsung, Huawei and other phones over USB and Wi-Fi", async ({
  page,
}) => {
  await page.goto("/setup");
  for (const id of ["samsung", "huawei", "other", "usb", "wifi"]) {
    await expect(page.locator(`[id="${id}"]`)).toHaveCount(1);
  }
});

test("the iPhone section renders in the setup guide and the features list", async ({ page }) => {
  await page.goto("/setup");
  const section = page.locator("section#iphone");
  await expect(section.getByRole("heading", { name: /iPhone/ })).toBeVisible();
  await expect(section.getByText("New in 1.1")).toBeVisible();
  await expect(section.getByText(/Back Tap > Double Tap/)).toBeVisible();
  await expect(section.getByRole("link", { name: "Send to ShotHop recipe" })).toHaveAttribute(
    "href",
    "https://github.com/mrakiyaaa/shothop/blob/master/docs/iphone-shortcut.md",
  );
  await page.getByRole("link", { name: "iPhone (new in 1.1)" }).click();
  await expect(page).toHaveURL(/#iphone$/);

  await page.goto("/");
  const card = page.getByRole("heading", { name: /iPhone too/ });
  await expect(card).toBeVisible();
  await expect(card).toContainText("New in 1.1");
});

test("the FAQ opens with the keyboard", async ({ page }) => {
  await page.goto("/");
  const summary = page.locator("summary").first();
  await summary.focus();
  await page.keyboard.press("Enter");
  await expect(page.locator("details").first()).toHaveAttribute("open", "");
});

test("unknown pages give a 404 with a way home", async ({ page }) => {
  const response = await page.goto("/no-such-page");
  expect(response?.status()).toBe(404);
  await expect(page.getByRole("link", { name: "Back to the home page" })).toBeVisible();
});

test("SEO files are served", async ({ request }) => {
  const sitemap = await request.get("/sitemap.xml");
  expect(sitemap.status()).toBe(200);
  const xml = await sitemap.text();
  for (const path of pages) expect(xml).toMatch(new RegExp(`<loc>https?://[^<]+${path}</loc>`));
  expect(xml.match(/<loc>/g)?.length).toBe(pages.length);

  const robots = await request.get("/robots.txt");
  expect(await robots.text()).toContain("Sitemap:");

  const og = await request.get("/opengraph-image");
  expect(og.status()).toBe(200);
  expect(og.headers()["content-type"]).toContain("image/png");
});

test("no cookies are set", async ({ page, context }) => {
  for (const path of pages) await page.goto(path);
  expect(await context.cookies()).toEqual([]);
});
