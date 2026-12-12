import { useCallback, useEffect, useState } from "react";
import {
  type UpdateStatus,
  checkForUpdates,
  dismissUpdate,
  downloadUpdate,
  errorMessage,
  getUpdateStatus,
  onUpdateStatus,
  openReleaseNotes,
  restartToUpdate,
  skipUpdate,
} from "@/lib/api";

export interface UpdatesState {
  /** Null until the first status arrives. */
  status: UpdateStatus | null;
  /** A failed request, in plain English (update errors come in `status`). */
  error: string | null;
  check: () => Promise<void>;
  /** "Update now" / "Try again". */
  download: () => Promise<void>;
  /** "Restart now". */
  restart: () => Promise<void>;
  /** "Later". */
  later: () => Promise<void>;
  /** "Skip this version". */
  skip: () => Promise<void>;
  /** Opens the release page. */
  openPage: (version: string) => Promise<void>;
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
  const download = useCallback(() => run(downloadUpdate), [run]);
  const restart = useCallback(() => run(restartToUpdate), [run]);
  const later = useCallback(() => run(dismissUpdate), [run]);
  const skip = useCallback(() => run(skipUpdate), [run]);
  const openPage = useCallback((version: string) => run(() => openReleaseNotes(version)), [run]);

  return { status, error, check, download, restart, later, skip, openPage };
}
