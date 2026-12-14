import { Cable, CheckCircle2, CircleAlert, Loader2, Smartphone, Wifi } from "lucide-react";
import {
  type ClipboardEvent,
  type ReactNode,
  useEffect,
  useReducer,
  useRef,
  useState,
} from "react";
import { Emphasis } from "@/components/Emphasis";
import { IphoneSetup } from "@/components/IphoneSetup";
import { Button } from "@/components/ui/button";
import {
  type DeviceStatus,
  type IphoneStatus,
  type PipelineStatus,
  type Transport,
  type WifiStatus,
  deviceName,
  transportLabel,
} from "@/lib/api";
import {
  BRANDS,
  type GuideStep,
  allowStep,
  brandName,
  phoneSteps,
  screenshotHint,
} from "@/lib/phoneGuides";
import { type TroubleTopic, topicFor } from "@/lib/troubleshooting";
import {
  type WizardMethod,
  type WizardState,
  canGoNext,
  startWizard,
  stepsFor,
  wizardReducer,
} from "@/lib/wizard";
import { cn } from "@/lib/utils";

/** How long the test step waits for a screenshot before offering help. */
export const TEST_TIMEOUT_MS = 60_000;

interface SetupWizardProps {
  device: DeviceStatus | null;
  pipeline: PipelineStatus | null;
  wifi: WifiStatus | null;
  /** A Wi-Fi command is running. */
  busy: boolean;
  /** Finished or skipped. */
  onFinish: () => void;
  /** Opens the Pair over Wi-Fi dialog. */
  onPair: () => void;
  onConnectSaved: (id: string) => void;
  onResume: () => void;
  onHelp: (topic?: TroubleTopic) => void;
  /** The iPhone receiver's status. */
  iphone: IphoneStatus | null;
  /** "Receive from iPhone" is on in Settings. */
  iphoneEnabled: boolean;
  /** Settings are being saved. */
  settingsBusy: boolean;
  /** Turns on "Receive from iPhone". */
  onEnableIphone: () => void;
  /** The shortcut's iCloud link (config `iphoneShortcutUrl`), for tests. */
  shortcutUrl?: string;
  testTimeoutMs?: number;
}

function Guide({ step, index }: { step: GuideStep; index?: number }) {
  return (
    <li className="flex items-start gap-3">
      {step.image && (
        <img
          src={step.image.src}
          alt={step.image.alt}
          width={60}
          height={100}
          className="h-[100px] w-[60px] shrink-0 rounded-md border bg-muted object-cover"
        />
      )}
      <p className="text-sm">
        {index !== undefined && <span className="font-semibold">{index}. </span>}
        <Emphasis text={step.text} />
      </p>
    </li>
  );
}

function Choice({
  selected,
  title,
  hint,
  icon,
  onChoose,
}: {
  selected: boolean;
  title: string;
  hint: string;
  icon?: ReactNode;
  onChoose: () => void;
}) {
  return (
    <button
      type="button"
      aria-pressed={selected}
      onClick={onChoose}
      className={cn(
        "flex w-full items-start gap-3 rounded-xl border p-3 text-left outline-none transition-colors hover:bg-muted focus-visible:ring-3 focus-visible:ring-ring/50",
        selected && "border-primary bg-muted",
      )}
    >
      {icon}
      <span className="space-y-0.5">
        <span className="block text-sm font-medium">{title}</span>
        <span className="block text-xs text-muted-foreground">{hint}</span>
      </span>
    </button>
  );
}

function StatusLine({ kind, children }: { kind: "busy" | "ok" | "problem"; children: ReactNode }) {
  return (
    <div
      role="status"
      aria-live="polite"
      className={cn(
        "flex items-start gap-2 text-sm",
        kind === "problem" && "text-destructive",
        kind === "busy" && "text-muted-foreground",
      )}
    >
      {kind === "busy" && <Loader2 aria-hidden className="mt-0.5 size-4 shrink-0 animate-spin" />}
      {kind === "ok" && (
        <CheckCircle2 aria-hidden className="mt-0.5 size-4 shrink-0 text-emerald-600" />
      )}
      {kind === "problem" && <CircleAlert aria-hidden className="mt-0.5 size-4 shrink-0" />}
      <div className="space-y-1">{children}</div>
    </div>
  );
}

const TITLES: Record<WizardState["step"], string> = {
  welcome: "Welcome to ShotHop",
  method: "How will your phone connect?",
  brand: "Which phone do you have?",
  phone: "Set up your phone",
  connect: "Connect your phone",
  iphone: "Set up your iPhone",
  test: "Take a screenshot now",
  done: "You're all set",
};

function otherMethod(method: Transport): Transport {
  return method === "wifi" ? "usb" : "wifi";
}

