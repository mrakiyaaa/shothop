import {
  ArrowLeft,
  FileArchive,
  FolderOpen,
  LifeBuoy,
  Plus,
  RefreshCw,
  RotateCcw,
  X,
} from "lucide-react";
import {
  type FormEvent,
  type ReactNode,
  type Ref,
  useEffect,
  useId,
  useRef,
  useState,
} from "react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Switch } from "@/components/ui/switch";
import { ResetIphonePairing } from "@/components/ResetIphonePairing";
import { type UpdateActions, UpdateDetails } from "@/components/UpdateBanner";
import {
  type AppSettings,
  IMAGE_SCALES,
  type ImageScale,
  type SettingsView,
  type UpdateStatus,
} from "@/lib/api";

/** The update checker, as Settings shows it (no "Later": that's for the banner). */
export interface UpdatesView extends Omit<UpdateActions, "onLater"> {
  status: UpdateStatus | null;
  /** A failed request, in plain English. */
  error: string | null;
  onCheck: () => void;
}

/** The iPhone receiver, as Settings shows it. */
export interface IphoneSettingsView {
  /** "off", "waiting ..." or the last screenshot, in plain English. */
  summary: string;
  /** The port in use, when it differs from the one chosen. */
  actualPort: number | null;
  resetting: boolean;
  /** A failed reset, in plain English. */
  error: string | null;
  onSetup: () => void;
  onReset: () => void;
}

/** The state of Export logs. */
export interface LogExportView {
  busy: boolean;
  savedTo: string | null;
  error: string | null;
}

interface SettingsScreenProps {
  view: SettingsView | null;
  error: string | null;
  saving: boolean;
  onSave: (settings: AppSettings) => void;
  onChooseFolder: () => void;
  onBack: () => void;
  onRunSetup: () => void;
  onHelp: () => void;
  onExportLogs: () => void;
  logExport: LogExportView;
  updates: UpdatesView;
  iphone: IphoneSettingsView;
  /** Scroll to this section when the screen opens (the tray's Check for updates). */
  focus?: "about";
}

function Section({
  title,
  children,
  sectionRef,
}: {
  title: string;
  children: ReactNode;
  sectionRef?: Ref<HTMLElement>;
}) {
  return (
    <section ref={sectionRef} className="space-y-3 rounded-xl border bg-card p-3">
      <h2 className="text-sm font-semibold">{title}</h2>
      {children}
    </section>
  );
}

function Toggle({
  label,
  hint,
  checked,
  disabled,
  onChange,
}: {
  label: string;
  hint?: string;
  checked: boolean;
  disabled: boolean;
  onChange: (checked: boolean) => void;
}) {
  const id = useId();
  return (
    <div className="flex items-start justify-between gap-3">
      <div className="space-y-1">
        <Label htmlFor={id}>{label}</Label>
        {hint && (
          <p id={`${id}-hint`} className="text-xs text-muted-foreground">
            {hint}
          </p>
        )}
      </div>
      <Switch
        id={id}
        checked={checked}
        disabled={disabled}
        aria-describedby={hint ? `${id}-hint` : undefined}
        onCheckedChange={onChange}
        className="mt-0.5"
      />
    </div>
  );
}

