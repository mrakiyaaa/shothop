import { useCallback, useEffect, useState } from "react";
import { onWifiReminder } from "@/lib/api";

export interface WifiReminderState {
  /** The reminder is showing. */
  visible: boolean;
  /** Shows it (asked for before the window's page loaded). */
  show: () => void;
  dismiss: () => void;
}

/** Shows the Wireless debugging reminder when the core sends `wifi-reminder`. */
export function useWifiReminder(): WifiReminderState {
  const [visible, setVisible] = useState(false);

  useEffect(() => {
    let active = true;
    let stop: (() => void) | null = null;
    onWifiReminder(() => setVisible(true))
      .then((unlisten) => {
        if (active) stop = unlisten;
        else unlisten();
      })
      .catch(() => undefined);
    return () => {
      active = false;
      stop?.();
    };
  }, []);

  const show = useCallback(() => setVisible(true), []);
  const dismiss = useCallback(() => setVisible(false), []);
  return { visible, show, dismiss };
}
