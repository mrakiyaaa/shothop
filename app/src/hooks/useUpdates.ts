import { useCallback, useEffect, useState } from "react";
import {
  type UpdateStatus,
  checkForUpdates,
  dismissUpdate,
  errorMessage,
  getUpdateStatus,
  installUpdate,
  onUpdateStatus,
  openReleaseNotes,
} from "@/lib/api";

export interface UpdatesState {
  /** Null until the first status arrives. */
  status: UpdateStatus | null;
  /** A failed request, in plain English (update errors come in `status`). */
  error: string | null;
  check: () => Promise<void>;
  install: () => Promise<void>;
  dismiss: () => Promise<void>;
  openNotes: (version: string) => Promise<void>;
}

/** Follows the core's `update-status` event, starting from `get_update_status`. */
export function useUpdates(): UpdatesState {
  const [status, setStatus] = useState<UpdateStatus | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    let gotEvent = false;
    let unlisten: (() => void) | undefined;
    onUpdateStatus((next) => {
      gotEvent = true;
      if (active) setStatus(next);
    })
      .then((stop) => {
        if (active) unlisten = stop;
        else stop();
      })
      .catch(() => undefined);
    getUpdateStatus()
      .then((first) => {
        // An event that arrived meanwhile is newer.
        if (active && !gotEvent) setStatus(first);
      })
      .catch(() => undefined);
    return () => {
      active = false;
      unlisten?.();
    };
  }, []);

  const run = useCallback(async (command: () => Promise<UpdateStatus | void>) => {
    setError(null);
    try {
      const next = await command();
      if (next) setStatus(next);
    } catch (e: unknown) {
      setError(errorMessage(e));
    }
  }, []);

  const check = useCallback(() => run(checkForUpdates), [run]);
  const install = useCallback(() => run(installUpdate), [run]);
  const dismiss = useCallback(() => run(dismissUpdate), [run]);
  const openNotes = useCallback((version: string) => run(() => openReleaseNotes(version)), [run]);

  return { status, error, check, install, dismiss, openNotes };
}
