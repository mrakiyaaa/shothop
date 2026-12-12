import { Image as ImageIcon, Pause, Play } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import type { PipelineStatus } from "@/lib/api";
import { formatTime } from "@/lib/format";

interface ScreenshotPanelProps {
  status: PipelineStatus | null;
  onPauseChange: (paused: boolean) => void;
}

/** The last screenshot copied to the clipboard, and the Pause toggle. */
export function ScreenshotPanel({ status, onPauseChange }: ScreenshotPanelProps) {
  const paused = status?.paused ?? false;
  const last = status?.lastCopied ?? null;

  return (
    <Card data-testid="screenshot-panel" data-paused={paused}>
      <CardContent className="space-y-3">
        <div className="flex items-start gap-3">
          <ImageIcon aria-hidden className="mt-0.5 size-8 shrink-0 text-muted-foreground" />
          <div className="min-w-0 flex-1 space-y-0.5">
            <p className="text-xs text-muted-foreground">Last copied</p>
            <p
              className="truncate text-sm font-medium"
              data-testid="last-copied"
              title={last?.file}
            >
              {last ? last.file : "Nothing yet"}
            </p>
            <p className="text-xs text-muted-foreground" data-testid="last-copied-detail">
              {last
                ? `${formatTime(last.time)} from ${last.device}. Press Ctrl+V to paste.`
                : "New screenshots on your phone are copied here automatically."}
            </p>
          </div>
          <Button
            variant={paused ? "default" : "outline"}
            size="sm"
            disabled={status === null}
            onClick={() => onPauseChange(!paused)}
          >
            {paused ? (
              <Play aria-hidden data-icon="inline-start" />
            ) : (
              <Pause aria-hidden data-icon="inline-start" />
            )}
            {paused ? "Resume" : "Pause"}
          </Button>
        </div>
        {paused && (
          <p role="status" className="text-sm text-muted-foreground" data-testid="paused-note">
            Paused. Screenshots you take now won&apos;t be copied.
          </p>
        )}
        {status?.lastError && (
          <p role="alert" className="text-sm text-destructive" data-testid="pipeline-error">
            {status.lastError}
          </p>
        )}
      </CardContent>
    </Card>
  );
}
