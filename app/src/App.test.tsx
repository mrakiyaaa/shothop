import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import App from "./App";
import type {
  AppSettings,
  DeviceStatus,
  PipelineStatus,
  ScreenshotCopied,
  SettingsView,
  WifiStatus,
} from "@/lib/api";
import {
  connected,
  copied,
  iphonePairing,
  iphoneStatus,
  listening,
  phone,
  pipelineStatus,
  savedPhone,
  settingsView,
  status,
  wifiStatus,
} from "@/test/fixtures";

const invoke = vi.hoisted(() => vi.fn());
const listen = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke }));
vi.mock("@tauri-apps/api/event", () => ({ listen }));

type Handler = (event: { payload: unknown }) => void;

const samsung = phone();
const huawei = phone({ serial: "HW1", model: "ELS NX9" });
const twoPhones = status({
  state: "connected",
  devices: [samsung, huawei],
  active: samsung,
  message: "Connected to SM S918B over USB.",
});

/** The latest listener for each event name. */
let handlers: Record<string, Handler> = {};
const unlisten = vi.fn();

/** Answers each command; a function value is called with the command's arguments. */
function answer(custom: Record<string, unknown>) {
  const replies: Record<string, unknown> = {
    get_pipeline_status: pipelineStatus(),
    get_wifi_status: wifiStatus(),
    get_history: [],
    get_settings: settingsView(),
    take_shell_requests: { action: null, error: null, wifiReminder: false },
    get_iphone_status: iphoneStatus(),
    get_update_status: {
      state: "idle",
      currentVersion: "0.1.0-beta.1",
      dismissed: false,
      skipped: false,
      autoCheck: true,
    },
    ...custom,
  };
  invoke.mockImplementation((command: string, args?: unknown) => {
    if (!(command in replies)) return Promise.reject(`unexpected command ${command}`);
    const reply = replies[command];
    return typeof reply === "function" ? reply(args) : Promise.resolve(reply);
  });
}

function emit(payload: DeviceStatus) {
  act(() => handlers["device-status"]?.({ payload }));
}

function emitPipeline(payload: PipelineStatus) {
  act(() => handlers["pipeline-status"]?.({ payload }));
}

function emitWifi(payload: WifiStatus) {
  act(() => handlers["wifi-status"]?.({ payload }));
}

function emitCopied(payload: ScreenshotCopied) {
  act(() => handlers["screenshot-copied"]?.({ payload }));
}

function emitShell(event: "shell-action" | "shell-error", payload: string) {
  act(() => handlers[event]?.({ payload }));
}

const version = { adb: "1.0.41", platformTools: "37.0.3-16887417" };

