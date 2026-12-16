import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { SetupWizard } from "./SetupWizard";
import type { DeviceStatus, IphoneStatus, PipelineStatus, WifiStatus } from "@/lib/api";
import {
  connected,
  copied,
  iphonePairing,
  iphoneStatus,
  listening,
  phone,
  pipelineStatus,
  savedPhone,
  status,
  wifiStatus,
} from "@/test/fixtures";

interface Props {
  device?: DeviceStatus | null;
  pipeline?: PipelineStatus | null;
  wifi?: WifiStatus | null;
  busy?: boolean;
  iphone?: IphoneStatus | null;
  iphoneEnabled?: boolean;
}

const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke }));

function setup(props: Props = {}) {
  const handlers = {
    onFinish: vi.fn(),
    onPair: vi.fn(),
    onConnectSaved: vi.fn(),
    onResume: vi.fn(),
    onHelp: vi.fn(),
    onEnableIphone: vi.fn(),
  };
  const view = (p: Props) => (
    <SetupWizard
      device={p.device === undefined ? status() : p.device}
      pipeline={p.pipeline === undefined ? pipelineStatus() : p.pipeline}
      wifi={p.wifi === undefined ? wifiStatus() : p.wifi}
      busy={p.busy ?? false}
      iphone={p.iphone === undefined ? iphoneStatus() : p.iphone}
      iphoneEnabled={p.iphoneEnabled ?? false}
      settingsBusy={false}
      shortcutUrl=""
      testTimeoutMs={1000}
      {...handlers}
    />
  );
  const result = render(view(props));
  return { ...handlers, rerender: (p: Props) => result.rerender(view({ ...props, ...p })) };
}

function step() {
  return screen.getByTestId("setup-wizard").getAttribute("data-step");
}

function click(name: string | RegExp) {
  fireEvent.click(screen.getByRole("button", { name }));
}

/** Welcome > method > brand > phone steps. */
function toPhoneSteps(method: "USB cable" | "Wi-Fi", brand: string | RegExp) {
  click("Get started");
  click(new RegExp(`^${method}`));
  click(brand);
}

afterEach(() => {
  invoke.mockReset();
  vi.useRealTimers();
});