/** The Android connection the wizard's connect step is about. */
function transportOf(method: WizardMethod | null): Transport {
  return method === "wifi" ? "wifi" : "usb";
}

function ConnectStep({
  state,
  wifi,
  busy,
  onPair,
  onConnectSaved,
  onChooseMethod,
}: {
  state: WizardState;
  wifi: WifiStatus | null;
  busy: boolean;
  onPair: () => void;
  onConnectSaved: (id: string) => void;
  onChooseMethod: (method: WizardMethod) => void;
}) {
  const method = transportOf(state.method);
  const active = state.device?.active ?? null;
  const saved = wifi?.savedPhones[0] ?? null;

  let line: ReactNode;
  switch (state.connect) {
    case "connected": {
      const phone =
        state.device?.devices.find((d) => d.state === "device" && d.transport === method) ?? active;
      line = (
        <StatusLine kind="ok">
          <p data-testid="wizard-connected">
            Connected to {phone ? deviceName(phone) : "your phone"} over {transportLabel(method)}.
          </p>
        </StatusLine>
      );
      break;
    }
    case "needs_authorization":
      line = (
        <StatusLine kind="busy">
          <p>
            Unlock your phone and tap <strong className="font-semibold">Allow</strong> in{" "}
            <strong className="font-semibold">Allow USB debugging?</strong>
          </p>
        </StatusLine>
      );
      break;
    case "other_transport":
      line = (
        <StatusLine kind="problem">
          <p>
            Your phone is connected over {transportLabel(otherMethod(method))}, not{" "}
            {transportLabel(method)}.
          </p>
          <Button variant="outline" size="sm" onClick={() => onChooseMethod(otherMethod(method))}>
            Use {transportLabel(otherMethod(method))} instead
          </Button>
        </StatusLine>
      );
      break;
    case "reconnecting":
      line = (
        <StatusLine kind="busy">
          <p>{state.device?.message || "Reconnecting..."}</p>
        </StatusLine>
      );
      break;
    case "error":
      line = (
        <StatusLine kind="problem">
          <p>{state.device?.message || "adb isn't responding."}</p>
        </StatusLine>
      );
      break;
    case "waiting":
      line = (
        <StatusLine kind="busy">
          <p>
            {method === "usb"
              ? "Waiting for your phone... Plug it in with a data cable and unlock it."
              : "Waiting for your phone... Pair it over Wi-Fi."}
          </p>
        </StatusLine>
      );
      break;
  }

  return (
    <div className="space-y-3" data-testid="wizard-connect" data-connect={state.connect}>
      {line}
      {method === "usb" &&
        (state.connect === "waiting" || state.connect === "needs_authorization") && (
          <ul>
            <Guide step={allowStep} />
          </ul>
        )}
      {method === "wifi" && state.connect !== "connected" && (
        <div className="flex flex-wrap gap-2">
          <Button onClick={onPair} disabled={busy}>
            <Wifi aria-hidden data-icon="inline-start" />
            Pair over Wi-Fi...
          </Button>
          {saved && (
            <Button variant="outline" disabled={busy} onClick={() => onConnectSaved(saved.id)}>
              Connect to {saved.model ?? "your phone"}
            </Button>
          )}
        </div>
      )}
      {method === "wifi" && state.connect !== "connected" && (
        <p className="text-xs text-muted-foreground">
          Android 10 or older, or no Wireless debugging? Plug the phone in and choose{" "}
          <strong className="font-semibold">Use cable once</strong> in the pairing window.
        </p>
      )}
    </div>
  );
}

function PasteCheck() {
  const [pasted, setPasted] = useState<"image" | "other" | null>(null);
  function onPaste(event: ClipboardEvent<HTMLDivElement>) {
    event.preventDefault();
    const items = Array.from(event.clipboardData.items);
    setPasted(
      items.some((i) => i.kind === "file" && i.type.startsWith("image/")) ? "image" : "other",
    );
  }
  return (
    <div
      tabIndex={0}
      role="textbox"
      aria-label="Paste here to try it"
      aria-multiline="false"
      onPaste={onPaste}
      data-testid="paste-check"
      data-pasted={pasted ?? "none"}
      className="rounded-lg border border-dashed p-3 text-center text-sm text-muted-foreground outline-none focus-visible:ring-3 focus-visible:ring-ring/50"
    >
      {pasted === "image" && (
        <span className="text-foreground">It pasted as a picture. It works!</span>
      )}
      {pasted === "other" && "That wasn't a picture. Take another screenshot and try again."}
      {pasted === null && "Click here and press Ctrl+V to try pasting it."}
    </div>
  );
}

