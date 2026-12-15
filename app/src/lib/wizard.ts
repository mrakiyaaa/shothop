// The first-run wizard's state machine (FR-20). Pure: the SetupWizard
// component feeds it user actions and the core's status, and renders the state.
import type { DeviceStatus, PipelineStatus, ScreenshotCopied } from "@/lib/api";

export type WizardStep =
  "welcome" | "method" | "brand" | "phone" | "connect" | "iphone" | "test" | "done";
export type WizardMethod = "usb" | "wifi" | "iphone";
export type WizardBrand = "samsung" | "huawei" | "other";

/** How far the connect step got. */
export type ConnectState =
  /** No phone yet. */
  | "waiting"
  /** The phone asks "Allow USB debugging?". */
  | "needs_authorization"
  /** A phone is ready, but over the other connection (cable instead of Wi-Fi). */
  | "other_transport"
  /** A Wi-Fi phone dropped and ShotHop is trying again. */
  | "reconnecting"
  /** adb isn't working. */
  | "error"
  | "connected";

/** How far the test screenshot got. */
export type TestState = "waiting" | "copied" | "error" | "timeout";

export interface WizardState {
  step: WizardStep;
  method: WizardMethod | null;
  brand: WizardBrand | null;
  connect: ConnectState;
  /** The latest phone status from the core. */
  device: DeviceStatus | null;
  test: TestState;
  /** The pipeline's error during the test. */
  testError: string | null;
  /** The newest screenshot id seen so far: one newer than this is the test shot. */
  seenCopiedId: number | null;
  /** `seenCopiedId` when the test step started. */
  testBaseline: number | null;
  /** The test screenshot, once copied. */
  copied: ScreenshotCopied | null;
  /** The test step was skipped. */
  testSkipped: boolean;
  /** Bumped by "Try again", so the timer restarts. */
  attempt: number;
}

export type WizardAction =
  | { type: "next" }
  | { type: "back" }
  | { type: "chooseMethod"; method: WizardMethod }
  | { type: "chooseBrand"; brand: WizardBrand }
  | { type: "device"; status: DeviceStatus | null }
  | { type: "pipeline"; status: PipelineStatus | null }
  | { type: "timeout" }
  | { type: "retry" }
  | { type: "skipTest" };

/** The steps for an Android phone (USB or Wi-Fi). */
export const STEPS: readonly WizardStep[] = [
  "welcome",
  "method",
  "brand",
  "phone",
  "connect",
  "test",
  "done",
];

/** The steps for an iPhone: its setup panel replaces brand, phone and connect. */
export const IPHONE_STEPS: readonly WizardStep[] = ["welcome", "method", "iphone", "test", "done"];

/** The steps the wizard goes through for `method`. */
export function stepsFor(method: WizardMethod | null): readonly WizardStep[] {
  return method === "iphone" ? IPHONE_STEPS : STEPS;
}

export const initialWizardState: WizardState = {
  step: "welcome",
  method: null,
  brand: null,
  connect: "waiting",
  device: null,
  test: "waiting",
  testError: null,
  seenCopiedId: null,
  testBaseline: null,
  copied: null,
  testSkipped: false,
  attempt: 0,
};

/** A wizard that already knows the phone's status and the last copied screenshot. */
export function startWizard(
  device: DeviceStatus | null,
  pipeline: PipelineStatus | null,
): WizardState {
  let state = wizardReducer(initialWizardState, { type: "device", status: device });
  state = wizardReducer(state, { type: "pipeline", status: pipeline });
  return state;
}

/** The connect state for `status` when the user chose `method`. */
export function connectStateFor(
  status: DeviceStatus | null,
  method: WizardMethod | null,
): ConnectState {
  if (!status) return "waiting";
  const want = method === "wifi" ? "wifi" : "usb";
  const ready = status.devices.filter((d) => d.state === "device");
  if (status.state === "connected" && status.active?.transport === want) return "connected";
  if (ready.some((d) => d.transport === want)) return "connected";
  if (status.state === "error") return "error";
  if (status.state === "needs_authorization") return "needs_authorization";
  if (status.devices.some((d) => d.transport === want && d.state === "unauthorized")) {
    return "needs_authorization";
  }
  if (status.state === "reconnecting") return method === "wifi" ? "reconnecting" : "waiting";
  if (ready.length > 0) return "other_transport";
  return "waiting";
}

/** Whether "Next" is allowed on the current step. */
export function canGoNext(state: WizardState): boolean {
  switch (state.step) {
    case "welcome":
    case "phone":
    case "iphone":
      return true;
    case "method":
      return state.method !== null;
    case "brand":
      return state.brand !== null;
    case "connect":
      return state.connect === "connected";
    case "test":
      return state.test === "copied";
    case "done":
      return false;
  }
}

/** The step before `step` (welcome has none). */
export function previousStep(step: WizardStep, method: WizardMethod | null = null): WizardStep {
  const steps = stepsFor(method);
  const i = steps.indexOf(step);
  return steps[Math.max(0, i - 1)] ?? "welcome";
}

function nextStep(step: WizardStep, method: WizardMethod | null): WizardStep {
  const steps = stepsFor(method);
  const i = steps.indexOf(step);
  return steps[Math.min(steps.length - 1, i + 1)] ?? "done";
}

/** Enters the test step: only a screenshot newer than now counts. */
function startTest(state: WizardState): WizardState {
  return {
    ...state,
    step: "test",
    test: "waiting",
    testError: null,
    testBaseline: state.seenCopiedId,
    copied: null,
    testSkipped: false,
  };
}

export function wizardReducer(state: WizardState, action: WizardAction): WizardState {
  switch (action.type) {
    case "next": {
      if (!canGoNext(state)) return state;
      const to = nextStep(state.step, state.method);
      return to === "test" ? startTest(state) : { ...state, step: to };
    }
    case "back": {
      if (state.step === "welcome") return state;
      const to = previousStep(state.step, state.method);
      if (to !== "test") return { ...state, step: to };
      // Back from Done: a test screenshot that worked still counts.
      return state.copied ? { ...state, step: "test", testSkipped: false } : startTest(state);
    }
    case "chooseMethod": {
      const connect = connectStateFor(state.device, action.method);
      const next = { ...state, method: action.method, connect };
      // On the connect step this just switches the method; otherwise go on.
      if (state.step !== "method") return next;
      return { ...next, step: action.method === "iphone" ? "iphone" : "brand" };
    }
    case "chooseBrand":
      return { ...state, brand: action.brand, step: "phone" };
    case "device": {
      const connect = connectStateFor(action.status, state.method);
      return { ...state, connect, device: action.status };
    }
    case "pipeline": {
      const last = action.status?.lastCopied ?? null;
      const seen = last?.id ?? state.seenCopiedId;
      const next = { ...state, seenCopiedId: seen };
      if (state.step !== "test" || state.test === "copied") return next;
      if (last && last.id !== state.testBaseline) {
        return { ...next, test: "copied", copied: last, testError: null };
      }
      const error = action.status?.lastError ?? null;
      if (error) return { ...next, test: "error", testError: error };
      // The problem went away: keep waiting (a timeout stays until "Try again").
      if (state.test === "error") return { ...next, test: "waiting", testError: null };
      return next;
    }
    case "timeout":
      return state.step === "test" && state.test === "waiting"
        ? { ...state, test: "timeout" }
        : state;
    case "retry":
      return state.step === "test" && state.test !== "copied"
        ? { ...state, test: "waiting", testError: null, attempt: state.attempt + 1 }
        : state;
    case "skipTest":
      return state.step === "test" ? { ...state, step: "done", testSkipped: true } : state;
  }
}
