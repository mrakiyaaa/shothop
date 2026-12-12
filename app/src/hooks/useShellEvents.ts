import { useEffect, useRef } from "react";
import { type ShellAction, errorMessage, onShellAction, onShellError } from "@/lib/api";

/** Calls `onAction` when the tray asks for a screen and `onError` with tray errors. */
export function useShellEvents(
  onAction: (action: ShellAction) => void,
  onError: (message: string) => void,
) {
  // Keep the latest handlers without re-subscribing on every render.
  const handlers = useRef({ onAction, onError });
  useEffect(() => {
    handlers.current = { onAction, onError };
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
    onShellAction((action) => handlers.current.onAction(action))
      .then(keep)
      .catch(failed);
    onShellError((message) => handlers.current.onError(message))
      .then(keep)
      .catch(failed);
    return () => {
      active = false;
      stops.forEach((stop) => stop());
    };
  }, []);
}
