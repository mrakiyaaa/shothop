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

/** A screenshot put on the clipboard (mirrors `ScreenshotCopied` in src-tauri/src/screenshot/pipeline.rs). */
export interface ScreenshotCopied {
  /** File name on the phone, for example "Screenshot_20261212-101010.png". */
  file: string;
  /** The saved copy on this PC, if saving is on and worked. */
  localPath: string | null;
  /** When it reached the clipboard, in milliseconds since the Unix epoch. */
  time: number;
  /** The phone's name. */
  device: string;
  serial: string;
  width: number;
  height: number;
  /** Time from spotting the file to the clipboard being ready. */
  latencyMs: number;
}

/** Mirrors `PipelineStatus` in src-tauri/src/screenshot/pipeline.rs. */
export interface PipelineStatus {
  paused: boolean;
  lastCopied: ScreenshotCopied | null;
  /** The current problem, cleared once things work again. */
  lastError: string | null;
}

/** Mirrors `PipelineErrorEvent` in src-tauri/src/screenshot/pipeline.rs. */
export interface PipelineError {
  message: string;
  file: string | null;
  time: number;
}

/** Sent whenever the pipeline status changes. */
export const PIPELINE_STATUS_EVENT = "pipeline-status";
/** Sent for every screenshot put on the clipboard. */
export const SCREENSHOT_COPIED_EVENT = "screenshot-copied";
/** Sent when copying a screenshot goes wrong. */
export const PIPELINE_ERROR_EVENT = "pipeline-error";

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

/** The screenshot pipeline's status. */
export function getPipelineStatus(): Promise<PipelineStatus> {
  return invoke<PipelineStatus>("get_pipeline_status");
}

/** Pauses or resumes copying screenshots. Resolves to the new status. */
export function setPaused(paused: boolean): Promise<PipelineStatus> {
  return invoke<PipelineStatus>("set_paused", { paused });
}

/** Calls `handler` with every new pipeline status. Resolves to a function that stops listening. */
export function onPipelineStatus(handler: (status: PipelineStatus) => void): Promise<UnlistenFn> {
  return listen<PipelineStatus>(PIPELINE_STATUS_EVENT, (event) => handler(event.payload));
}

/** Calls `handler` for every screenshot put on the clipboard. */
export function onScreenshotCopied(
  handler: (copied: ScreenshotCopied) => void,
): Promise<UnlistenFn> {
  return listen<ScreenshotCopied>(SCREENSHOT_COPIED_EVENT, (event) => handler(event.payload));
}

/** Calls `handler` for every pipeline error. */
export function onPipelineError(handler: (error: PipelineError) => void): Promise<UnlistenFn> {
  return listen<PipelineError>(PIPELINE_ERROR_EVENT, (event) => handler(event.payload));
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
