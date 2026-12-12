import { CircleAlert, Download, RotateCw, TriangleAlert } from "lucide-react";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import type { UpdateInfo, UpdateStatus } from "@/lib/api";
import { showUpdateBanner } from "@/lib/updates";

/** What the user can do with an update. */
export interface UpdateActions {
  /** "Update now", and "Try again" after a failed download. */
  onUpdate: () => void;
  /** "Restart now", once the update is downloaded. */
  onRestart: () => void;
  /** "Later" (the banner only). */
  onLater?: () => void;
  /** "Skip this version" (in What's new). */
  onSkip: () => void;
  /** Opens the release page (notes and a manual download). */
  onOpenPage: (version: string) => void;
}

interface UpdateBannerProps extends UpdateActions {
  status: UpdateStatus | null;
}

/**
 * The update banner at the top of the main window (FR-21): offers a newer
 * ShotHop, shows the download, and waits for "Restart now". Nothing is
 * downloaded or installed until the user clicks.
 */
export function UpdateBanner({ status, ...actions }: UpdateBannerProps) {
  if (!status || !showUpdateBanner(status)) return null;
  const failed = status.state === "failed";
  return (
    <section
      role="region"
      aria-labelledby="update-banner-title"
      data-testid="update-banner"
      data-state={status.state}
      className={
        failed
          ? "space-y-2 rounded-xl border border-destructive/50 bg-destructive/10 p-3"
          : "space-y-2 rounded-xl border border-sky-500/50 bg-sky-500/10 p-3"
      }
    >
      <UpdateDetails status={status} titleId="update-banner-title" {...actions} />
    </section>
  );
}

interface UpdateDetailsProps extends UpdateActions {
  status: UpdateStatus;
  titleId?: string;
}

/** The update offer, progress, restart and errors: shared by the banner and Settings. */
export function UpdateDetails({
  status,
  titleId,
  onUpdate,
  onRestart,
  onLater,
  onSkip,
  onOpenPage,
}: UpdateDetailsProps) {
  const [notesOpen, setNotesOpen] = useState(false);

  if (status.state === "available") {
    const { update } = status;
    return (
      <>
        <h2 id={titleId} className="flex items-center gap-2 text-sm font-semibold">
          <Download aria-hidden className="size-4 shrink-0" />
          ShotHop {update.version} is available
        </h2>
        {update.critical ? (
          <p className="flex gap-2 text-sm" data-testid="update-critical">
            <TriangleAlert aria-hidden className="mt-0.5 size-4 shrink-0 text-amber-600" />
            <span>
              <strong>Important update:</strong> {update.critical}
            </span>
          </p>
        ) : (
          <p className="text-sm">
            You have {status.currentVersion}. Your settings and saved phones stay.
          </p>
        )}
        <div className="flex flex-wrap gap-2">
          <Button size="sm" onClick={onUpdate}>
            Update now
          </Button>
          <Button variant="outline" size="sm" onClick={() => setNotesOpen(true)}>
            What's new
          </Button>
          {onLater && !update.critical && (
            <Button variant="ghost" size="sm" onClick={onLater}>
              Later
            </Button>
          )}
        </div>
        <WhatsNewDialog
          update={update}
          open={notesOpen}
          onOpenChange={setNotesOpen}
          onSkip={() => {
            setNotesOpen(false);
            onSkip();
          }}
          onOpenPage={onOpenPage}
        />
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
        <div className="flex items-center gap-2">
          <progress
            className="h-2 w-full accent-sky-600"
            max={100}
            value={status.percent ?? undefined}
            aria-label={`Downloading ShotHop ${version}`}
          />
          {status.percent !== null && (
            <span className="w-10 text-right text-xs tabular-nums" aria-hidden>
              {status.percent}%
            </span>
          )}
        </div>
      </>
    );
  }
  if (status.state === "ready") {
    return (
      <>
        <h2 id={titleId} className="flex items-center gap-2 text-sm font-semibold">
          <RotateCw aria-hidden className="size-4 shrink-0" />
          Restart to finish updating
        </h2>
        <p className="text-sm">
          ShotHop {status.update.version} is downloaded and its signature checked. ShotHop closes
          for a few seconds and opens the new version.
        </p>
        <div className="flex flex-wrap gap-2">
          <Button size="sm" onClick={onRestart}>
            Restart now
          </Button>
        </div>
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
  if (status.state === "failed") {
    const { version } = status.update;
    return (
      <>
        <h2 id={titleId} className="flex items-center gap-2 text-sm font-semibold">
          <CircleAlert aria-hidden className="size-4 shrink-0 text-destructive" />
          ShotHop {version} couldn't be installed
        </h2>
        <p role="alert" className="text-sm" data-testid="update-failed">
          {status.message}
        </p>
        <div className="flex flex-wrap items-center gap-2">
          <Button size="sm" onClick={onUpdate}>
            Try again
          </Button>
          <Button variant="link" size="sm" onClick={() => onOpenPage(version)}>
            Download it from the release page
          </Button>
        </div>
      </>
    );
  }
  return null;
}

interface WhatsNewDialogProps {
  update: UpdateInfo;
  open: boolean;
  onOpenChange: (open: boolean) => void;
  onSkip: () => void;
  onOpenPage: (version: string) => void;
}

/** The release notes from `latest.json`, with Skip this version. */
function WhatsNewDialog({ update, open, onOpenChange, onSkip, onOpenPage }: WhatsNewDialogProps) {
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent data-testid="whats-new" showCloseButton={false}>
        <DialogHeader>
          <DialogTitle>What's new in ShotHop {update.version}</DialogTitle>
          <DialogDescription>From the release notes on GitHub.</DialogDescription>
        </DialogHeader>
        {update.notes ? (
          <pre
            className="max-h-64 overflow-y-auto rounded-md bg-muted p-2 font-sans text-sm whitespace-pre-wrap"
            data-testid="release-notes"
            tabIndex={0}
          >
            {update.notes}
          </pre>
        ) : (
          <p className="text-sm text-muted-foreground">This release has no notes.</p>
        )}
        <DialogFooter className="flex-row flex-wrap justify-end gap-2">
          <Button variant="outline" size="sm" onClick={() => onOpenPage(update.version)}>
            Release page
          </Button>
          {!update.critical && (
            <Button variant="ghost" size="sm" onClick={onSkip}>
              Skip this version
            </Button>
          )}
          <Button size="sm" onClick={() => onOpenChange(false)}>
            Close
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
