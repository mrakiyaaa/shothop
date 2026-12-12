import { useCallback, useEffect, useState } from "react";
import { type WifiStatus, errorMessage, getWifiStatus, onWifiStatus } from "@/lib/api";

export interface WifiStatusState {
  /** Null until the first status arrives. */
  status: WifiStatus | null;
  /** The last failed request, in plain English. */
  error: string | null;
  /** Clears `error`. */
  clearError: () => void;
  /**
   * Runs a Wi-Fi command. A failure is kept in `error` and resolves to
   * null; a status the command returns replaces the current one.
   */
  run: <T>(command: () => Promise<T>) => Promise<T | null>;
}

function isWifiStatus(value: unknown): value is WifiStatus {
  return (
    typeof value === "object" &&
    value !== null &&
    "savedPhones" in value &&
    "pairing" in value &&
    "mode" in value
  );
}

/** Follows the core's `wifi-status` event, starting from `get_wifi_status`. */
export function useWifiStatus(): WifiStatusState {
  const [status, setStatus] = useState<WifiStatus | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    let gotEvent = false;
    let unlisten: (() => void) | undefined;

    onWifiStatus((next) => {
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

    getWifiStatus()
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

  const run = useCallback(async <T>(command: () => Promise<T>): Promise<T | null> => {
    try {
      setError(null);
      const result = await command();
      if (isWifiStatus(result)) setStatus(result);
      return result;
    } catch (e: unknown) {
      setError(errorMessage(e));
      return null;
    }
  }, []);

  const clearError = useCallback(() => setError(null), []);

  return { status, error, clearError, run };
}
