import { beforeEach, describe, expect, it, vi } from "vitest";
import {
  DEVICE_STATUS_EVENT,
  deviceName,
  errorMessage,
  getAdbVersion,
  getStatus,
  listDevices,
  onDeviceStatus,
  selectDevice,
  transportLabel,
} from "./api";
import { connected, phone } from "@/test/fixtures";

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
    expect(invoke.mock.calls).toEqual([
      ["adb_version"],
      ["list_devices"],
      ["select_device", { serial: "R5CT1234ABC" }],
      ["get_status"],
    ]);
  });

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
