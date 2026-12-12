import type { Metadata, Viewport } from "next";
import { SiteFooter } from "@/components/site-footer";
import { SiteHeader } from "@/components/site-header";
import { brand, siteUrl } from "@/config/brand";
import "./globals.css";

const { colors } = brand;

// Brand colours from src/config/brand.ts as CSS variables (light and dark).
const brandCss =
  `:root{--brand:${colors.accentLight};--brand-foreground:${colors.onAccentLight}}` +
  `@media (prefers-color-scheme: dark){:root{--brand:${colors.accentDark};--brand-foreground:${colors.onAccentDark}}}`;

export const metadata: Metadata = {
  metadataBase: siteUrl(),
  title: {
    default: `${brand.name}: phone screenshots on your PC clipboard`,
    template: `%s · ${brand.name}`,
  },
  description: brand.description,
  applicationName: brand.name,
  authors: [{ name: brand.author.name, url: brand.author.url }],
  creator: brand.author.name,
  keywords: [
    "Android screenshot to PC",
    "screenshot clipboard",
    "Windows tray app",
    "adb",
    "USB",
    "Wi-Fi",
    "open source",
  ],
  alternates: { canonical: "/" },
  openGraph: {
    type: "website",
    siteName: brand.name,
    title: brand.name,
    description: brand.promise,
    url: "/",
    locale: "en_GB",
  },
  twitter: {
    card: "summary_large_image",
    title: brand.name,
    description: brand.promise,
  },
};

export const viewport: Viewport = {
  colorScheme: "light dark",
  themeColor: [
    { media: "(prefers-color-scheme: light)", color: colors.backgroundLight },
    { media: "(prefers-color-scheme: dark)", color: colors.backgroundDark },
  ],
};

export default function RootLayout({ children }: LayoutProps<"/">) {
  return (
    <html lang="en" className="h-full antialiased">
      <head>
        <style>{brandCss}</style>
      </head>
      <body className="flex min-h-full flex-col">
        <a
          href="#main"
          className="sr-only focus:not-sr-only focus:absolute focus:top-2 focus:left-2 focus:z-50 focus:rounded-md focus:bg-background focus:px-4 focus:py-2 focus:ring-3 focus:ring-ring"
        >
          Skip to content
        </a>
        <SiteHeader />
        <main id="main" className="flex-1">
          {children}
        </main>
        <SiteFooter />
      </body>
    </html>
  );
}