describe("SetupWizard", () => {
  it("starts with a welcome and the progress", () => {
    setup();
    expect(step()).toBe("welcome");
    expect(screen.getByRole("heading", { name: "Welcome to ShotHop" })).toBeInTheDocument();
    expect(screen.getByTestId("wizard-progress")).toHaveTextContent("Step 1 of 7");
    expect(screen.queryByRole("button", { name: "Back" })).not.toBeInTheDocument();
  });

  it("can be skipped from any step", () => {
    const { onFinish } = setup();
    click("Skip setup");
    expect(onFinish).toHaveBeenCalledOnce();
    click("Get started");
    click("Skip setup");
    expect(onFinish).toHaveBeenCalledTimes(2);
  });

  it("offers USB and Wi-Fi, then the phone brands", () => {
    setup();
    click("Get started");
    expect(screen.getByRole("heading", { name: "How will your phone connect?" })).toHaveFocus();
    expect(screen.getByRole("button", { name: "Next" })).toBeDisabled();
    click(/^Wi-Fi/);
    expect(step()).toBe("brand");
    expect(screen.getByRole("button", { name: /^Samsung/ })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /^Huawei/ })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /^Another Android phone/ })).toBeInTheDocument();
    expect(screen.getByText(/HarmonyOS NEXT/)).toBeInTheDocument();
    click("Back");
    expect(screen.getByRole("button", { name: /^Wi-Fi/ })).toHaveAttribute("aria-pressed", "true");
  });

  it("shows Samsung USB steps with pictures", () => {
    setup();
    toPhoneSteps("USB cable", /^Samsung/);
    expect(screen.getByRole("heading", { name: "Set up your Samsung" })).toBeInTheDocument();
    const steps = screen.getByTestId("phone-steps");
    expect(steps).toHaveTextContent("Software information");
    expect(steps).toHaveTextContent("USB debugging");
    expect(steps).toHaveTextContent("Allow USB debugging?");
    expect(
      screen.getByRole("img", { name: "Samsung Developer options with USB debugging on" }),
    ).toBeInTheDocument();
  });

  it("shows Huawei steps for USB and Wi-Fi", () => {
    setup();
    toPhoneSteps("USB cable", /^Huawei/);
    const steps = screen.getByTestId("phone-steps");
    expect(steps).toHaveTextContent("System & updates > Developer options");
    expect(steps).toHaveTextContent("Allow ADB debugging in charge only mode");
    expect(steps).toHaveTextContent("Transfer files");
    click("Back");
    click("Back");
    click(/^Wi-Fi/);
    click(/^Huawei/);
    expect(screen.getByTestId("phone-steps")).toHaveTextContent("Use cable once");
  });

  it("shows other Android steps", () => {
    setup();
    toPhoneSteps("Wi-Fi", /^Another Android phone/);
    expect(
      screen.getByRole("heading", { name: "Set up your Another Android phone" }),
    ).toBeVisible();
    expect(screen.getByTestId("phone-steps")).toHaveTextContent("Wireless debugging");
  });

  it("waits for a USB phone, asks for Allow, then lets you go on", () => {
    const { rerender, onHelp } = setup();
    toPhoneSteps("USB cable", /^Samsung/);
    click("Next");
    expect(screen.getByTestId("wizard-connect")).toHaveAttribute("data-connect", "waiting");
    expect(screen.getByRole("button", { name: "Next" })).toBeDisabled();
    click("Having trouble?");
    expect(onHelp).toHaveBeenCalledWith("not_found");

    rerender({
      device: status({
        state: "needs_authorization",
        devices: [phone({ state: "unauthorized" })],
        active: phone({ state: "unauthorized" }),
      }),
    });
    expect(screen.getByTestId("wizard-connect")).toHaveTextContent("Allow USB debugging?");
    click("Having trouble?");
    expect(onHelp).toHaveBeenLastCalledWith("unauthorized");

    rerender({ device: connected() });
    expect(screen.getByTestId("wizard-connected")).toHaveTextContent(
      "Connected to SM S918B over USB.",
    );
    expect(screen.getByRole("button", { name: "Next" })).toBeEnabled();
  });

  it("pairs over Wi-Fi or connects a saved phone", () => {
    const { onPair, onConnectSaved } = setup({
      wifi: wifiStatus({ savedPhones: [savedPhone()] }),
    });
    toPhoneSteps("Wi-Fi", /^Samsung/);
    click("Next");
    click("Pair over Wi-Fi...");
    expect(onPair).toHaveBeenCalledOnce();
    click("Connect to SM S918B");
    expect(onConnectSaved).toHaveBeenCalledWith("R5CT1234ABC");
  });

  it("offers the other connection when the phone uses it", () => {
    const { rerender } = setup();
    toPhoneSteps("Wi-Fi", /^Samsung/);
    click("Next");
    rerender({ device: connected() });
    expect(screen.getByTestId("wizard-connect")).toHaveAttribute("data-connect", "other_transport");
    click("Use USB instead");
    expect(screen.getByTestId("wizard-connected")).toHaveTextContent("over USB");
  });

  it("shows adb errors on the connect step", () => {
    setup({ device: status({ state: "error", message: "adb isn't responding." }) });
    toPhoneSteps("USB cable", /^Samsung/);
    click("Next");
    expect(screen.getByTestId("wizard-connect")).toHaveTextContent("adb isn't responding.");
  });

  it("confirms the test screenshot reached the clipboard and pastes it", () => {
    const { rerender, onFinish } = setup({ device: connected() });
    toPhoneSteps("USB cable", /^Samsung/);
    click("Next");
    click("Next");
    expect(screen.getByRole("heading", { name: "Take a screenshot now" })).toBeInTheDocument();
    expect(screen.getByText(/Power/)).toBeInTheDocument();
    expect(screen.getByTestId("wizard-test")).toHaveTextContent("Waiting for a new screenshot");
    expect(screen.getByRole("button", { name: "Next" })).toBeDisabled();

    rerender({ device: connected(), pipeline: pipelineStatus({ lastCopied: copied() }) });
    expect(screen.getByTestId("wizard-copied")).toHaveTextContent(
      "Screenshot_20261212-101010.png is on your clipboard",
    );
    expect(screen.getByRole("img", { name: /Preview of/ })).toBeInTheDocument();

    const box = screen.getByTestId("paste-check");
    fireEvent.paste(box, {
      clipboardData: { items: [{ kind: "file", type: "image/png" }] },
    });
    expect(box).toHaveAttribute("data-pasted", "image");
    expect(box).toHaveTextContent("It works!");
    fireEvent.paste(box, { clipboardData: { items: [{ kind: "string", type: "text/plain" }] } });
    expect(box).toHaveAttribute("data-pasted", "other");

    click("Next");
    expect(step()).toBe("done");
    expect(screen.getByTestId("wizard-done")).toHaveTextContent("ShotHop works with your phone.");
    click("Finish");
    expect(onFinish).toHaveBeenCalledOnce();
  });

  it("asks to resume when copying is paused", () => {
    const { onResume } = setup({ device: connected(), pipeline: pipelineStatus({ paused: true }) });
    toPhoneSteps("USB cable", /^Samsung/);
    click("Next");
    click("Next");
    click("Resume copying");
    expect(onResume).toHaveBeenCalledOnce();
  });

  it("offers help when no screenshot arrives in time, and retries", () => {
    vi.useFakeTimers();
    const { onHelp } = setup({ device: connected() });
    toPhoneSteps("USB cable", /^Samsung/);
    click("Next");
    click("Next");
    act(() => vi.advanceTimersByTime(1000));
    expect(screen.getByTestId("wizard-test")).toHaveAttribute("data-test", "timeout");
    click("Get help");
    expect(onHelp).toHaveBeenCalledWith("not_copied");
    click("Try again");
    expect(screen.getByTestId("wizard-test")).toHaveAttribute("data-test", "waiting");
    act(() => vi.advanceTimersByTime(1000));
    expect(screen.getByTestId("wizard-test")).toHaveAttribute("data-test", "timeout");
  });

  it("shows a pipeline error during the test", () => {
    const { rerender } = setup({ device: connected() });
    toPhoneSteps("USB cable", /^Samsung/);
    click("Next");
    click("Next");
    rerender({
      device: connected(),
      pipeline: pipelineStatus({ lastError: "Couldn't read the screenshot folders." }),
    });
    expect(screen.getByTestId("wizard-test")).toHaveTextContent(
      "Couldn't read the screenshot folders.",
    );
  });

  it("can skip the test and says so at the end", () => {
    setup({ device: connected() });
    toPhoneSteps("Wi-Fi", /^Samsung/);
    click("Next");
    // A USB phone while Wi-Fi was chosen: switch, then go on.
    click("Use USB instead");
    click("Next");
    click("Skip this step");
    expect(screen.getByTestId("wizard-done")).toHaveTextContent("You skipped the test.");
    expect(screen.queryByRole("button", { name: "Skip setup" })).not.toBeInTheDocument();
  });

  it("reminds Wi-Fi users about Wireless debugging at the end", () => {
    const wifiPhone = phone({ serial: "192.168.1.20:5555", transport: "wifi" });
    setup({ device: connected(wifiPhone) });
    toPhoneSteps("Wi-Fi", /^Samsung/);
    click("Next");
    click("Next");
    click("Skip this step");
    expect(screen.getByTestId("wizard-done")).toHaveTextContent("turn off Wireless debugging");
  });
});

