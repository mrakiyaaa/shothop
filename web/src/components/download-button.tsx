import { Download as DownloadIcon, ExternalLink } from "lucide-react";
import { brand } from "@/config/brand";
import { formatBytes } from "@/lib/format";
import type { Download } from "@/lib/releases";
import { cn } from "@/lib/utils";

const buttonClass =
  "inline-flex h-12 items-center justify-center gap-2 rounded-lg bg-brand px-6 text-base font-semibold text-brand-foreground shadow-sm transition-colors hover:bg-brand/90 focus-visible:outline-none focus-visible:ring-3 focus-visible:ring-ring/60 focus-visible:ring-offset-2 focus-visible:ring-offset-background";

/**
 * The stable download route always works; release metadata only adds version and size.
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
  const detailsId = `${id}-details`;
  return (
    <div className={cn("flex flex-col items-center gap-2 sm:items-start", className)}>
      <a
        href={brand.downloads.installerPath}
        className={buttonClass}
        data-testid={download ? "download-latest" : "download-fallback"}
        aria-describedby={download ? detailsId : undefined}
      >
        <DownloadIcon aria-hidden="true" className="size-5" />
        Download for Windows
      </a>
      {download ? (
        <p id={detailsId} className="text-sm text-muted-foreground">
          Version {download.release.version}
          {download.release.prerelease ? " (beta)" : ""} · {formatBytes(download.asset.size)} ·{" "}
          Windows 10 and 11
        </p>
      ) : (
        <p className="text-sm text-muted-foreground">Windows 10 and 11</p>
      )}
      <p className="flex flex-wrap items-center gap-x-3 gap-y-1 text-sm">
        <a
          href={brand.downloads.portablePath}
          className="text-brand underline-offset-4 hover:underline"
          data-testid="download-portable"
        >
          Portable zip
          {download?.release.portable ? ` (${formatBytes(download.release.portable.size)})` : ""}
        </a>
        <a
          href={brand.repo.releasesUrl}
          className="inline-flex items-center gap-1 text-brand underline-offset-4 hover:underline"
        >
          All releases
          <ExternalLink aria-hidden="true" className="size-3.5" />
        </a>
      </p>
    </div>
  );
}
