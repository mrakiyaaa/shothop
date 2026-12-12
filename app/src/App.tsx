import { useEffect, useState } from "react";
import { DevicePicker } from "@/components/DevicePicker";
import { ScreenshotPanel } from "@/components/ScreenshotPanel";
import { StatusCard } from "@/components/StatusCard";
import { useDeviceStatus } from "@/hooks/useDeviceStatus";
import { usePipelineStatus } from "@/hooks/usePipelineStatus";
import { type AdbVersion, errorMessage, getAdbVersion } from "@/lib/api";

type AdbState =
  { kind: "loading" } | { kind: "ready"; version: AdbVersion } | { kind: "error"; message: string };

function formatVersion(v: AdbVersion): string {
  return v.platformTools ? `${v.adb} (Platform-Tools ${v.platformTools})` : v.adb;
}

function App() {
  const [adb, setAdb] = useState<AdbState>({ kind: "loading" });
  const { status, error, select } = useDeviceStatus();
  const pipeline = usePipelineStatus();

  useEffect(() => {
    let active = true;
    getAdbVersion()
      .then((version) => {
        if (active) setAdb({ kind: "ready", version });
      })
      .catch((e: unknown) => {
        if (active) setAdb({ kind: "error", message: errorMessage(e) });
      });
    return () => {
      active = false;
    };
  }, []);

  const devices = status?.devices ?? [];

  return (
    <main className="flex min-h-screen flex-col gap-4 p-4">
      <header>
        <h1 className="text-2xl font-semibold">ShotHop</h1>
        <p className="text-sm text-muted-foreground">
          Take a screenshot on your phone. Paste it on your PC.
        </p>
      </header>

      <StatusCard status={status} />

      {devices.length > 1 && (
        <DevicePicker
          devices={devices}
          activeSerial={status?.active?.serial ?? null}
          onSelect={(serial) => void select(serial)}
        />
      )}

      <ScreenshotPanel
        status={pipeline.status}
        onPauseChange={(paused) => void pipeline.setPaused(paused)}
      />

      {error && (
        <p role="alert" className="text-sm text-destructive">
          {error}
        </p>
      )}

      {pipeline.error && (
        <p role="alert" className="text-sm text-destructive" data-testid="pipeline-command-error">
          {pipeline.error}
        </p>
      )}

      <footer className="mt-auto text-xs text-muted-foreground">
        {adb.kind === "loading" && "Checking the bundled adb..."}
        {adb.kind === "ready" && (
          <>
            Bundled adb <span data-testid="adb-version">{formatVersion(adb.version)}</span>
          </>
        )}
        {adb.kind === "error" && <span>Could not run adb: {adb.message}</span>}
      </footer>
    </main>
  );
}

export default App;
