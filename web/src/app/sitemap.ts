import type { MetadataRoute } from "next";
import { siteUrl } from "@/config/brand";
import { pages } from "@/lib/pages";

export default function sitemap(): MetadataRoute.Sitemap {
  const base = siteUrl();
  return pages.map((path) => ({
    url: new URL(path, base).toString(),
    changeFrequency: path === "/changelog" ? "weekly" : "monthly",
    priority: path === "/" ? 1 : 0.7,
  }));
}
