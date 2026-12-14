import { CircleHelp, Settings } from "lucide-react";
import { useEffect, useState } from "react";
import { ConnectionButton } from "@/components/ConnectionButton";
import { connectionAction } from "@/lib/connection";
import { DevicePicker } from "@/components/DevicePicker";
import { HelpScreen } from "@/components/HelpScreen";
import { IphoneScreen } from "@/components/IphoneScreen";
import { PairDialog } from "@/components/PairDialog";
import { ScreenshotGrid } from "@/components/ScreenshotGrid";
import { ScreenshotPanel } from "@/components/ScreenshotPanel";
import { SettingsScreen } from "@/components/SettingsScreen";
import { SetupWizard } from "@/components/SetupWizard";
import { StatusCard } from "@/components/StatusCard";
import { UpdateBanner } from "@/components/UpdateBanner";
import { WifiPanel } from "@/components/WifiPanel";
import { WifiReminder } from "@/components/WifiReminder";
import { Button } from "@/components/ui/button";
import { useDeviceStatus } from "@/hooks/useDeviceStatus";
import { useHistory } from "@/hooks/useHistory";
import { useIphoneStatus } from "@/hooks/useIphoneStatus";
import { useLogExport } from "@/hooks/useLogExport";
import { usePipelineStatus } from "@/hooks/usePipelineStatus";
import { useSettings } from "@/hooks/useSettings";
import { useShellEvents } from "@/hooks/useShellEvents";
import { useUpdates } from "@/hooks/useUpdates";
import { useWifiReminder } from "@/hooks/useWifiReminder";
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
import { iphoneSummary } from "@/lib/iphone";
import type { TroubleTopic } from "@/lib/troubleshooting";

