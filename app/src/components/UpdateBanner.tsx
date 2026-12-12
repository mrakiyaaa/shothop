import { Download } from "lucide-react";
import { Button } from "@/components/ui/button";
import type { UpdateStatus } from "@/lib/api";
import { showUpdateBanner } from "@/lib/updates";

interface UpdateBannerProps {
  status: UpdateStatus | null;
  onInstall: () => void;
  onLater: () => void;
  onNotes: (version: string) => void;
}

/** Offers a newer ShotHop (FR-21). Nothing is installed until the user agrees. */
export function UpdateBanner({ status, onInstall, onLater, onNotes }: UpdateBannerProps) {
  if (!status || !showUpdateBanner(status)) return null;
  return (
    <section
      role="status"
      aria-labelledby="update-banner-title"
      data-testid="update-banner"
      className="space-y-2 rounded-xl border border-sky-500/50 bg-sky-500/10 p-3"
    >
      <UpdateDetails
        status={status}
        titleId="update-banner-title"
        onInstall={onInstall}
        onLater={onLater}
        onNotes={onNotes}
      />
    </section>
  );
}

interface UpdateDetailsProps {
  status: UpdateStatus;
  titleId?: string;
  onInstall: () => void;
  onLater?: () => void;
  onNotes: (version: string) => void;
}

/** The update offer or progress, shared by the banner and Settings. */
export function UpdateDetails({
  status,
  titleId,
  onInstall,
  onLater,
  onNotes,
}: UpdateDetailsProps) {
  if (status.state === "available") {
    const { version } = status.update;
    return (
      <>
        <h2 id={titleId} className="flex items-center gap-2 text-sm font-semibold">
          <Download aria-hidden className="size-4 shrink-0" />
          ShotHop {version} is available
        </h2>
        <p className="text-sm">
          You have {status.currentVersion}. Installing closes ShotHop for a moment and opens the new
          version. Your settings and saved phones stay.
        </p>
        <div className="flex flex-wrap gap-2">
          <Button size="sm" onClick={onInstall}>
            Install and restart
          </Button>
          <Button variant="outline" size="sm" onClick={() => onNotes(version)}>
            What's new
          </Button>
          {onLater && (
            <Button variant="ghost" size="sm" onClick={onLater}>
              Later
            </Button>
          )}
        </div>
      </>
    );
  }
  if (status.state === "downloading") {
    const { version } = status.update;
    return (
      <>
        <h2 id={titleId} className="text-sm font-semibold">
          Downloading ShotHop {version}...
        </h2>
        <progress
          className="h-2 w-full accent-sky-600"
          max={100}
          value={status.percent ?? undefined}
          aria-label={`Downloading ShotHop ${version}`}
        />
      </>
    );
  }
  if (status.state === "installing") {
    return (
      <h2 id={titleId} className="text-sm font-semibold">
        Installing ShotHop {status.update.version}. ShotHop will reopen in a moment.
      </h2>
    );
  }
  return null;
}
