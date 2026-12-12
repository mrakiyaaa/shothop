import { readFileSync } from "node:fs";
import path from "node:path";
import { afterEach, describe, expect, it, vi } from "vitest";
import { siteUrl } from "./brand";

const root = path.resolve(import.meta.dirname, "../../..");

describe("brand", () => {
  it("uses the desktop app's icon as the favicon", () => {
    const app = readFileSync(path.join(root, "app/src-tauri/icons/icon.svg"), "utf8");
    const web = readFileSync(path.join(root, "web/src/app/icon.svg"), "utf8");
    expect(web.replace(/\r\n/g, "\n")).toBe(app.replace(/\r\n/g, "\n"));
  });
});

describe("siteUrl", () => {
  afterEach(() => {
    vi.unstubAllEnvs();
  });

  it("prefers SITE_URL, then Vercel's production domain, then localhost", () => {
    vi.stubEnv("SITE_URL", "https://shothop.example");
    vi.stubEnv("VERCEL_PROJECT_PRODUCTION_URL", "shothop.vercel.app");
    expect(siteUrl().origin).toBe("https://shothop.example");
    vi.stubEnv("SITE_URL", "");
    expect(siteUrl().origin).toBe("https://shothop.vercel.app");
    vi.stubEnv("VERCEL_PROJECT_PRODUCTION_URL", "");
    expect(siteUrl().origin).toBe("http://localhost:3000");
  });
});