function TestStep({
  state,
  paused,
  onResume,
  onRetry,
  onHelp,
}: {
  state: WizardState;
  paused: boolean;
  onResume: () => void;
  onRetry: () => void;
  onHelp: (topic?: TroubleTopic) => void;
}) {
  const hint =
    state.method === "iphone"
      ? {
          text: "On your iPhone, **double-tap the back** (Back Tap), or share a screenshot to **Send to ShotHop**.",
        }
      : screenshotHint(state.brand);
  const copied = state.copied;
  return (
    <div className="space-y-3" data-testid="wizard-test" data-test={state.test}>
      {state.test !== "copied" && (
        <ul>
          <Guide step={hint} />
        </ul>
      )}
      {state.test === "copied" && copied && (
        <>
          <StatusLine kind="ok">
            <p data-testid="wizard-copied">
              {copied.file} is on your clipboard. Press Ctrl+V to paste it anywhere.
            </p>
          </StatusLine>
          {copied.thumbnail && (
            <img
              src={copied.thumbnail}
              alt={`Preview of ${copied.file}`}
              className="mx-auto max-h-32 rounded-md border"
            />
          )}
          <PasteCheck />
        </>
      )}
      {state.test === "waiting" &&
        (paused ? (
          <StatusLine kind="problem">
            <p>Copying is paused, so the screenshot won't be copied.</p>
            <Button variant="outline" size="sm" onClick={onResume}>
              Resume copying
            </Button>
          </StatusLine>
        ) : (
          <StatusLine kind="busy">
            <p>Waiting for a new screenshot...</p>
          </StatusLine>
        ))}
      {(state.test === "error" || state.test === "timeout") && (
        <StatusLine kind="problem">
          <p>
            {state.test === "error"
              ? state.testError
              : "No new screenshot has arrived yet. ShotHop is still watching."}
          </p>
          <div className="flex flex-wrap gap-2">
            <Button variant="outline" size="sm" onClick={onRetry}>
              Try again
            </Button>
            <Button variant="ghost" size="sm" onClick={() => onHelp("not_copied")}>
              Get help
            </Button>
          </div>
        </StatusLine>
      )}
    </div>
  );
}

