import { useCallback, useState } from "react";
import { errorMessage, exportLogs } from "@/lib/api";

export interface LogExportState {
  busy: boolean;
  /** Where the last zip was saved. */
  savedTo: string | null;
  error: string | null;
  run: () => Promise<void>;
}

/** Runs `export_logs` and keeps its result for the Settings screen. */
export function useLogExport(): LogExportState {
  const [busy, setBusy] = useState(false);
  const [savedTo, setSavedTo] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const run = useCallback(async () => {
    setBusy(true);
    setError(null);
    try {
      const path = await exportLogs();
      if (path !== null) setSavedTo(path);
    } catch (e: unknown) {
      setError(errorMessage(e));
    } finally {
      setBusy(false);
    }
  }, []);

  return { busy, savedTo, error, run };
}