describe("App", () => {
  beforeEach(() => {
    invoke.mockReset();
    listen.mockReset();
    unlisten.mockReset();
    handlers = {};
    listen.mockImplementation((event: string, h: Handler) => {
      handlers[event] = h;
      return Promise.resolve(unlisten);
    });
  });

  it("renders the adb version", async () => {
    answer({ adb_version: version, get_status: status() });
    render(<App />);
    expect(await screen.findByTestId("adb-version")).toHaveTextContent(
      "1.0.41 (Platform-Tools 37.0.3-16887417)",
    );
  });

  it("renders the version without a Platform-Tools release", async () => {
    answer({ adb_version: { adb: "1.0.39", platformTools: null }, get_status: status() });
    render(<App />);
    expect(await screen.findByTestId("adb-version")).toHaveTextContent(/^1\.0\.39$/);
  });

  it("shows the error when adb can't run", async () => {
    answer({
      adb_version: () => Promise.reject("could not start the bundled adb: not found"),
      get_status: status(),
    });
    render(<App />);
    expect(
      await screen.findByText("Could not run adb: could not start the bundled adb: not found"),
    ).toBeInTheDocument();
  });

  it("starts from get_status and follows device-status events", async () => {
    answer({ adb_version: version, get_status: status() });
    render(<App />);

    expect(await screen.findByText("No phone connected")).toBeInTheDocument();
    expect(listen).toHaveBeenCalledWith("device-status", expect.any(Function));

    emit(connected());
    expect(screen.getByTestId("status-card")).toHaveAttribute("data-state", "connected");
    expect(screen.getByTestId("status-title")).toHaveTextContent("SM S918B");

    emit(status());
    expect(screen.getByTestId("status-card")).toHaveAttribute("data-state", "waiting");
  });

  it("ignores a get_status reply that arrives after a newer event", async () => {
    let reply: (s: DeviceStatus) => void = () => {};
    answer({
      adb_version: version,
      get_status: () => new Promise<DeviceStatus>((resolve) => (reply = resolve)),
    });
    render(<App />);
    await waitFor(() => expect(handlers["device-status"]).toBeDefined());

    emit(connected());
    await act(async () => reply(status()));

    expect(screen.getByTestId("status-card")).toHaveAttribute("data-state", "connected");
  });

  it("hides the picker with one phone", async () => {
    answer({ adb_version: version, get_status: connected() });
    render(<App />);
    expect(await screen.findByText("SM S918B")).toBeInTheDocument();
    expect(screen.queryByLabelText("Phone to use")).not.toBeInTheDocument();
  });

  it("shows the picker with two phones and selects the chosen one", async () => {
    const select = vi.fn((args: { serial: string }) =>
      Promise.resolve({
        ...twoPhones,
        active: args.serial === huawei.serial ? huawei : samsung,
        message: "Connected to ELS NX9 over USB.",
      }),
    );
    answer({ adb_version: version, get_status: twoPhones, select_device: select });
    render(<App />);

    const picker = await screen.findByLabelText("Phone to use");
    expect(picker).toHaveValue(samsung.serial);

    fireEvent.change(picker, { target: { value: huawei.serial } });

    await waitFor(() => expect(screen.getByTestId("status-title")).toHaveTextContent("ELS NX9"));
    expect(select).toHaveBeenCalledWith({ serial: huawei.serial });
    expect(screen.getByLabelText("Phone to use")).toHaveValue(huawei.serial);
  });

  it("shows why a selection failed", async () => {
    answer({
      adb_version: version,
      get_status: twoPhones,
      select_device: () => Promise.reject("that phone (HW1) is no longer connected"),
    });
    render(<App />);

    fireEvent.change(await screen.findByLabelText("Phone to use"), {
      target: { value: huawei.serial },
    });

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "that phone (HW1) is no longer connected",
    );

    // The next status from the core clears the stale error.
    emit(connected());
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  it("stops listening when unmounted", async () => {
    answer({ adb_version: version, get_status: status() });
    const { unmount } = render(<App />);
    await screen.findByText("No phone connected");
    unmount();
    // The device, pipeline, Wi-Fi, history, two tray, the reminder, the update and the
    // iPhone listeners all stop.
    await waitFor(() => expect(unlisten).toHaveBeenCalledTimes(9));
  });

  it("offers an update and installs only after Update now and Restart now", async () => {
    const update = { version: "0.2.0", notes: "- Faster", critical: null };
    const offer = {
      state: "available",
      update,
      currentVersion: "0.1.0-beta.1",
      dismissed: false,
      skipped: false,
      autoCheck: true,
    };
    answer({
      adb_version: version,
      get_status: status(),
      download_update: { ...offer, state: "ready" },
      restart_to_update: { ...offer, state: "installing" },
      dismiss_update: { ...offer, dismissed: true },
      skip_update: { ...offer, dismissed: true, skipped: true },
    });
    render(<App />);
    await screen.findByText("No phone connected");
    expect(screen.queryByTestId("update-banner")).not.toBeInTheDocument();
    act(() => handlers["update-status"]?.({ payload: offer }));
    expect(screen.getByTestId("update-banner")).toHaveTextContent("ShotHop 0.2.0 is available");
    expect(invoke).not.toHaveBeenCalledWith("download_update");
    fireEvent.click(screen.getByRole("button", { name: "Later" }));
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("dismiss_update"));
    await waitFor(() => expect(screen.queryByTestId("update-banner")).not.toBeInTheDocument());
    // A later status (24 hours on) offers it again.
    act(() => handlers["update-status"]?.({ payload: offer }));
    fireEvent.click(screen.getByRole("button", { name: "Update now" }));
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("download_update"));
    // Progress arrives as events.
    act(() =>
      handlers["update-status"]?.({ payload: { ...offer, state: "downloading", percent: 60 } }),
    );
    expect(screen.getByRole("progressbar")).toHaveAttribute("value", "60");
    act(() => handlers["update-status"]?.({ payload: { ...offer, state: "ready" } }));
    expect(invoke).not.toHaveBeenCalledWith("restart_to_update");
    fireEvent.click(screen.getByRole("button", { name: "Restart now" }));
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("restart_to_update"));
    await waitFor(() =>
      expect(screen.getByTestId("update-banner")).toHaveTextContent("Installing ShotHop 0.2.0"),
    );
  });

  it("skips a version from What's new", async () => {
    const update = { version: "0.2.0", notes: "- Faster", critical: null };
    const offer = {
      state: "available",
      update,
      currentVersion: "0.1.0-beta.1",
      dismissed: false,
      skipped: false,
      autoCheck: true,
    };
    answer({
      adb_version: version,
      get_status: status(),
      get_update_status: offer,
      skip_update: { ...offer, dismissed: true, skipped: true },
    });
    render(<App />);
    fireEvent.click(await screen.findByRole("button", { name: "What's new" }));
    fireEvent.click(screen.getByRole("button", { name: "Skip this version" }));
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("skip_update"));
    await waitFor(() => expect(screen.queryByTestId("update-banner")).not.toBeInTheDocument());
  });

  it("shows the last copied screenshot and follows pipeline-status events", async () => {
    answer({
      adb_version: version,
      get_status: connected(),
      get_pipeline_status: pipelineStatus({ lastCopied: copied({ file: "first.png" }) }),
    });
    render(<App />);
    await waitFor(() => expect(screen.getByTestId("last-copied")).toHaveTextContent("first.png"));
    expect(listen).toHaveBeenCalledWith("pipeline-status", expect.any(Function));

    emitPipeline(pipelineStatus({ lastCopied: copied({ file: "second.png" }) }));
    expect(screen.getByTestId("last-copied")).toHaveTextContent("second.png");
  });

  it("pauses and resumes copying", async () => {
    const setPaused = vi.fn((args: { paused: boolean }) =>
      Promise.resolve(pipelineStatus({ paused: args.paused })),
    );
    answer({ adb_version: version, get_status: connected(), set_paused: setPaused });
    render(<App />);

    const pause = await screen.findByRole("button", { name: "Pause" });
    await waitFor(() => expect(pause).toBeEnabled());
    fireEvent.click(pause);
    expect(await screen.findByRole("button", { name: "Resume" })).toBeInTheDocument();
    expect(screen.getByTestId("paused-note")).toBeInTheDocument();
    expect(setPaused).toHaveBeenLastCalledWith({ paused: true });

    fireEvent.click(screen.getByRole("button", { name: "Resume" }));
    expect(await screen.findByRole("button", { name: "Pause" })).toBeInTheDocument();
    expect(setPaused).toHaveBeenLastCalledWith({ paused: false });
    expect(screen.queryByTestId("paused-note")).not.toBeInTheDocument();
  });

  it("shows why pausing failed", async () => {
    answer({
      adb_version: version,
      get_status: connected(),
      set_paused: () => Promise.reject("ShotHop is shutting down"),
    });
    render(<App />);
    const pause = await screen.findByRole("button", { name: "Pause" });
    await waitFor(() => expect(pause).toBeEnabled());
    fireEvent.click(pause);
    expect(await screen.findByTestId("pipeline-command-error")).toHaveTextContent(
      "ShotHop is shutting down",
    );

    // A newer status from the core clears it.
    emitPipeline(pipelineStatus());
    expect(screen.queryByTestId("pipeline-command-error")).not.toBeInTheDocument();
  });

  it("shows pipeline problems from the core", async () => {
    answer({ adb_version: version, get_status: connected() });
    render(<App />);
    await screen.findByText("SM S918B");
    emitPipeline(pipelineStatus({ lastError: "Couldn't check the phone for new screenshots" }));
    expect(screen.getByTestId("pipeline-error")).toHaveTextContent(
      "Couldn't check the phone for new screenshots",
    );
  });

  it("follows wifi-status events and lists saved phones", async () => {
    answer({ adb_version: version, get_status: status() });
    render(<App />);
    await screen.findByText("No phone connected");
    expect(screen.queryByTestId("saved-phones")).not.toBeInTheDocument();
    emitWifi(wifiStatus({ savedPhones: [savedPhone()] }));
    expect(screen.getByTestId("saved-phones")).toHaveTextContent("SM S918B");
  });

  it("switches to Wi-Fi and shows why it couldn't", async () => {
    const setMode = vi.fn(() =>
      Promise.reject(
        "Pair your phone first: choose Pair over Wi-Fi, or plug it in with a USB cable.",
      ),
    );
    answer({ adb_version: version, get_status: status(), set_connection_mode: setMode });
    render(<App />);
    const wifi = await screen.findByRole("button", { name: "Wi-Fi" });
    await waitFor(() => expect(wifi).toBeEnabled());
    fireEvent.click(wifi);
    expect(await screen.findByTestId("wifi-error")).toHaveTextContent("Pair your phone first");
    expect(setMode).toHaveBeenCalledWith({ mode: "wifi" });
  });

  it("switching mode takes the returned status", async () => {
    answer({
      adb_version: version,
      get_status: connected(),
      set_connection_mode: wifiStatus({ mode: "wifi", savedPhones: [savedPhone()] }),
    });
    render(<App />);
    const wifi = await screen.findByRole("button", { name: "Wi-Fi" });
    await waitFor(() => expect(wifi).toBeEnabled());
    fireEvent.click(wifi);
    await waitFor(() => expect(wifi).toHaveAttribute("aria-pressed", "true"));
    expect(screen.getByTestId("saved-phones")).toBeInTheDocument();
  });

  it("connects and forgets saved phones", async () => {
    const connect = vi.fn(() => Promise.resolve("SM S918B"));
    const forget = vi.fn(() => Promise.resolve(wifiStatus()));
    answer({
      adb_version: version,
      get_status: status(),
      get_wifi_status: wifiStatus({ savedPhones: [savedPhone()] }),
      connect_saved_phone: connect,
      forget_phone: forget,
    });
    render(<App />);
    fireEvent.click(await screen.findByRole("button", { name: "Connect" }));
    await waitFor(() => expect(connect).toHaveBeenCalledWith({ id: "R5CT1234ABC" }));
    const forgetButton = screen.getByRole("button", { name: "Forget SM S918B" });
    await waitFor(() => expect(forgetButton).toBeEnabled());
    fireEvent.click(forgetButton);
    await waitFor(() => expect(screen.queryByTestId("saved-phones")).not.toBeInTheDocument());
  });

  it("opens the Pair over Wi-Fi dialog", async () => {
    answer({
      adb_version: version,
      get_status: status(),
      start_qr_pairing: { payload: "WIFI:T:ADB;S:a;P:b;;", svg: "<svg></svg>" },
      cancel_pairing: wifiStatus(),
    });
    render(<App />);
    fireEvent.click(await screen.findByRole("button", { name: "Pair over Wi-Fi" }));
    expect(await screen.findByRole("dialog", { name: "Pair over Wi-Fi" })).toBeInTheDocument();
    expect(await screen.findByTestId("qr-code")).toBeInTheDocument();
  });

  it("shows recent screenshots and adds new ones", async () => {
    answer({
      adb_version: version,
      get_status: connected(),
      get_history: [copied({ id: 1, file: "old.png" })],
    });
    render(<App />);
    await waitFor(() => expect(screen.getAllByTestId("grid-item")).toHaveLength(1));
    emitCopied(copied({ id: 2, file: "new.png" }));
    const items = screen.getAllByTestId("grid-item");
    expect(items).toHaveLength(2);
    expect(items[0]).toHaveAccessibleName(/^Copy new\.png again/);
  });

  it("copies a recent screenshot again and opens its folder", async () => {
    const copyAgain = vi.fn(() => Promise.resolve(copied()));
    const showInFolder = vi.fn(() => Promise.resolve(null));
    answer({
      adb_version: version,
      get_status: connected(),
      get_history: [copied({ id: 5, file: "a.png" })],
      copy_again: copyAgain,
      show_in_folder: showInFolder,
    });
    render(<App />);
    const item = await screen.findByTestId("grid-item");
    fireEvent.click(item);
    await waitFor(() => expect(copyAgain).toHaveBeenCalledWith({ id: 5 }));
    expect(await screen.findByText("Copied a.png again. Press Ctrl+V to paste.")).toBeVisible();
    fireEvent.contextMenu(item);
    await waitFor(() => expect(showInFolder).toHaveBeenCalledWith({ id: 5 }));
  });

  it("shows why copying again failed", async () => {
    answer({
      adb_version: version,
      get_status: connected(),
      get_history: [copied({ id: 5, file: "a.png" })],
      copy_again: () => Promise.reject("The file for a.png is gone."),
    });
    render(<App />);
    fireEvent.click(await screen.findByTestId("grid-item"));
    expect(await screen.findByTestId("grid-error")).toHaveTextContent(
      "The file for a.png is gone.",
    );
  });

  it("opens settings from the gear button and goes back", async () => {
    answer({ adb_version: version, get_status: status() });
    render(<App />);
    fireEvent.click(await screen.findByRole("button", { name: "Settings" }));
    expect(await screen.findByTestId("settings-screen")).toBeInTheDocument();
    expect(await screen.findByText("C:\\Users\\Me\\Pictures\\ShotHop")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Back" }));
    expect(await screen.findByTestId("status-card")).toBeInTheDocument();
  });

  it("settings changes are saved and survive a restart", async () => {
    // A fake core that keeps the settings, like settings.json does.
    let stored: SettingsView = settingsView();
    const update = vi.fn((args: { settings: AppSettings }) => {
      stored = { ...stored, settings: args.settings };
      return Promise.resolve(stored);
    });
    answer({
      adb_version: version,
      get_status: status(),
      get_settings: () => Promise.resolve(stored),
      update_settings: update,
    });
    const first = render(<App />);
    fireEvent.click(await screen.findByRole("button", { name: "Settings" }));
    fireEvent.click(await screen.findByRole("switch", { name: "Play a sound" }));
    await waitFor(() =>
      expect(update).toHaveBeenLastCalledWith({
        settings: expect.objectContaining({ sound: false }) as AppSettings,
      }),
    );
    await waitFor(() => expect(screen.getByRole("button", { name: "50%" })).toBeEnabled());
    fireEvent.click(screen.getByRole("button", { name: "50%" }));
    await waitFor(() =>
      expect(update).toHaveBeenLastCalledWith({
        settings: expect.objectContaining({ sound: false, imageScale: 50 }) as AppSettings,
      }),
    );
    first.unmount();

    render(<App />);
    fireEvent.click(await screen.findByRole("button", { name: "Settings" }));
    expect(await screen.findByRole("switch", { name: "Play a sound" })).not.toBeChecked();
    expect(screen.getByRole("switch", { name: "Show a notification" })).toBeChecked();
    expect(screen.getByRole("button", { name: "50%" })).toHaveAttribute("aria-pressed", "true");
  });

  it("the tray opens settings and the pairing dialog", async () => {
    answer({
      adb_version: version,
      get_status: status(),
      start_qr_pairing: { payload: "WIFI:T:ADB;S:a;P:b;;", svg: "<svg></svg>" },
      cancel_pairing: wifiStatus(),
    });
    render(<App />);
    await screen.findByText("No phone connected");
    await waitFor(() => expect(handlers["shell-action"]).toBeDefined());
    emitShell("shell-action", "settings");
    expect(await screen.findByTestId("settings-screen")).toBeInTheDocument();
    emitShell("shell-action", "pair");
    expect(await screen.findByRole("dialog", { name: "Pair over Wi-Fi" })).toBeInTheDocument();
    expect(screen.getByTestId("status-card")).toBeInTheDocument();
  });

  it("the tray's Check for updates opens Settings at About", async () => {
    answer({ adb_version: version, get_status: status() });
    render(<App />);
    await screen.findByText("No phone connected");
    await waitFor(() => expect(handlers["shell-action"]).toBeDefined());
    emitShell("shell-action", "about");
    expect(await screen.findByRole("heading", { name: "About" })).toBeInTheDocument();
    expect(screen.getByTestId("app-version")).toHaveTextContent("ShotHop 0.1.0-beta.1");
  });

  it("shows errors from the tray", async () => {
    answer({ adb_version: version, get_status: status() });
    render(<App />);
    await screen.findByText("No phone connected");
    await waitFor(() => expect(handlers["shell-error"]).toBeDefined());
    emitShell("shell-error", "Pair your phone first.");
    expect(screen.getByTestId("shell-error")).toHaveTextContent("Pair your phone first.");
  });

  it("opens the screen the tray asked for before the window's page loaded", async () => {
    answer({
      adb_version: version,
      get_status: status(),
      take_shell_requests: { action: "about", error: null, wifiReminder: false },
    });
    render(<App />);
    expect(await screen.findByRole("heading", { name: "About" })).toBeInTheDocument();
    // Asked once, after listening for the tray's events.
    const calls = invoke.mock.calls.filter(([c]) => c === "take_shell_requests");
    expect(calls).toHaveLength(1);
    expect(handlers["shell-action"]).toBeDefined();
    expect(handlers["shell-error"]).toBeDefined();
  });

  it("shows a tray error and the Wi-Fi reminder asked for before the page loaded", async () => {
    answer({
      adb_version: version,
      get_status: status(),
      take_shell_requests: {
        action: null,
        error: "Pair your phone first.",
        wifiReminder: true,
      },
    });
    render(<App />);
    expect(await screen.findByTestId("wifi-reminder")).toBeInTheDocument();
    expect(screen.getByTestId("shell-error")).toHaveTextContent("Pair your phone first.");
  });

  it("disconnects a Wi-Fi phone from the status card", async () => {
    const setMode = vi.fn(() => Promise.resolve(wifiStatus({ mode: "usb" })));
    const wifiPhone = phone({ serial: "192.168.1.20:41235", transport: "wifi" });
    answer({
      adb_version: version,
      get_status: connected(wifiPhone),
      get_wifi_status: wifiStatus({ mode: "wifi", savedPhones: [savedPhone()] }),
      set_connection_mode: setMode,
    });
    render(<App />);
    fireEvent.click(await screen.findByRole("button", { name: "Disconnect Wi-Fi" }));
    await waitFor(() => expect(setMode).toHaveBeenCalledWith({ mode: "usb" }));
  });

  it("runs the setup wizard on first start and remembers when it's skipped", async () => {
    let stored: SettingsView = settingsView({ setupDone: false });
    const update = vi.fn((args: { settings: AppSettings }) => {
      stored = { ...stored, settings: args.settings };
      return Promise.resolve(stored);
    });
    answer({
      adb_version: version,
      get_status: status(),
      get_settings: () => Promise.resolve(stored),
      update_settings: update,
    });
    const first = render(<App />);
    expect(await screen.findByTestId("setup-wizard")).toBeInTheDocument();
    expect(screen.queryByTestId("status-card")).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Skip setup" }));
    expect(await screen.findByTestId("status-card")).toBeInTheDocument();
    await waitFor(() =>
      expect(update).toHaveBeenCalledWith({
        settings: expect.objectContaining({ setupDone: true }) as AppSettings,
      }),
    );
    first.unmount();

    // The next start goes straight to the main window.
    render(<App />);
    expect(await screen.findByTestId("status-card")).toBeInTheDocument();
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("get_settings"));
    expect(screen.queryByTestId("setup-wizard")).not.toBeInTheDocument();
  });

  it("finishes the wizard with a test screenshot", async () => {
    const update = vi.fn((args: { settings: AppSettings }) =>
      Promise.resolve({ ...settingsView(), settings: args.settings }),
    );
    answer({
      adb_version: version,
      get_status: connected(),
      get_settings: settingsView({ setupDone: false }),
      update_settings: update,
    });
    render(<App />);
    fireEvent.click(await screen.findByRole("button", { name: "Get started" }));
    fireEvent.click(screen.getByRole("button", { name: /^USB cable/ }));
    fireEvent.click(screen.getByRole("button", { name: /^Samsung/ }));
    fireEvent.click(screen.getByRole("button", { name: "Next" }));
    expect(await screen.findByTestId("wizard-connected")).toHaveTextContent("SM S918B");
    fireEvent.click(screen.getByRole("button", { name: "Next" }));
    await waitFor(() => expect(handlers["pipeline-status"]).toBeDefined());
    emitPipeline(pipelineStatus({ lastCopied: copied({ id: 5 }) }));
    expect(await screen.findByTestId("wizard-copied")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Next" }));
    fireEvent.click(screen.getByRole("button", { name: "Finish" }));
    expect(await screen.findByTestId("status-card")).toBeInTheDocument();
    await waitFor(() =>
      expect(update).toHaveBeenCalledWith({
        settings: expect.objectContaining({ setupDone: true }) as AppSettings,
      }),
    );
  });

  it("keeps the wizard's place while its help is open", async () => {
    answer({
      adb_version: version,
      get_status: status(),
      get_settings: settingsView({ setupDone: false }),
    });
    render(<App />);
    fireEvent.click(await screen.findByRole("button", { name: "Get started" }));
    fireEvent.click(screen.getByRole("button", { name: /^USB cable/ }));
    fireEvent.click(screen.getByRole("button", { name: /^Huawei/ }));
    fireEvent.click(screen.getByRole("button", { name: "Next" }));
    fireEvent.click(screen.getByRole("button", { name: "Having trouble?" }));
    expect(await screen.findByTestId("help-screen")).toBeInTheDocument();
    expect(screen.getByTestId("setup-wizard").parentElement).not.toBeVisible();
    fireEvent.click(screen.getByRole("button", { name: "Back" }));
    expect(screen.getByTestId("setup-wizard")).toHaveAttribute("data-step", "connect");
    expect(screen.getByTestId("setup-wizard")).toBeVisible();
  });

  it("the tray's Pair new phone opens over the wizard", async () => {
    answer({
      adb_version: version,
      get_status: status(),
      get_settings: settingsView({ setupDone: false }),
      start_qr_pairing: { payload: "WIFI:T:ADB;S:a;P:b;;", svg: "<svg></svg>" },
      cancel_pairing: wifiStatus(),
    });
    render(<App />);
    expect(await screen.findByTestId("setup-wizard")).toBeInTheDocument();
    await waitFor(() => expect(handlers["shell-action"]).toBeDefined());
    emitShell("shell-action", "pair");
    expect(await screen.findByRole("dialog", { name: "Pair over Wi-Fi" })).toBeInTheDocument();
    expect(screen.getByTestId("setup-wizard")).toBeInTheDocument();
  });

  it("runs setup again from Settings and returns there", async () => {
    const update = vi.fn();
    answer({ adb_version: version, get_status: status(), update_settings: update });
    render(<App />);
    fireEvent.click(await screen.findByRole("button", { name: "Settings" }));
    fireEvent.click(await screen.findByRole("button", { name: "Run setup again" }));
    expect(screen.getByTestId("setup-wizard")).toHaveAttribute("data-step", "welcome");
    fireEvent.click(screen.getByRole("button", { name: "Skip setup" }));
    expect(await screen.findByTestId("settings-screen")).toBeInTheDocument();
    // Setup was already done: nothing to save.
    expect(update).not.toHaveBeenCalled();
  });

  it("opens help from the main window", async () => {
    answer({ adb_version: version, get_status: status() });
    render(<App />);
    fireEvent.click(await screen.findByRole("button", { name: "Help" }));
    expect(await screen.findByTestId("troubleshooting")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Back" }));
    expect(await screen.findByTestId("status-card")).toBeInTheDocument();
  });

  it("shows the Wireless debugging reminder and can turn it off", async () => {
    const update = vi.fn((args: { settings: AppSettings }) =>
      Promise.resolve({ ...settingsView(), settings: args.settings }),
    );
    answer({ adb_version: version, get_status: status(), update_settings: update });
    render(<App />);
    await screen.findByText("No phone connected");
    await waitFor(() => expect(handlers["wifi-reminder"]).toBeDefined());
    act(() => handlers["wifi-reminder"]?.({ payload: null }));
    expect(screen.getByTestId("wifi-reminder")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Got it" }));
    expect(screen.queryByTestId("wifi-reminder")).not.toBeInTheDocument();

    act(() => handlers["wifi-reminder"]?.({ payload: null }));
    await waitFor(() =>
      expect(screen.getByRole("button", { name: "Don't remind me again" })).toBeEnabled(),
    );
    fireEvent.click(screen.getByRole("button", { name: "Don't remind me again" }));
    expect(screen.queryByTestId("wifi-reminder")).not.toBeInTheDocument();
    await waitFor(() =>
      expect(update).toHaveBeenCalledWith({
        settings: expect.objectContaining({ wifiReminder: false }) as AppSettings,
      }),
    );
  });

  it("exports logs from Settings", async () => {
    let finish: (path: string | null) => void = () => {};
    const exportLogs = vi.fn(() => new Promise<string | null>((resolve) => (finish = resolve)));
    answer({ adb_version: version, get_status: status(), export_logs: exportLogs });
    render(<App />);
    fireEvent.click(await screen.findByRole("button", { name: "Settings" }));
    fireEvent.click(await screen.findByRole("button", { name: "Export logs..." }));
    expect(await screen.findByRole("button", { name: "Exporting..." })).toBeDisabled();
    act(() => finish("C:\\Exports\\shothop-logs.zip"));
    expect(await screen.findByTestId("logs-saved")).toHaveTextContent("shothop-logs.zip");
    expect(exportLogs).toHaveBeenCalledOnce();
  });

  it("says nothing when the export is cancelled, and shows export errors", async () => {
    let calls = 0;
    answer({
      adb_version: version,
      get_status: status(),
      export_logs: () =>
        ++calls === 1 ? Promise.resolve(null) : Promise.reject("Couldn't write the zip file."),
    });
    render(<App />);
    fireEvent.click(await screen.findByRole("button", { name: "Settings" }));
    fireEvent.click(await screen.findByRole("button", { name: "Export logs..." }));
    await waitFor(() =>
      expect(screen.getByRole("button", { name: "Export logs..." })).toBeEnabled(),
    );
    expect(screen.queryByTestId("logs-saved")).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Export logs..." }));
    expect(await screen.findByTestId("logs-error")).toHaveTextContent(
      "Couldn't write the zip file.",
    );
  });

  it("shows the iPhone line and opens iPhone setup from the main window", async () => {
    answer({
      adb_version: version,
      get_status: status(),
      get_settings: settingsView({ iphoneReceiver: true }),
      get_iphone_status: listening(),
      get_iphone_pairing: iphonePairing(),
    });
    render(<App />);
    expect(await screen.findByTestId("iphone-line")).toHaveTextContent(
      "iPhone: Waiting for a screenshot (port 47800)",
    );
    act(() =>
      handlers["iphone-status"]?.({
        payload: listening({ lastReceived: { time: Date.now(), phone: "iPhone 14 Pro" } }),
      }),
    );
    expect(screen.getByTestId("iphone-line")).toHaveTextContent("from iPhone 14 Pro");
    fireEvent.click(screen.getByRole("button", { name: "iPhone setup" }));
    expect(await screen.findByTestId("iphone-screen")).toBeInTheDocument();
    expect(await screen.findByTestId("pairing-qr")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Back" }));
    expect(await screen.findByTestId("status-card")).toBeInTheDocument();
  });

  it("turns the receiver on from iPhone setup and resets pairing", async () => {
    let saved: AppSettings | null = null;
    answer({
      adb_version: version,
      get_status: status(),
      get_iphone_status: iphoneStatus(),
      update_settings: ({ settings }: { settings: AppSettings }) => {
        saved = settings;
        return Promise.resolve(settingsView(settings));
      },
      reset_iphone_pairing: listening(),
      get_iphone_pairing: iphonePairing(),
    });
    render(<App />);
    fireEvent.click(await screen.findByRole("button", { name: "Set up iPhone" }));
    fireEvent.click(await screen.findByRole("button", { name: "Turn on Receive from iPhone" }));
    await waitFor(() => expect(saved).toMatchObject({ iphoneReceiver: true }));
    fireEvent.click(await screen.findByRole("button", { name: "Reset iPhone pairing..." }));
    fireEvent.click(screen.getByRole("button", { name: "Reset pairing" }));
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("reset_iphone_pairing"));
  });
});
