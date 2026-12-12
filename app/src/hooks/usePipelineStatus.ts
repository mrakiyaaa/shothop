import { useCallback, useEffect, useState } from "react";
import {
  type PipelineStatus,
  errorMessage,
  getPipelineStatus,
  onPipelineStatus,
  setPaused as setPausedCommand,
} from "@/lib/api";

export interface PipelineStatusState {
  /** Null until the first status arrives. */
  status: PipelineStatus | null;
  /** The last failed request, in plain English. */
  error: string | null;
  /** Pauses or resumes copying screenshots. */
  setPaused: (paused: boolean) => Promise<void>;
}

/** Follows the core's `pipeline-status` event, starting from `get_pipeline_status`. */
export function usePipelineStatus(): PipelineStatusState {
  const [status, setStatus] = useState<PipelineStatus | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    let gotEvent = false;
    let unlisten: (() => void) | undefined;

    onPipelineStatus((next) => {
      gotEvent = true;
      if (!active) return;
      setStatus(next);
      setError(null);
    })
      .then((stop) => {
        if (active) unlisten = stop;
        else stop();
      })
      .catch((e: unknown) => {
        if (active) setError(errorMessage(e));
      });

    getPipelineStatus()
      .then((current) => {
        // An event that already arrived is at least as new as this reply.
        if (active && !gotEvent) setStatus(current);
      })
      .catch((e: unknown) => {
        if (active) setError(errorMessage(e));
      });

    return () => {
      active = false;
      unlisten?.();
    };
  }, []);

  const setPaused = useCallback(async (paused: boolean) => {
    try {
      setStatus(await setPausedCommand(paused));
      setError(null);
    } catch (e: unknown) {
      setError(errorMessage(e));
    }
  }, []);

  return { status, error, setPaused };
}
