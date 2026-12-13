import { useEffect, useRef } from "react";
import {
  type ShellAction,
  errorMessage,
  onShellAction,
  onShellError,
  takeShellRequests,
} from "@/lib/api";

/**
 * Calls `onAction` when the tray asks for a screen, `onError` with tray
 * errors and `onReminder` for the Wireless debugging reminder: first with
 * what was asked before the window's page loaded, then as events arrive.
 */
export function useShellEvents(
  onAction: (action: ShellAction) => void,
  onError: (message: string) => void,
  onReminder: () => void = () => undefined,
) {
  // Keep the latest handlers without re-subscribing on every render.
  const handlers = useRef({ onAction, onError, onReminder });
  useEffect(() => {
    handlers.current = { onAction, onError, onReminder };
  });

  useEffect(() => {
    let active = true;
    const stops: (() => void)[] = [];
    const keep = (stop: () => void) => {
      if (active) stops.push(stop);
      else stop();
    };
    const failed = (e: unknown) => {
      if (active) handlers.current.onError(errorMessage(e));
    };
    const subscribed = Promise.all([
      onShellAction((action) => handlers.current.onAction(action)).then(keep),
      onShellError((message) => handlers.current.onError(message)).then(keep),
    ]);
    // Only once listening: the core then sends later requests as events.
    subscribed
      .then(() => (active ? takeShellRequests() : null))
      .then((pending) => {
        if (!active || !pending) return;
        if (pending.action) handlers.current.onAction(pending.action);
        if (pending.error) handlers.current.onError(pending.error);
        if (pending.wifiReminder) handlers.current.onReminder();
      })
      .catch(failed);
    return () => {
      active = false;
      stops.forEach((stop) => stop());
    };
  }, []);
}
