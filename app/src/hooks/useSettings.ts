import { useCallback, useEffect, useState } from "react";
import {
  type AppSettings,
  type SettingsView,
  chooseSaveFolder,
  errorMessage,
  getSettings,
  updateSettings,
} from "@/lib/api";

export interface SettingsState {
  /** Null until the settings are loaded. */
  view: SettingsView | null;
  /** The last failed request, in plain English. */
  error: string | null;
  /** A save is in progress. */
  saving: boolean;
  /** Saves new settings. Resolves to true if they were saved. */
  save: (settings: AppSettings) => Promise<boolean>;
  /** Asks for a save folder and saves it if the user picked one. */
  chooseFolder: () => Promise<void>;
}

/** Loads the settings with `get_settings` and saves changes with `update_settings`. */
export function useSettings(): SettingsState {
  const [view, setView] = useState<SettingsView | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    let active = true;
    getSettings()
      .then((v) => {
        if (active) setView(v);
      })
      .catch((e: unknown) => {
        if (active) setError(errorMessage(e));
      });
    return () => {
      active = false;
    };
  }, []);

  const save = useCallback(async (settings: AppSettings) => {
    setSaving(true);
    try {
      setView(await updateSettings(settings));
      setError(null);
      return true;
    } catch (e: unknown) {
      setError(errorMessage(e));
      return false;
    } finally {
      setSaving(false);
    }
  }, []);

  const chooseFolder = useCallback(async () => {
    if (!view) return;
    try {
      const folder = await chooseSaveFolder();
      if (folder !== null) await save({ ...view.settings, saveFolder: folder, keepCopies: true });
    } catch (e: unknown) {
      setError(errorMessage(e));
    }
  }, [save, view]);

  return { view, error, saving, save, chooseFolder };
}
