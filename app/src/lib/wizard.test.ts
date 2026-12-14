import { describe, expect, it } from "vitest";
import {
  STEPS,
  type WizardAction,
  type WizardState,
  canGoNext,
  connectStateFor,
  initialWizardState,
  previousStep,
  startWizard,
  stepsFor,
  wizardReducer,
} from "./wizard";
import { connected, copied, phone, pipelineStatus, status } from "@/test/fixtures";

function run(actions: WizardAction[], from: WizardState = initialWizardState): WizardState {
  return actions.reduce(wizardReducer, from);
}

const usbPhone = phone();
const wifiPhone = phone({ serial: "192.168.1.20:41235", transport: "wifi" });
const unauthorized = status({
  state: "needs_authorization",
  devices: [phone({ state: "unauthorized", model: null })],
  active: phone({ state: "unauthorized", model: null }),
  message: "Unlock your phone and tap Allow.",
});

/** Welcome > USB > Samsung > phone steps > connect. */
const toConnect: WizardAction[] = [
  { type: "next" },
  { type: "chooseMethod", method: "usb" },
  { type: "chooseBrand", brand: "samsung" },
  { type: "next" },
];

describe("wizard state machine", () => {
  it("goes through the happy path over USB", () => {
    let s = run(toConnect);
    expect(s.step).toBe("connect");
    expect(s.connect).toBe("waiting");
    expect(canGoNext(s)).toBe(false);
    // Next does nothing until the phone is connected.
    expect(wizardReducer(s, { type: "next" })).toBe(s);

    s = run([{ type: "device", status: connected(usbPhone) }], s);
    expect(s.connect).toBe("connected");
    s = run([{ type: "next" }], s);
    expect(s.step).toBe("test");
    expect(s.test).toBe("waiting");
    expect(canGoNext(s)).toBe(false);

    const shot = copied({ id: 7 });
    s = run([{ type: "pipeline", status: pipelineStatus({ lastCopied: shot }) }], s);
    expect(s.test).toBe("copied");
    expect(s.copied).toEqual(shot);
    s = run([{ type: "next" }], s);
    expect(s.step).toBe("done");
    expect(s.testSkipped).toBe(false);
    expect(canGoNext(s)).toBe(false);
  });

  it("goes through the happy path over Wi-Fi with a Huawei phone", () => {
    let s = run([
      { type: "next" },
      { type: "chooseMethod", method: "wifi" },
      { type: "chooseBrand", brand: "huawei" },
      { type: "next" },
    ]);
    expect(s).toMatchObject({ step: "connect", method: "wifi", brand: "huawei" });
    // Over Wi-Fi, a reconnecting phone isn't connected yet.
    s = run(
      [{ type: "device", status: status({ state: "reconnecting", message: "Reconnecting" }) }],
      s,
    );
    expect(s.connect).toBe("reconnecting");
    s = run([{ type: "device", status: connected(wifiPhone) }], s);
    expect(s.connect).toBe("connected");
    s = run(
      [{ type: "next" }, { type: "pipeline", status: pipelineStatus({ lastCopied: copied() }) }],
      s,
    );
    expect(s.test).toBe("copied");
  });

  it("only counts a screenshot newer than the start of the test", () => {
    const old = copied({ id: 3 });
    let s = startWizard(connected(usbPhone), pipelineStatus({ lastCopied: old }));
    s = run(toConnect, s);
    expect(s.connect).toBe("connected");
    s = run([{ type: "next" }], s);
    expect(s.testBaseline).toBe(3);
    // The same old screenshot again: still waiting.
    s = run([{ type: "pipeline", status: pipelineStatus({ lastCopied: old }) }], s);
    expect(s.test).toBe("waiting");
    s = run([{ type: "pipeline", status: pipelineStatus({ lastCopied: copied({ id: 4 }) }) }], s);
    expect(s.test).toBe("copied");
    expect(s.copied?.id).toBe(4);
  });

  it("asks for Allow, then connects", () => {
    let s = run([...toConnect, { type: "device", status: unauthorized }]);
    expect(s.connect).toBe("needs_authorization");
    expect(canGoNext(s)).toBe(false);
    s = run([{ type: "device", status: connected(usbPhone) }], s);
    expect(s.connect).toBe("connected");
  });

  it("spots a phone on the other connection and can switch method", () => {
    let s = run([
      { type: "next" },
      { type: "chooseMethod", method: "wifi" },
      { type: "chooseBrand", brand: "other" },
      { type: "next" },
      { type: "device", status: connected(usbPhone) },
    ]);
    expect(s.connect).toBe("other_transport");
    s = run([{ type: "chooseMethod", method: "usb" }], s);
    // Switching on the connect step stays there and re-checks the phone.
    expect(s.step).toBe("connect");
    expect(s.method).toBe("usb");
    expect(s.connect).toBe("connected");
  });

  it("reports an adb failure and recovers", () => {
    let s = run([
      ...toConnect,
      { type: "device", status: status({ state: "error", message: "adb isn't responding" }) },
    ]);
    expect(s.connect).toBe("error");
    s = run([{ type: "device", status: null }], s);
    expect(s.connect).toBe("waiting");
    s = run([{ type: "device", status: connected(usbPhone) }], s);
    expect(s.connect).toBe("connected");
  });

  it("loses the connection on the connect step", () => {
    let s = run([...toConnect, { type: "device", status: connected(usbPhone) }]);
    s = run([{ type: "device", status: status() }], s);
    expect(s.connect).toBe("waiting");
    expect(canGoNext(s)).toBe(false);
  });

  it("shows a pipeline error during the test, then recovers", () => {
    let s = run([...toConnect, { type: "device", status: connected(usbPhone) }, { type: "next" }]);
    s = run(
      [{ type: "pipeline", status: pipelineStatus({ lastError: "Couldn't read the folder." }) }],
      s,
    );
    expect(s.test).toBe("error");
    expect(s.testError).toBe("Couldn't read the folder.");
    s = run([{ type: "pipeline", status: pipelineStatus() }], s);
    expect(s.test).toBe("waiting");
    expect(s.testError).toBeNull();
    // A screenshot arriving after an error still counts.
    s = run([{ type: "pipeline", status: pipelineStatus({ lastError: "x" }) }], s);
    s = run([{ type: "pipeline", status: pipelineStatus({ lastCopied: copied() }) }], s);
    expect(s.test).toBe("copied");
  });

  it("times out, retries and can still succeed", () => {
    let s = run([...toConnect, { type: "device", status: connected(usbPhone) }, { type: "next" }]);
    s = run([{ type: "timeout" }], s);
    expect(s.test).toBe("timeout");
    // A timeout stays until Try again, even if the pipeline reports in.
    s = run([{ type: "pipeline", status: pipelineStatus() }], s);
    expect(s.test).toBe("timeout");
    s = run([{ type: "retry" }], s);
    expect(s.test).toBe("waiting");
    expect(s.attempt).toBe(1);
    s = run([{ type: "pipeline", status: pipelineStatus({ lastCopied: copied() }) }], s);
    expect(s.test).toBe("copied");
    // Timeouts and retries do nothing once copied.
    expect(run([{ type: "timeout" }, { type: "retry" }], s)).toEqual(s);
  });

  it("can skip the test", () => {
    let s = run([...toConnect, { type: "device", status: connected(usbPhone) }, { type: "next" }]);
    s = run([{ type: "skipTest" }], s);
    expect(s.step).toBe("done");
    expect(s.testSkipped).toBe(true);
    // Back from Done after skipping waits for a new screenshot again.
    s = run([{ type: "back" }], s);
    expect(s).toMatchObject({ step: "test", test: "waiting", testSkipped: false });
  });

  it("goes back through every step", () => {
    let s = run([
      ...toConnect,
      { type: "device", status: connected(usbPhone) },
      { type: "next" },
      { type: "pipeline", status: pipelineStatus({ lastCopied: copied() }) },
      { type: "next" },
    ]);
    expect(s.step).toBe("done");
    const seen: string[] = [s.step];
    for (let i = 0; i < 7; i++) {
      s = wizardReducer(s, { type: "back" });
      seen.push(s.step);
    }
    expect(seen).toEqual([
      "done",
      "test",
      "connect",
      "phone",
      "brand",
      "method",
      "welcome",
      "welcome",
    ]);
    // The choices are kept, so Next works at once.
    expect(s.method).toBe("usb");
    expect(s.brand).toBe("samsung");
  });

  it("keeps a working test screenshot when going back from Done", () => {
    const s = run([
      ...toConnect,
      { type: "device", status: connected(usbPhone) },
      { type: "next" },
      { type: "pipeline", status: pipelineStatus({ lastCopied: copied({ id: 9 }) }) },
      { type: "next" },
      { type: "back" },
    ]);
    expect(s).toMatchObject({ step: "test", test: "copied" });
    expect(s.copied?.id).toBe(9);
  });

  it("needs a choice before Next on the method and brand steps", () => {
    let s = run([{ type: "next" }]);
    expect(s.step).toBe("method");
    expect(canGoNext(s)).toBe(false);
    s = run([{ type: "chooseMethod", method: "usb" }, { type: "back" }], s);
    expect(s.step).toBe("method");
    expect(canGoNext(s)).toBe(true);
    s = run([{ type: "next" }], s);
    expect(s.step).toBe("brand");
    s = run([{ type: "chooseBrand", brand: "other" }, { type: "back" }, { type: "next" }], s);
    expect(s.step).toBe("phone");
  });

  it("ignores test actions outside the test step", () => {
    const s = run([{ type: "next" }]);
    expect(run([{ type: "timeout" }, { type: "retry" }, { type: "skipTest" }], s)).toEqual(s);
    expect(wizardReducer(initialWizardState, { type: "back" })).toBe(initialWizardState);
  });
});

