import type { Device, DeviceStatus } from "@/lib/api";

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