describe("SetupWizard: iPhone", () => {
  it("offers iPhone as a third choice and skips the Android steps", () => {
    const { onEnableIphone, onHelp } = setup();
    click("Get started");
    expect(screen.getByRole("button", { name: /^USB cable/ })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /^Wi-Fi/ })).toBeInTheDocument();
    click(/^iPhone/);
    expect(step()).toBe("iphone");
    expect(screen.getByRole("heading", { name: "Set up your iPhone" })).toBeInTheDocument();
    expect(screen.getByTestId("wizard-progress")).toHaveTextContent("Step 3 of 5");
    // Off at first: one button turns it on.
    expect(screen.getByTestId("iphone-setup")).toHaveAttribute("data-state", "off");
    click("Turn on Receive from iPhone");
    expect(onEnableIphone).toHaveBeenCalledOnce();
    click("iPhone not sending?");
    expect(onHelp).toHaveBeenCalledWith("iphone");
  });

  it("shows the setup steps once the receiver listens, then tests with Back Tap", () => {
    invoke.mockImplementation((command: string) =>
      command === "get_iphone_pairing"
        ? Promise.resolve(iphonePairing())
        : Promise.reject(`unexpected ${command}`),
    );
    const { rerender } = setup();
    click("Get started");
    click(/^iPhone/);
    rerender({ iphone: listening(), iphoneEnabled: true });
    expect(screen.getByTestId("shortcut-guide")).toHaveTextContent("You build the shortcut once");
    expect(screen.getByText(/Back Tap/)).toBeInTheDocument();
    click("Next");
    expect(step()).toBe("test");
    expect(screen.getByTestId("wizard-progress")).toHaveTextContent("Step 4 of 5");
    expect(screen.getByTestId("wizard-test")).toHaveTextContent("double-tap the back");
    // An iPhone screenshot counts like any other.
    rerender({
      iphone: listening(),
      iphoneEnabled: true,
      pipeline: pipelineStatus({ lastCopied: copied({ id: 9, device: "iPhone 14 Pro" }) }),
    });
    expect(screen.getByTestId("wizard-test")).toHaveAttribute("data-test", "copied");
    click("Next");
    expect(step()).toBe("done");
    expect(screen.getByTestId("wizard-done")).toHaveTextContent("Receive from iPhone");
    click("Back");
    click("Back");
    expect(step()).toBe("iphone");
    click("Back");
    expect(step()).toBe("method");
  });
});
