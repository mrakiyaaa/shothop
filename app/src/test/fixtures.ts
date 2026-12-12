import type {
  Device,
  DeviceStatus,
  PipelineStatus,
  SavedPhone,
  ScreenshotCopied,
  WifiStatus,
} from "@/lib/api";

export function phone(overrides: Partial<Device> = {}): Device {
  return {
    serial: "R5CT1234ABC",
    state: "device",
    transport: "usb",
    model: "SM S918B",
    product: "dm3qxxx",
    ...overrides,
  };
}

export function status(overrides: Partial<DeviceStatus> = {}): DeviceStatus {
  return {
    state: "waiting",
    devices: [],
    active: null,
    message: "Plug in your phone with a USB cable and turn on USB debugging.",
    ...overrides,
  };
}

export function connected(device: Device = phone()): DeviceStatus {
  const over = device.transport === "usb" ? "USB" : "Wi-Fi";
  return status({
    state: "connected",
    devices: [device],
    active: device,
    message: `Connected to ${device.model} over ${over}.`,
  });
}

export function copied(overrides: Partial<ScreenshotCopied> = {}): ScreenshotCopied {
  return {
    file: "Screenshot_20261212-101010.png",
    localPath: "C:\\Pictures\\ShotHop\\Screenshot_20261212-101010.png",
    time: Date.UTC(2026, 11, 12, 10, 10, 11),
    device: "SM S918B",
    serial: "R5CT1234ABC",
    width: 1080,
    height: 2400,
    latencyMs: 640,
    ...overrides,
  };
}

export function pipelineStatus(overrides: Partial<PipelineStatus> = {}): PipelineStatus {
  return { paused: false, lastCopied: null, lastError: null, ...overrides };
}

export function savedPhone(overrides: Partial<SavedPhone> = {}): SavedPhone {
  return {
    id: "R5CT1234ABC",
    model: "SM S918B",
    lastAddress: "192.168.1.20:41235",
    method: "qr_code",
    ...overrides,
  };
}

export function wifiStatus(overrides: Partial<WifiStatus> = {}): WifiStatus {
  return {
    mode: "usb",
    savedPhones: [],
    currentPhone: null,
    reconnecting: null,
    pairing: { state: "idle", message: "" },
    ...overrides,
  };
}