/** First-run setup (FR-20): connection, phone setup, connect, a test screenshot. */
export function SetupWizard({
  device,
  pipeline,
  wifi,
  busy,
  onFinish,
  onPair,
  onConnectSaved,
  onResume,
  onHelp,
  iphone,
  iphoneEnabled,
  settingsBusy,
  onEnableIphone,
  shortcutUrl,
  testTimeoutMs = TEST_TIMEOUT_MS,
}: SetupWizardProps) {
  const [state, dispatch] = useReducer(wizardReducer, null, () => startWizard(device, pipeline));
  const heading = useRef<HTMLHeadingElement>(null);
  const firstRender = useRef(true);

  // Follow the core's status.
  useEffect(() => dispatch({ type: "device", status: device }), [device]);
  useEffect(() => dispatch({ type: "pipeline", status: pipeline }), [pipeline]);

  // Offer help when no screenshot arrives in time.
  const waiting = state.step === "test" && state.test === "waiting";
  useEffect(() => {
    if (!waiting) return;
    const timer = setTimeout(() => dispatch({ type: "timeout" }), testTimeoutMs);
    return () => clearTimeout(timer);
  }, [waiting, state.attempt, testTimeoutMs]);

  // Move focus to the new step's title (keyboard and screen readers).
  useEffect(() => {
    if (firstRender.current) {
      firstRender.current = false;
      return;
    }
    heading.current?.focus();
  }, [state.step]);

  const steps = stepsFor(state.method);
  const index = steps.indexOf(state.step);
  const title =
    state.step === "phone" ? `Set up your ${brandName(state.brand)}` : TITLES[state.step];
  const method = state.method ?? "usb";

  let body: ReactNode;
  switch (state.step) {
    case "welcome":
      body = (
        <div className="space-y-3 text-sm">
          <p>
            Take a screenshot on your Android phone or iPhone, and a second later it's on this PC's
            clipboard, ready for Ctrl+V in Excel, Word, Teams or anywhere else.
          </p>
          <p>
            Setup takes about 3 minutes. You'll need your phone, and a USB data cable or the same
            Wi-Fi as this PC.
          </p>
          <p className="text-muted-foreground">
            Everything stays on this PC: no account, no cloud.
          </p>
        </div>
      );
      break;
    case "method":
      body = (
        <div className="space-y-2" role="group" aria-label="Connection">
          <Choice
            selected={state.method === "usb"}
            title="USB cable"
            hint="Most reliable. Works with Android 8 and later."
            icon={<Cable aria-hidden className="mt-0.5 size-5 shrink-0" />}
            onChoose={() => dispatch({ type: "chooseMethod", method: "usb" })}
          />
          <Choice
            selected={state.method === "wifi"}
            title="Wi-Fi"
            hint="No cable once it's set up. Android 11 and later, on the same Wi-Fi as this PC."
            icon={<Wifi aria-hidden className="mt-0.5 size-5 shrink-0" />}
            onChoose={() => dispatch({ type: "chooseMethod", method: "wifi" })}
          />
          <Choice
            selected={state.method === "iphone"}
            title="iPhone"
            hint="Sends screenshots over Wi-Fi with an Apple Shortcut. On the same Wi-Fi as this PC."
            icon={<Smartphone aria-hidden className="mt-0.5 size-5 shrink-0" />}
            onChoose={() => dispatch({ type: "chooseMethod", method: "iphone" })}
          />
        </div>
      );
      break;
    case "brand":
      body = (
        <div className="space-y-2" role="group" aria-label="Phone">
          {BRANDS.map((b) => (
            <Choice
              key={b.id}
              selected={state.brand === b.id}
              title={b.name}
              hint={b.hint}
              onChoose={() => dispatch({ type: "chooseBrand", brand: b.id })}
            />
          ))}
          <p className="text-xs text-muted-foreground">
            Huawei phones with HarmonyOS NEXT (HarmonyOS 5 and later) can't connect.
          </p>
        </div>
      );
      break;
    case "phone":
      body = (
        <ol className="space-y-3" data-testid="phone-steps">
          {phoneSteps(state.brand ?? "other", method).map((step, i) => (
            <Guide key={step.text} step={step} index={i + 1} />
          ))}
        </ol>
      );
      break;
    case "connect":
      body = (
        <ConnectStep
          state={state}
          wifi={wifi}
          busy={busy}
          onPair={onPair}
          onConnectSaved={onConnectSaved}
          onChooseMethod={(m) => dispatch({ type: "chooseMethod", method: m })}
        />
      );
      break;
    case "iphone":
      body = (
        <IphoneSetup
          status={iphone}
          enabled={iphoneEnabled}
          busy={settingsBusy}
          onEnable={onEnableIphone}
          onHelp={() => onHelp("iphone")}
          shortcutUrl={shortcutUrl}
        />
      );
      break;
    case "test":
      body = (
        <TestStep
          state={state}
          paused={pipeline?.paused ?? false}
          onResume={onResume}
          onRetry={() => dispatch({ type: "retry" })}
          onHelp={onHelp}
        />
      );
      break;
    case "done":
      body = (
        <div className="space-y-3 text-sm" data-testid="wizard-done">
          {state.testSkipped ? (
            <p>
              You skipped the test. If screenshots aren't copied later, open Help from the main
              window.
            </p>
          ) : (
            <p>ShotHop works with your phone.</p>
          )}
          <p>
            ShotHop keeps running in the tray, near the clock. Take a screenshot on your phone any
            time, then press Ctrl+V on this PC.
          </p>
          {method === "wifi" && (
            <p>
              When you're done for the day, turn off Wireless debugging on your phone. ShotHop
              reminds you when you disconnect.
            </p>
          )}
          {method === "iphone" && (
            <p>
              Keep <strong className="font-semibold">Receive from iPhone</strong> on in Settings.
              Your iPhone and this PC need to be on the same Wi-Fi.
            </p>
          )}
        </div>
      );
      break;
  }

  const helpTopic = state.step === "connect" ? topicFor(state.connect) : undefined;

  return (
    <div className="flex flex-1 flex-col gap-4" data-testid="setup-wizard" data-step={state.step}>
      <header className="flex items-center justify-between gap-2">
        <p className="text-xs text-muted-foreground" data-testid="wizard-progress">
          Step {index + 1} of {steps.length}
        </p>
        {state.step !== "done" && (
          <Button variant="ghost" size="sm" onClick={onFinish}>
            Skip setup
          </Button>
        )}
      </header>
      <h1 ref={heading} tabIndex={-1} className="text-xl font-semibold outline-none">
        {title}
      </h1>
      <div className="flex-1">{body}</div>
      {(state.step === "connect" || state.step === "phone") && (
        <Button
          variant="link"
          size="sm"
          className="self-start px-0"
          onClick={() => onHelp(helpTopic)}
        >
          Having trouble?
        </Button>
      )}
      <footer className="flex items-center justify-between gap-2">
        {state.step !== "welcome" ? (
          <Button variant="outline" onClick={() => dispatch({ type: "back" })}>
            Back
          </Button>
        ) : (
          <span />
        )}
        <div className="flex gap-2">
          {state.step === "test" && state.test !== "copied" && (
            <Button variant="ghost" onClick={() => dispatch({ type: "skipTest" })}>
              Skip this step
            </Button>
          )}
          {state.step === "done" ? (
            <Button onClick={onFinish}>Finish</Button>
          ) : (
            <Button disabled={!canGoNext(state)} onClick={() => dispatch({ type: "next" })}>
              {state.step === "welcome" ? "Get started" : "Next"}
            </Button>
          )}
        </div>
      </footer>
    </div>
  );
}
