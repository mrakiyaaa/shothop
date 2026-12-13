import { beforeEach, describe, expect, it, vi } from "vitest";
import {
  DEVICE_STATUS_EVENT,
  deviceName,
  errorMessage,
  PIPELINE_ERROR_EVENT,
  PIPELINE_STATUS_EVENT,
  SCREENSHOT_COPIED_EVENT,
  getAdbVersion,
  getPipelineStatus,
  getStatus,
  listDevices,
  onDeviceStatus,
  onPipelineError,
  onPipelineStatus,
  onScreenshotCopied,
  selectDevice,
  setPaused,
  transportLabel,
  WIFI_STATUS_EVENT,
  cancelPairing,
  connectSavedPhone,
  connectWifi,
  forgetPhone,
  getWifiStatus,
  onWifiStatus,
  pairWithCode,
  setConnectionMode,
  setupWifiWithCable,
  startQrPairing,
  IMAGE_SCALES,
  SHELL_ACTION_EVENT,
  SHELL_ERROR_EVENT,
  chooseSaveFolder,
  copyAgain,
  getHistory,
  getSettings,
  onShellAction,
  onShellError,
  takeShellRequests,
  showInFolder,
  updateSettings,
} from "./api";
import { appSettings, connected, copied, phone, pipelineStatus } from "@/test/fixtures";

const invoke = vi.hoisted(() => vi.fn());
const listen = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke }));
vi.mock("@tauri-apps/api/event", () => ({ listen }));

describe("command wrappers", () => {
  beforeEach(() => {
    invoke.mockReset();
    listen.mockReset();
  });

  it("call the matching Rust commands", async () => {
    invoke.mockResolvedValue("ok");
    await getAdbVersion();
    await listDevices();
    await selectDevice("R5CT1234ABC");
    await getStatus();
    await getPipelineStatus();
    await setPaused(true);
    expect(invoke.mock.calls).toEqual([
      ["adb_version"],
      ["list_devices"],
      ["select_device", { serial: "R5CT1234ABC" }],
      ["get_status"],
      ["get_pipeline_status"],
      ["set_paused", { paused: true }],
    ]);
  });

  it.each([
    [onPipelineStatus, PIPELINE_STATUS_EVENT, "pipeline-status", pipelineStatus({ paused: true })],
    [onScreenshotCopied, SCREENSHOT_COPIED_EVENT, "screenshot-copied", copied()],
    [
      onPipelineError,
      PIPELINE_ERROR_EVENT,
      "pipeline-error",
      { message: "boom", file: null, time: 1 },
    ],
  ] as const)(
    "pipeline listeners pass payloads through (%#)",
    async (on, constant, name, payload) => {
      const unlisten = vi.fn();
      listen.mockResolvedValue(unlisten);
      const handler = vi.fn();
      const stop = await (on as (h: (p: unknown) => void) => Promise<() => void>)(handler);
      expect(constant).toBe(name);
      expect(listen).toHaveBeenCalledWith(name, expect.any(Function));
      const callback = listen.mock.calls[0][1] as (event: { payload: unknown }) => void;
      callback({ payload });
      expect(handler).toHaveBeenCalledWith(payload);
      expect(stop).toBe(unlisten);
    },
  );

  it("onDeviceStatus passes each event payload to the handler", async () => {
    const unlisten = vi.fn();
    listen.mockResolvedValue(unlisten);
    const handler = vi.fn();

    const stop = await onDeviceStatus(handler);

    expect(listen).toHaveBeenCalledWith(DEVICE_STATUS_EVENT, expect.any(Function));
    expect(DEVICE_STATUS_EVENT).toBe("device-status");
    const callback = listen.mock.calls[0][1] as (event: { payload: unknown }) => void;
    callback({ payload: connected() });
    expect(handler).toHaveBeenCalledWith(connected());
    expect(stop).toBe(unlisten);
  });
});

describe("labels", () => {
  it("names a phone by model, or generically before it's authorized", () => {
    expect(deviceName(phone())).toBe("SM S918B");
    expect(deviceName(phone({ model: null }))).toBe("Your phone");
  });

  it("labels transports", () => {
    expect(transportLabel("usb")).toBe("USB");
    expect(transportLabel("wifi")).toBe("Wi-Fi");
  });
});