/** Every setting, saved as soon as it changes. */
export function SettingsScreen({
  view,
  error,
  saving,
  onSave,
  onChooseFolder,
  onBack,
  onRunSetup,
  onHelp,
  onExportLogs,
  logExport,
  updates,
  iphone,
  focus,
}: SettingsScreenProps) {
  const [folder, setFolder] = useState("");
  const folderId = useId();
  const [port, setPort] = useState<string | null>(null);
  const portId = useId();
  const aboutRef = useRef<HTMLElement>(null);
  const loaded = view !== null;

  useEffect(() => {
    // scrollIntoView is missing in some test environments.
    if (focus === "about" && loaded) aboutRef.current?.scrollIntoView?.({ block: "start" });
  }, [focus, loaded]);

  const header = (
    <header className="flex items-center gap-2">
      <Button variant="ghost" size="icon-sm" aria-label="Back" onClick={onBack} autoFocus>
        <ArrowLeft aria-hidden />
      </Button>
      <h1 className="text-xl font-semibold">Settings</h1>
    </header>
  );

  if (!view) {
    return (
      <div className="space-y-4" data-testid="settings-screen">
        {header}
        {error ? (
          <p role="alert" className="text-sm text-destructive">
            {error}
          </p>
        ) : (
          <p className="text-sm text-muted-foreground">Loading settings...</p>
        )}
      </div>
    );
  }

  const s = view.settings;
  const change = (patch: Partial<AppSettings>) => onSave({ ...s, ...patch });
  const saveFolder = s.saveFolder ?? view.defaultSaveFolder;

  const portText = port ?? String(s.iphonePort);
  const portNumber = Number(portText);
  const portValid = /^\d{4,5}$/.test(portText) && portNumber >= 1024 && portNumber <= 65535;

  function savePort(event: FormEvent) {
    event.preventDefault();
    if (!portValid) return;
    if (portNumber !== s.iphonePort) onSave({ ...s, iphonePort: portNumber });
    setPort(null);
  }

  function addFolder(event: FormEvent) {
    event.preventDefault();
    const path = folder.trim();
    if (!path) return;
    onSave({ ...s, customFolders: [...s.customFolders, path] });
    setFolder("");
  }

  return (
    <div className="space-y-4" data-testid="settings-screen">
      {header}

      <Section title="Copies on this PC">
        <Toggle
          label="Keep a copy of each screenshot"
          checked={s.keepCopies}
          disabled={saving}
          onChange={(keepCopies) => change({ keepCopies })}
        />
        {s.keepCopies && (
          <div className="space-y-2">
            <p className="text-xs text-muted-foreground">Saved in</p>
            <p className="text-sm break-all" data-testid="save-folder">
              {saveFolder ?? "No folder chosen"}
            </p>
            <div className="flex flex-wrap gap-2">
              <Button variant="outline" size="sm" disabled={saving} onClick={onChooseFolder}>
                <FolderOpen aria-hidden data-icon="inline-start" />
                Change folder...
              </Button>
              {s.saveFolder !== null && (
                <Button
                  variant="ghost"
                  size="sm"
                  disabled={saving}
                  onClick={() => change({ saveFolder: null })}
                >
                  Use the default folder
                </Button>
              )}
            </div>
          </div>
        )}
      </Section>

      <Section title="When a screenshot is copied">
        <Toggle
          label="Show a notification"
          checked={s.notifications}
          disabled={saving}
          onChange={(notifications) => change({ notifications })}
        />
        <Toggle
          label="Play a sound"
          checked={s.sound}
          disabled={saving}
          onChange={(sound) => change({ sound })}
        />
      </Section>

      <Section title="Image size">
        <div role="group" aria-label="Image size" className="inline-flex rounded-lg border p-0.5">
          {IMAGE_SCALES.map((scale: ImageScale) => (
            <Button
              key={scale}
              size="sm"
              variant={s.imageScale === scale ? "secondary" : "ghost"}
              aria-pressed={s.imageScale === scale}
              disabled={saving}
              onClick={() => {
                if (s.imageScale !== scale) change({ imageScale: scale });
              }}
            >
              {scale}%
            </Button>
          ))}
        </div>
        <p className="text-xs text-muted-foreground">
          Smaller images paste faster into emails and chats. Saved copies keep the full size.
        </p>
      </Section>

      <Section title="Start">
        <Toggle
          label="Start with Windows"
          hint="ShotHop starts in the tray when you sign in."
          checked={s.startWithWindows}
          disabled={saving}
          onChange={(startWithWindows) => change({ startWithWindows })}
        />
      </Section>

      <Section title="Wi-Fi">
        <Toggle
          label="Remind me to turn off Wireless debugging"
          hint="Once per session, when ShotHop ends a Wi-Fi connection or quits."
          checked={s.wifiReminder}
          disabled={saving}
          onChange={(wifiReminder) => change({ wifiReminder })}
        />
      </Section>

      <Section title="iPhone">
        <Toggle
          label="Receive from iPhone"
          hint="Listens on your local network for the ShotHop shortcut on your iPhone. When it's off, nothing listens."
          checked={s.iphoneReceiver}
          disabled={saving}
          onChange={(iphoneReceiver) => change({ iphoneReceiver })}
        />
        <p className="text-sm" data-testid="iphone-summary">
          {iphone.summary}
        </p>
        <form className="space-y-1" onSubmit={savePort}>
          <Label htmlFor={portId}>Port</Label>
          <div className="flex gap-2">
            <Input
              id={portId}
              value={portText}
              inputMode="numeric"
              autoComplete="off"
              className="w-28"
              aria-invalid={!portValid}
              aria-describedby={`${portId}-hint`}
              onChange={(e) => setPort(e.target.value.trim())}
            />
            <Button
              type="submit"
              variant="outline"
              disabled={saving || !portValid || portNumber === s.iphonePort}
            >
              Save port
            </Button>
          </div>
          <p id={`${portId}-hint`} className="text-xs text-muted-foreground">
            {portValid
              ? `ShotHop uses the next free port if ${s.iphonePort} is busy${
                  iphone.actualPort !== null && iphone.actualPort !== s.iphonePort
                    ? ` (now ${iphone.actualPort})`
                    : ""
                }. After changing it, pair your iPhone again.`
              : "Pick a port from 1024 to 65535."}
          </p>
        </form>
        <div className="flex flex-wrap gap-2">
          <Button variant="outline" size="sm" onClick={iphone.onSetup}>
            Set up iPhone...
          </Button>
          <ResetIphonePairing busy={iphone.resetting} onReset={iphone.onReset} />
        </div>
        {iphone.error && (
          <p role="alert" className="text-sm text-destructive" data-testid="iphone-settings-error">
            {iphone.error}
          </p>
        )}
      </Section>

      <Section title="Extra screenshot folders">
        <p className="text-xs text-muted-foreground">
          ShotHop already watches the usual folders. Add another if your phone or app saves
          screenshots somewhere else.
        </p>
        {s.customFolders.length > 0 && (
          <ul className="space-y-1" data-testid="custom-folders">
            {s.customFolders.map((f) => (
              <li key={f} className="flex items-center gap-2 text-sm">
                <span className="min-w-0 flex-1 truncate" title={f}>
                  {f}
                </span>
                <Button
                  variant="ghost"
                  size="icon-xs"
                  aria-label={`Stop watching ${f}`}
                  disabled={saving}
                  onClick={() => change({ customFolders: s.customFolders.filter((c) => c !== f) })}
                >
                  <X aria-hidden />
                </Button>
              </li>
            ))}
          </ul>
        )}
        <form className="space-y-1" onSubmit={addFolder}>
          <Label htmlFor={folderId}>Folder on the phone</Label>
          <div className="flex gap-2">
            <Input
              id={folderId}
              value={folder}
              placeholder="/sdcard/MyApp/Screenshots"
              spellCheck={false}
              autoComplete="off"
              onChange={(e) => setFolder(e.target.value)}
            />
            <Button type="submit" variant="outline" disabled={saving || !folder.trim()}>
              <Plus aria-hidden data-icon="inline-start" />
              Add
            </Button>
          </div>
        </form>
      </Section>

      <Section title="About" sectionRef={aboutRef}>
        <p className="text-sm" data-testid="app-version">
          {updates.status ? `ShotHop ${updates.status.currentVersion}` : "ShotHop"}
        </p>
        <Toggle
          label="Check for updates automatically"
          hint="When ShotHop starts and every 6 hours, from GitHub. Nothing is installed until you agree."
          checked={s.checkUpdates}
          disabled={saving}
          onChange={(checkUpdates) => change({ checkUpdates })}
        />
        <UpdateSection updates={updates} />
      </Section>

      <Section title="Setup and help">
        <div className="flex flex-wrap gap-2">
          <Button variant="outline" size="sm" onClick={onRunSetup}>
            <RotateCcw aria-hidden data-icon="inline-start" />
            Run setup again
          </Button>
          <Button variant="outline" size="sm" onClick={onHelp}>
            <LifeBuoy aria-hidden data-icon="inline-start" />
            Troubleshooting
          </Button>
          <Button variant="outline" size="sm" disabled={logExport.busy} onClick={onExportLogs}>
            <FileArchive aria-hidden data-icon="inline-start" />
            {logExport.busy ? "Exporting..." : "Export logs..."}
          </Button>
        </div>
        <p className="text-xs text-muted-foreground">
          Export logs makes a zip to attach to a bug report: ShotHop's logs and the app, Windows and
          adb versions. No screenshots or personal data.
        </p>
        {logExport.savedTo && (
          <p role="status" className="text-sm break-all" data-testid="logs-saved">
            Saved to {logExport.savedTo}
          </p>
        )}
        {logExport.error && (
          <p role="alert" className="text-sm text-destructive" data-testid="logs-error">
            {logExport.error}
          </p>
        )}
      </Section>

      {error && (
        <p role="alert" className="text-sm text-destructive" data-testid="settings-error">
          {error}
        </p>
      )}
    </div>
  );
}

/** Settings' view of the update checker: check now, or the offer, progress and errors. */
function UpdateSection({ updates }: { updates: UpdatesView }) {
  const { status, error, onCheck, ...actions } = updates;
  const offer = status !== null && "update" in status;
  return (
    <div className="space-y-2" data-testid="update-section">
      {offer ? (
        <UpdateDetails status={status} {...actions} />
      ) : (
        <>
          <Button
            variant="outline"
            size="sm"
            disabled={!status || status.state === "checking"}
            onClick={onCheck}
          >
            <RefreshCw aria-hidden data-icon="inline-start" />
            {status?.state === "checking" ? "Checking..." : "Check for updates"}
          </Button>
          {status?.state === "upToDate" && (
            <p role="status" className="text-sm" data-testid="up-to-date">
              You're up to date.
            </p>
          )}
          {status?.state === "error" && (
            <p role="alert" className="text-sm text-destructive" data-testid="update-error">
              {status.message}
            </p>
          )}
        </>
      )}
      {error && (
        <p role="alert" className="text-sm text-destructive">
          {error}
        </p>
      )}
    </div>
  );
}
