import { useCallback, useEffect, useState } from "react";
import {
  type IphoneStatus,
  errorMessage,
  getIphoneStatus,
  onIphoneStatus,
  resetIphonePairing,
} from "@/lib/api";

export interface IphoneStatusState {
  /** Null until the first status arrives. */
  status: IphoneStatus | null;
  /** The last failed request, in plain English. */
  error: string | null;
  /** A reset is running. */
  resetting: boolean;
  /** Makes a new pairing token. Resolves to true when it worked. */
  reset: () => Promise<boolean>;
}

/** Follows the core's `iphone-status` event, starting from `get_iphone_status`. */
export function useIphoneStatus(): IphoneStatusState {
  const [status, setStatus] = useState<IphoneStatus | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [resetting, setResetting] = useState(false);

  useEffect(() => {
    let active = true;
    let gotEvent = false;
    let unlisten: (() => void) | undefined;

    onIphoneStatus((next) => {
      gotEvent = true;
      if (active) setStatus(next);
    })
      .then((stop) => {
        if (active) unlisten = stop;
        else stop();
      })
      .catch((e: unknown) => {
        if (active) setError(errorMessage(e));
      });

    getIphoneStatus()
      .then((current) => {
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

  const reset = useCallback(async () => {
    setResetting(true);
    setError(null);
    try {
      setStatus(await resetIphonePairing());
      return true;
    } catch (e: unknown) {
      setError(errorMessage(e));
      return false;
    } finally {
      setResetting(false);
    }
  }, []);

  return { status, error, resetting, reset };
}
