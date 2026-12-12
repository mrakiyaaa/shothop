// Typed wrappers around the Rust core's Tauri commands and events.
// The UI calls Rust only through this module.
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

/** Version of the bundled adb (mirrors `AdbVersion` in src-tauri/src/adb/version.rs). */
export interface AdbVersion {
  /** adb protocol version, for example "1.0.41". */
  adb: string;
  /** Platform-Tools release, for example "37.0.3-16887417", when adb reports it. */
  platformTools: string | null;
}

/** Mirrors `DeviceState` in src-tauri/src/adb/devices.rs. */
export type DeviceState = "device" | "unauthorized" | "offline";

/** Mirrors `Transport` in src-tauri/src/adb/devices.rs. */
export type Transport = "usb" | "wifi";

/** A phone adb can see (mirrors `Device` in src-tauri/src/adb/devices.rs). */
export interface Device {
  serial: string;
  state: DeviceState;
  transport: Transport;
  /** Model name, for example "SM S918B". Null until the phone is authorized. */
  model: string | null;
  product: string | null;
}

/** Mirrors `ConnectionState` in src-tauri/src/adb/manager.rs. */
export type ConnectionState = "waiting" | "needs_authorization" | "connected" | "error";

/** Mirrors `DeviceStatus` in src-tauri/src/adb/manager.rs. */
export interface DeviceStatus {
  state: ConnectionState;
  /** Every phone adb reports. */
  devices: Device[];
  /** The phone ShotHop works with. */
  active: Device | null;
  /** What's going on, in plain English. */
  message: string;
}

/** Name of the event the core sends whenever the status changes. */
export const DEVICE_STATUS_EVENT = "device-status";

export function getAdbVersion(): Promise<AdbVersion> {
  return invoke<AdbVersion>("adb_version");
}

/** Asks adb for the connected phones right now. */
export function listDevices(): Promise<Device[]> {
  return invoke<Device[]>("list_devices");
}

/** Makes the phone with `serial` the active one. Resolves to the new status. */
export function selectDevice(serial: string): Promise<DeviceStatus> {
  return invoke<DeviceStatus>("select_device", { serial });
}

/** The latest connection status. */
export function getStatus(): Promise<DeviceStatus> {
  return invoke<DeviceStatus>("get_status");
}

/** Calls `handler` with every new status. Resolves to a function that stops listening. */
export function onDeviceStatus(handler: (status: DeviceStatus) => void): Promise<UnlistenFn> {
  return listen<DeviceStatus>(DEVICE_STATUS_EVENT, (event) => handler(event.payload));
}

/** The name to show for a phone. */
export function deviceName(device: Device): string {
  return device.model ?? "Your phone";
}

/** "USB" or "Wi-Fi". */
export function transportLabel(transport: Transport): string {
  return transport === "usb" ? "USB" : "Wi-Fi";
}

/** Turns a rejected command into a message for the UI. Rust errors arrive as strings. */
export function errorMessage(error: unknown): string {
  if (typeof error === "string") return error;
  if (error instanceof Error) return error.message;
  return "Unknown error";
}
