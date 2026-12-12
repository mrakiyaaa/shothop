import { useCallback, useEffect, useState } from "react";
import {
  type DeviceStatus,
  errorMessage,
  getStatus,
  onDeviceStatus,
  selectDevice,
} from "@/lib/api";

export interface DeviceStatusState {
  /** Null until the first status arrives. */
  status: DeviceStatus | null;
  /** The last failed request, in plain English. */
  error: string | null;
  /** Makes another phone the active one. */
  select: (serial: string) => Promise<void>;
}

/** Follows the core's `device-status` event, starting from `get_status`. */
export function useDeviceStatus(): DeviceStatusState {
  const [status, setStatus] = useState<DeviceStatus | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    let gotEvent = false;
    let unlisten: (() => void) | undefined;

    onDeviceStatus((next) => {
      gotEvent = true;
      if (!active) return;
      setStatus(next);
      // A newer status supersedes an earlier failed selection.
      setError(null);
    })
      .then((stop) => {
        if (active) unlisten = stop;
        else stop();
      })
      .catch((e: unknown) => {
        if (active) setError(errorMessage(e));
      });

    getStatus()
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

  const select = useCallback(async (serial: string) => {
    try {
      setStatus(await selectDevice(serial));
      setError(null);
    } catch (e: unknown) {
      setError(errorMessage(e));
    }
  }, []);

  return { status, error, select };
}
