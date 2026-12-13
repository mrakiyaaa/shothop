// Name, links and colours for the whole site, in one place.
// The colours match the desktop app: the neutral shadcn/ui theme in
// app/src/index.css plus the blue of the app icon (app/src-tauri/icons/icon.svg).

export const brand = {
  name: "ShotHop",
  promise: "Take a screenshot on your phone. Paste it on your PC.",
  description:
    "ShotHop is a free, open-source Windows tray app that copies every new Android screenshot to the Windows clipboard over USB or Wi-Fi, ready for Ctrl+V.",
  author: {
    name: "Akila Lakshitha",
    url: "https://github.com/mrakiyaaa",
  },
  repo: {
    owner: "mrakiyaaa",
    name: "shothop",
    url: "https://github.com/mrakiyaaa/shothop",
    releasesUrl: "https://github.com/mrakiyaaa/shothop/releases",
    issuesUrl: "https://github.com/mrakiyaaa/shothop/issues",
    licenseUrl: "https://github.com/mrakiyaaa/shothop/blob/master/LICENSE",
  },
  downloads: {
    installerPath: "/download",
    portablePath: "/download/portable",
    installerAsset: "ShotHop_x64-setup.exe",
    portableAsset: "ShotHop_x64-portable.zip",
  },
  colors: {
    // App icon gradient.
    iconFrom: "#4C6EF5",
    iconTo: "#1971C2",
    // Accent for links and the download button: AA contrast on the light and dark backgrounds.
    accentLight: "#1864AB",
    accentDark: "#74C0FC",
    // Text on the accent colour.
    onAccentLight: "#FFFFFF",
    onAccentDark: "#0B1D2E",
    // Neutral backgrounds (the app's --background in light and dark).
    backgroundLight: "#FFFFFF",
    backgroundDark: "#0A0A0A",
  },
} as const;

export function stableReleaseAssetUrl(assetName: string): string {
  return `https://github.com/${brand.repo.owner}/${brand.repo.name}/releases/latest/download/${assetName}`;
}

/** The site's public address, for canonical links, the sitemap and Open Graph. */
export function siteUrl(): URL {
  const explicit = process.env.SITE_URL;
  if (explicit) return new URL(explicit);
  const vercel = process.env.VERCEL_PROJECT_PRODUCTION_URL;
  if (vercel) return new URL(`https://${vercel}`);
  return new URL("http://localhost:3000");
}
