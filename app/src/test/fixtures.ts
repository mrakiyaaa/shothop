import type {
  AppSettings,
  Device,
  DeviceStatus,
  IphonePairing,
  IphoneStatus,
  PipelineStatus,
  SavedPhone,
  ScreenshotCopied,
  SettingsView,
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
    id: 1,
    file: "Screenshot_20261212-101010.png",
    localPath: "C:\\Pictures\\ShotHop\\Screenshot_20261212-101010.png",
    time: Date.UTC(2026, 11, 12, 10, 10, 11),
    device: "SM S918B",
    serial: "R5CT1234ABC",
    width: 1080,
    height: 2400,
    latencyMs: 640,
    thumbnail: "data:image/jpeg;base64,AAAA",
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

export function appSettings(overrides: Partial<AppSettings> = {}): AppSettings {
  return {
    keepCopies: true,
    saveFolder: null,
    sound: true,
    notifications: true,
    startWithWindows: false,
    imageScale: 100,
    customFolders: [],
    wifiReminder: true,
    setupDone: true,
    checkUpdates: true,
    iphoneReceiver: false,
    iphonePort: 47800,
    ...overrides,
  };
}

export function settingsView(overrides: Partial<AppSettings> = {}): SettingsView {
  return {
    settings: appSettings(overrides),
    defaultSaveFolder: "C:\\Users\\Me\\Pictures\\ShotHop",
  };
}

export function iphoneStatus(overrides: Partial<IphoneStatus> = {}): IphoneStatus {
  return {
    state: "off",
    port: null,
    requestedPort: 47800,
    message: "Receiving from iPhone is off.",
    lastReceived: null,
    lastContact: null,
    ...overrides,
  };
}

export function listening(overrides: Partial<IphoneStatus> = {}): IphoneStatus {
  return iphoneStatus({
    state: "listening",
    port: 47800,
    message: "Waiting for your iPhone on port 47800.",
    ...overrides,
  });
}

export const TEST_TOKEN = "dGVzdC10b2tlbi10aGF0LWlzLTMyLWJ5dGVzLWxvbmc";

export function iphonePairing(overrides: Partial<IphonePairing> = {}): IphonePairing {
  return {
    payload: `{"v":1,"name":"DESKTOP-1","h":"desktop-1.local","ip":["192.168.1.20"],"p":47800,"t":"${TEST_TOKEN}"}`,
    qrSvg: '<svg xmlns="http://www.w3.org/2000/svg"></svg>',
    pcName: "DESKTOP-1",
    host: "desktop-1.local",
    addresses: ["192.168.1.20"],
    port: 47800,
    ...overrides,
  };
}
