import { Settings } from "lucide-react";
import { useEffect, useState } from "react";
import { ConnectionButton } from "@/components/ConnectionButton";
import { connectionAction } from "@/lib/connection";
import { DevicePicker } from "@/components/DevicePicker";
import { PairDialog } from "@/components/PairDialog";
import { ScreenshotGrid } from "@/components/ScreenshotGrid";
import { ScreenshotPanel } from "@/components/ScreenshotPanel";
import { SettingsScreen } from "@/components/SettingsScreen";
import { StatusCard } from "@/components/StatusCard";
import { WifiPanel } from "@/components/WifiPanel";
import { Button } from "@/components/ui/button";
import { useDeviceStatus } from "@/hooks/useDeviceStatus";
import { useHistory } from "@/hooks/useHistory";
import { usePipelineStatus } from "@/hooks/usePipelineStatus";
import { useSettings } from "@/hooks/useSettings";
import { useShellEvents } from "@/hooks/useShellEvents";
import { useWifiStatus } from "@/hooks/useWifiStatus";
import {
  type AdbVersion,
  type ConnectionMode,
  connectSavedPhone,
  errorMessage,
  forgetPhone,
  getAdbVersion,
  setConnectionMode,
} from "@/lib/api";

type AdbState =
  { kind: "loading" } | { kind: "ready"; version: AdbVersion } | { kind: "error"; message: string };

function formatVersion(v: AdbVersion): string {
  return v.platformTools ? `${v.adb} (Platform-Tools ${v.platformTools})` : v.adb;
}

function App() {
  const [adb, setAdb] = useState<AdbState>({ kind: "loading" });
  const { status, error, select } = useDeviceStatus();
  const pipeline = usePipelineStatus();
  const wifi = useWifiStatus();
  const history = useHistory();
  const settings = useSettings();
  const [screen, setScreen] = useState<"main" | "settings">("main");
  const [pairOpen, setPairOpen] = useState(false);
  const [shellError, setShellError] = useState<string | null>(null);

  useShellEvents(
    (action) => {
      setShellError(null);
      if (action === "settings") {
        setScreen("settings");
      } else {
        setScreen("main");
        if (action === "pair") setPairOpen(true);
      }
    },
    (message) => setShellError(message),
  );
  /** "mode", a saved phone's id, or null. */
  const [wifiBusy, setWifiBusy] = useState<string | null>(null);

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
  const usbPhone =
    devices.find(
      (d) => d.transport === "usb" && d.state === "device" && d.serial === status?.active?.serial,
    ) ??
    devices.find((d) => d.transport === "usb" && d.state === "device") ??
    null;
  const wifiReady = devices.some((d) => d.transport === "wifi" && d.state === "device");

  async function withBusy(key: string, command: () => Promise<unknown>) {
    setWifiBusy(key);
    await wifi.run(command);
    setWifiBusy(null);
  }

  const pairDialog = (
    <PairDialog
      open={pairOpen}
      onOpenChange={setPairOpen}
      pairing={wifi.status?.pairing ?? null}
      usbPhone={usbPhone}
    />
  );

  if (screen === "settings") {
    return (
      <main className="flex min-h-screen flex-col gap-4 p-4">
        <SettingsScreen
          view={settings.view}
          error={settings.error}
          saving={settings.saving}
          onSave={(next) => void settings.save(next)}
          onChooseFolder={() => void settings.chooseFolder()}
          onBack={() => setScreen("main")}
        />
        {pairDialog}
      </main>
    );
  }

  return (
    <main className="flex min-h-screen flex-col gap-4 p-4">
      <header className="flex items-start justify-between gap-2">
        <div>
          <h1 className="text-2xl font-semibold">ShotHop</h1>
          <p className="text-sm text-muted-foreground">
            Take a screenshot on your phone. Paste it on your PC.
          </p>
        </div>
        <Button
          variant="ghost"
          size="icon"
          aria-label="Settings"
          title="Settings"
          onClick={() => setScreen("settings")}
        >
          <Settings aria-hidden />
        </Button>
      </header>

      <StatusCard status={status}>
        <ConnectionButton
          action={connectionAction(status, wifi.status)}
          busy={wifiBusy !== null}
          onConnect={(id) => void withBusy(id, () => connectSavedPhone(id))}
          onDisconnect={() => void withBusy("mode", () => setConnectionMode("usb"))}
        />
      </StatusCard>

      {shellError && (
        <p role="alert" className="text-sm text-destructive" data-testid="shell-error">
          {shellError}
        </p>
      )}

      <WifiPanel
        status={wifi.status}
        currentReady={wifiReady}
        busy={wifiBusy}
        onModeChange={(mode: ConnectionMode) =>
          void withBusy("mode", () => setConnectionMode(mode))
        }
        onPair={() => setPairOpen(true)}
        onConnect={(id) => void withBusy(id, () => connectSavedPhone(id))}
        onForget={(id) => void withBusy(id, () => forgetPhone(id))}
      />

      {wifi.error && (
        <p role="alert" className="text-sm text-destructive" data-testid="wifi-error">
          {wifi.error}
        </p>
      )}

      {pairDialog}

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

      <ScreenshotGrid
        items={history.items}
        notice={history.notice}
        error={history.error}
        onCopy={(item) => void history.copyAgain(item)}
        onShowInFolder={(item) => void history.showInFolder(item)}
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
