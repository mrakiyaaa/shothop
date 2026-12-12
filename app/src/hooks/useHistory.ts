import { useCallback, useEffect, useState } from "react";
import {
  type ScreenshotCopied,
  copyAgain as copyAgainCommand,
  errorMessage,
  getHistory,
  onScreenshotCopied,
  showInFolder as showInFolderCommand,
} from "@/lib/api";

/** How many recent screenshots the window shows (mirrors `HISTORY_LIMIT`). */
export const HISTORY_LIMIT = 20;

export interface HistoryState {
  /** Newest first. */
  items: ScreenshotCopied[];
  /** What the last action did, for a polite announcement. */
  notice: string | null;
  /** The last failed action, in plain English. */
  error: string | null;
  copyAgain: (item: ScreenshotCopied) => Promise<void>;
  showInFolder: (item: ScreenshotCopied) => Promise<void>;
}

/** Adds `item` to the front of `items`, without duplicates, keeping at most 20. */
export function addToHistory(items: ScreenshotCopied[], item: ScreenshotCopied) {
  return [item, ...items.filter((i) => i.id !== item.id)].slice(0, HISTORY_LIMIT);
}

/** The last 20 screenshots: `get_history`, then every `screenshot-copied` event. */
export function useHistory(): HistoryState {
  const [items, setItems] = useState<ScreenshotCopied[]>([]);
  const [notice, setNotice] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    let unlisten: (() => void) | undefined;
    const arrived: ScreenshotCopied[] = [];

    onScreenshotCopied((copied) => {
      arrived.push(copied);
      if (active) setItems((current) => addToHistory(current, copied));
    })
      .then((stop) => {
        if (active) unlisten = stop;
        else stop();
      })
      .catch((e: unknown) => {
        if (active) setError(errorMessage(e));
      });

    getHistory()
      .then((history) => {
        if (!active) return;
        // Events that arrived while waiting are newer than (or in) the reply.
        setItems(arrived.reduceRight(addToHistory, history.slice(0, HISTORY_LIMIT)));
      })
      .catch((e: unknown) => {
        if (active) setError(errorMessage(e));
      });

    return () => {
      active = false;
      unlisten?.();
    };
  }, []);

  const copyAgain = useCallback(async (item: ScreenshotCopied) => {
    try {
      await copyAgainCommand(item.id);
      setError(null);
      setNotice(`Copied ${item.file} again. Press Ctrl+V to paste.`);
    } catch (e: unknown) {
      setNotice(null);
      setError(errorMessage(e));
    }
  }, []);

  const showInFolder = useCallback(async (item: ScreenshotCopied) => {
    try {
      await showInFolderCommand(item.id);
      setError(null);
    } catch (e: unknown) {
      setError(errorMessage(e));
    }
  }, []);

  return { items, notice, error, copyAgain, showInFolder };
}