type Screen = "main" | "settings" | "help" | "wizard" | "iphone";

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
  const reminder = useWifiReminder();
  const logExport = useLogExport();
  const updates = useUpdates();
  const iphone = useIphoneStatus();
  const [screen, setScreen] = useState<Screen>("main");
  /** Where Help and the wizard go back to. */
  const [helpReturn, setHelpReturn] = useState<Screen>("main");
  const [wizardReturn, setWizardReturn] = useState<Screen>("main");
  const [helpTopic, setHelpTopic] = useState<TroubleTopic | undefined>(undefined);
  const [pairOpen, setPairOpen] = useState(false);
  const [shellError, setShellError] = useState<string | null>(null);
  /** Settings opened from the tray's Check for updates: show the About section. */
  const [settingsFocus, setSettingsFocus] = useState<"about" | undefined>(undefined);
  /** The first-run wizard was closed in this session (its save may still be running). */
  const [setupClosed, setSetupClosed] = useState(false);

  useShellEvents(
    (action) => {
      setShellError(null);
      if (action === "settings" || action === "about") {
        setSettingsFocus(action === "about" ? "about" : undefined);
        setScreen("settings");
      } else {
        // Keep the wizard (and Help opened from it) on screen.
        setScreen((current) => (current === "settings" ? "main" : current));
        if (action === "pair") setPairOpen(true);
      }
    },
    (message) => setShellError(message),
    reminder.show,
  );

  const updateActions = {
    onUpdate: () => void updates.download(),
    onRestart: () => void updates.restart(),
    onSkip: () => void updates.skip(),
    onOpenPage: (version: string) => void updates.openPage(version),
  };

  const firstRun = settings.view !== null && !settings.view.settings.setupDone && !setupClosed;
  const current: Screen = screen === "main" && firstRun ? "wizard" : screen;

  function openHelp(topic?: TroubleTopic) {
    setHelpTopic(topic);
    setHelpReturn(current);
    setScreen("help");
  }

  function runSetup() {
    setWizardReturn(current === "help" ? helpReturn : current);
    setScreen("wizard");
  }

  function finishSetup() {
    setSetupClosed(true);
    setScreen(wizardReturn === "wizard" ? "main" : wizardReturn);
    setWizardReturn("main");
    const view = settings.view;
    if (view && !view.settings.setupDone) {
      void settings.save({ ...view.settings, setupDone: true });
    }
  }

  const iphoneEnabled = settings.view?.settings.iphoneReceiver ?? false;

  function enableIphone() {
    const view = settings.view;
    if (view && !view.settings.iphoneReceiver) {
      void settings.save({ ...view.settings, iphoneReceiver: true });
    }
  }

  function openIphone() {
    setScreen("iphone");
  }

  function neverRemind() {
    reminder.dismiss();
    const view = settings.view;
    if (view) void settings.save({ ...view.settings, wifiReminder: false });
  }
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

  // The wizard stays mounted while Help, opened from it, is on screen.
  const wizardMounted = current === "wizard" || (current === "help" && helpReturn === "wizard");
  const wizard = wizardMounted && (
    <div hidden={current !== "wizard"} className="flex flex-1 flex-col">
      <SetupWizard
        device={status}
        pipeline={pipeline.status}
        wifi={wifi.status}
        busy={wifiBusy !== null}
        onFinish={finishSetup}
        onPair={() => setPairOpen(true)}
        onConnectSaved={(id) => void withBusy(id, () => connectSavedPhone(id))}
        onResume={() => void pipeline.setPaused(false)}
        onHelp={openHelp}
        iphone={iphone.status}
        iphoneEnabled={iphoneEnabled}
        settingsBusy={settings.saving}
        onEnableIphone={enableIphone}
      />
      {wifi.error && (
        <p role="alert" className="text-sm text-destructive">
          {wifi.error}
        </p>
      )}
    </div>
  );

  if (current !== "main") {
    return (
      <main className="flex min-h-screen flex-col gap-4 p-4">
        {wizard}
        {current === "help" && (
          <HelpScreen
            topic={helpTopic}
            onBack={() => setScreen(helpReturn)}
            onRunSetup={runSetup}
          />
        )}
        {current === "iphone" && (
          <IphoneScreen
            status={iphone.status}
            enabled={iphoneEnabled}
            busy={settings.saving}
            error={iphone.error ?? settings.error}
            resetting={iphone.resetting}
            onEnable={enableIphone}
            onReset={() => void iphone.reset()}
            onBack={() => setScreen("main")}
            onHelp={() => openHelp("iphone")}
          />
        )}
        {current === "settings" && (
          <SettingsScreen
            view={settings.view}
            error={settings.error}
            saving={settings.saving}
            onSave={(next) => void settings.save(next)}
            onChooseFolder={() => void settings.chooseFolder()}
            onBack={() => setScreen("main")}
            onRunSetup={runSetup}
            onHelp={() => openHelp()}
            onExportLogs={() => void logExport.run()}
            logExport={logExport}
            updates={{
              status: updates.status,
              error: updates.error,
              onCheck: () => void updates.check(),
              ...updateActions,
            }}
            iphone={{
              summary: iphoneEnabled ? iphoneSummary(iphone.status) : "Off",
              actualPort: iphone.status?.port ?? null,
              resetting: iphone.resetting,
              error: iphone.error,
              onSetup: openIphone,
              onReset: () => void iphone.reset(),
            }}
            focus={settingsFocus}
          />
        )}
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
        <div className="flex gap-1">
          <Button
            variant="ghost"
            size="icon"
            aria-label="Help"
            title="Help"
            onClick={() => openHelp()}
          >
            <CircleHelp aria-hidden />
          </Button>
          <Button
            variant="ghost"
            size="icon"
            aria-label="Settings"
            title="Settings"
            onClick={() => {
              setSettingsFocus(undefined);
              setScreen("settings");
            }}
          >
            <Settings aria-hidden />
          </Button>
        </div>
      </header>

      <UpdateBanner
        status={updates.status}
        {...updateActions}
        onLater={() => void updates.later()}
      />
      {updates.error && (
        <p role="alert" className="text-sm text-destructive" data-testid="update-command-error">
          {updates.error}
        </p>
      )}

      {reminder.visible && (
        <WifiReminder onDismiss={reminder.dismiss} onNever={neverRemind} busy={settings.saving} />
      )}

      <StatusCard status={status} iphone={iphone.status} onIphone={openIphone}>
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
