import { Download as DownloadIcon, ExternalLink } from "lucide-react";
import { brand } from "@/config/brand";
import { formatBytes } from "@/lib/format";
import type { Download } from "@/lib/releases";
import { cn } from "@/lib/utils";

const buttonClass =
  "inline-flex h-12 items-center justify-center gap-2 rounded-lg bg-brand px-6 text-base font-semibold text-brand-foreground shadow-sm transition-colors hover:bg-brand/90 focus-visible:outline-none focus-visible:ring-3 focus-visible:ring-ring/60 focus-visible:ring-offset-2 focus-visible:ring-offset-background";

/**
 * "Download for Windows". With a release it links straight to the installer and shows
 * the version and size; without one (no release, private repo, API failure) it links
 * to the GitHub Releases page instead.
 */
export function DownloadButton({
  download,
  id = "download",
  className,
}: {
  download: Download | null;
  /** Unique per page, for the link's description. */
  id?: string;
  className?: string;
}) {
  if (!download) {
    return (
      <div className={cn("flex flex-col items-center gap-2 sm:items-start", className)}>
        <a href={brand.repo.releasesUrl} className={buttonClass} data-testid="download-fallback">
          <DownloadIcon aria-hidden="true" className="size-5" />
          Download for Windows
        </a>
        <p className="text-sm text-muted-foreground">
          Get the latest version from GitHub Releases. Windows 10 and 11.
        </p>
      </div>
    );
  }

  const { release, asset } = download;
  const size = formatBytes(asset.size);
  return (
    <div className={cn("flex flex-col items-center gap-2 sm:items-start", className)}>
      <a
        href={asset.url}
        className={buttonClass}
        data-testid="download-latest"
        aria-describedby={`${id}-details`}
      >
        <DownloadIcon aria-hidden="true" className="size-5" />
        Download for Windows
      </a>
      <p id={`${id}-details`} className="text-sm text-muted-foreground">
        Version {release.version}
        {release.prerelease ? " (beta)" : ""} · {size} · Windows 10 and 11
      </p>
      <p className="flex flex-wrap items-center gap-x-3 gap-y-1 text-sm">
        {release.portable ? (
          <a
            href={release.portable.url}
            className="text-brand underline-offset-4 hover:underline"
            data-testid="download-portable"
          >
            Portable zip ({formatBytes(release.portable.size)})
          </a>
        ) : null}
        <a
          href={release.url}
          className="inline-flex items-center gap-1 text-brand underline-offset-4 hover:underline"
        >
          Release notes
          <ExternalLink aria-hidden="true" className="size-3.5" />
        </a>
      </p>
    </div>
  );
}