describe("connectStateFor", () => {
  it("maps the core's status to the wizard's", () => {
    expect(connectStateFor(null, "usb")).toBe("waiting");
    expect(connectStateFor(status(), "usb")).toBe("waiting");
    expect(connectStateFor(connected(usbPhone), "usb")).toBe("connected");
    expect(connectStateFor(connected(usbPhone), "wifi")).toBe("other_transport");
    expect(connectStateFor(connected(wifiPhone), "wifi")).toBe("connected");
    expect(connectStateFor(connected(wifiPhone), "usb")).toBe("other_transport");
    expect(connectStateFor(unauthorized, "usb")).toBe("needs_authorization");
    expect(connectStateFor(status({ state: "error" }), "usb")).toBe("error");
    expect(connectStateFor(status({ state: "reconnecting" }), "usb")).toBe("waiting");
    // Two phones: a ready one over the chosen connection wins.
    const both = status({
      state: "connected",
      devices: [usbPhone, wifiPhone],
      active: usbPhone,
    });
    expect(connectStateFor(both, "wifi")).toBe("connected");
  });
});

describe("wizard: iPhone", () => {
  it("goes welcome, method, iphone, test, done and back", () => {
    let s = wizardReducer(initialWizardState, { type: "next" });
    s = wizardReducer(s, { type: "chooseMethod", method: "iphone" });
    expect(s.step).toBe("iphone");
    expect(canGoNext(s)).toBe(true);
    s = wizardReducer(s, { type: "next" });
    expect(s.step).toBe("test");
    s = wizardReducer(s, { type: "skipTest" });
    expect(s.step).toBe("done");
    s = wizardReducer(s, { type: "back" });
    expect(s.step).toBe("test");
    s = wizardReducer(s, { type: "back" });
    expect(s.step).toBe("iphone");
    s = wizardReducer(s, { type: "back" });
    expect(s.step).toBe("method");
  });

  it("has its own step list", () => {
    expect(stepsFor("iphone")).toEqual(["welcome", "method", "iphone", "test", "done"]);
    expect(stepsFor("usb")).toBe(STEPS);
    expect(stepsFor(null)).toBe(STEPS);
    expect(previousStep("test", "iphone")).toBe("iphone");
    expect(previousStep("test", "usb")).toBe("connect");
  });
});