describe("errorMessage", () => {
  it("passes Rust error strings through", () => {
    expect(errorMessage("adb did not finish within 15 s")).toBe("adb did not finish within 15 s");
  });

  it("uses an Error's message", () => {
    expect(errorMessage(new Error("boom"))).toBe("boom");
  });

  it("falls back for unknown values", () => {
    expect(errorMessage({ code: 1 })).toBe("Unknown error");
  });
});

describe("Wi-Fi wrappers", () => {
  beforeEach(() => {
    invoke.mockReset();
    listen.mockReset();
  });

  it("call the matching Rust commands with their arguments", async () => {
    invoke.mockResolvedValue("ok");
    await getWifiStatus();
    await startQrPairing();
    await cancelPairing();
    await pairWithCode("192.168.1.20:37099", "123456");
    await connectWifi("192.168.1.20:41235");
    await setupWifiWithCable(null);
    await connectSavedPhone("R5CT1");
    await forgetPhone("R5CT1");
    await setConnectionMode("wifi");
    expect(invoke.mock.calls).toEqual([
      ["get_wifi_status"],
      ["start_qr_pairing"],
      ["cancel_pairing"],
      ["pair_with_code", { address: "192.168.1.20:37099", code: "123456" }],
      ["connect_wifi", { address: "192.168.1.20:41235" }],
      ["setup_wifi_with_cable", { serial: null }],
      ["connect_saved_phone", { id: "R5CT1" }],
      ["forget_phone", { id: "R5CT1" }],
      ["set_connection_mode", { mode: "wifi" }],
    ]);
  });

  it("listens to wifi-status", async () => {
    listen.mockResolvedValue(() => undefined);
    const handler = vi.fn();
    await onWifiStatus(handler);
    expect(listen.mock.calls[0][0]).toBe(WIFI_STATUS_EVENT);
    const forward = listen.mock.calls[0][1] as (e: { payload: unknown }) => void;
    forward({ payload: { mode: "usb" } });
    expect(handler).toHaveBeenCalledWith({ mode: "usb" });
  });
});

describe("app shell wrappers", () => {
  beforeEach(() => {
    invoke.mockReset();
    listen.mockReset();
  });

  it("call the matching Rust commands with their arguments", async () => {
    invoke.mockResolvedValue(null);
    const settings = appSettings({ imageScale: 75 });
    await getHistory();
    await copyAgain(3);
    await showInFolder(4);
    await getSettings();
    await updateSettings(settings);
    await chooseSaveFolder();
    expect(invoke.mock.calls).toEqual([
      ["get_history"],
      ["copy_again", { id: 3 }],
      ["show_in_folder", { id: 4 }],
      ["get_settings"],
      ["update_settings", { settings }],
      ["choose_save_folder"],
    ]);
  });

  it.each([
    [onShellAction, SHELL_ACTION_EVENT, "shell-action", "settings"],
    [onShellError, SHELL_ERROR_EVENT, "shell-error", "boom"],
  ] as const)("tray listeners pass payloads through (%#)", async (on, constant, name, payload) => {
    listen.mockResolvedValue(vi.fn());
    const handler = vi.fn();
    await (on as (h: (p: unknown) => void) => Promise<() => void>)(handler);
    expect(constant).toBe(name);
    const [, wrapped] = listen.mock.calls[0] as [string, (e: { payload: unknown }) => void];
    wrapped({ payload });
    expect(handler).toHaveBeenCalledWith(payload);
  });

  it("collects the window's pending requests", async () => {
    const pending = { action: "pair", error: null, wifiReminder: false };
    invoke.mockResolvedValue(pending);
    await expect(takeShellRequests()).resolves.toEqual(pending);
    expect(invoke).toHaveBeenCalledWith("take_shell_requests");
  });

  it("offers the image sizes the core accepts", () => {
    expect(IMAGE_SCALES).toEqual([100, 75, 50]);
  });
});
