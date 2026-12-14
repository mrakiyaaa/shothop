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
export type ConnectionState =
  "waiting" | "needs_authorization" | "connected" | "reconnecting" | "error";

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
  /** Identifies the screenshot in this session's history. */
  id: number;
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
  /** A small JPEG preview as a data: URL, when one could be made. */
  thumbnail: string | null;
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

/** Mirrors `ConnectionMode` in src-tauri/src/wifi/saved.rs. */
export type ConnectionMode = "usb" | "wifi";

/** Mirrors `PairMethod` in src-tauri/src/wifi/saved.rs. */
export type PairMethod = "qr_code" | "pairing_code" | "cable" | "address";

/** A phone ShotHop has connected to over Wi-Fi (mirrors `SavedPhone` in src-tauri/src/wifi/saved.rs). */
export interface SavedPhone {
  /** The phone's hardware serial. */
  id: string;
  model: string | null;
  /** "ip:port" it was last connected at. */
  lastAddress: string;
  method: PairMethod;
}

/** Mirrors `PairingState` in src-tauri/src/wifi/manager.rs. */
export type PairingState =
  "idle" | "waiting_for_scan" | "pairing" | "connecting" | "needs_port" | "connected" | "failed";

/** Mirrors `PairingStatus` in src-tauri/src/wifi/manager.rs. */
export interface PairingStatus {
  state: PairingState;
  message: string;
}

/** Mirrors `Reconnecting` in src-tauri/src/wifi/manager.rs. */
export interface Reconnecting {
  name: string;
  attempt: number;
}

/** Mirrors `WifiStatus` in src-tauri/src/wifi/manager.rs. */
export interface WifiStatus {
  mode: ConnectionMode;
  /** Most recently used first. */
  savedPhones: SavedPhone[];
  /** Id of the saved phone ShotHop keeps connected over Wi-Fi. */
  currentPhone: string | null;
  reconnecting: Reconnecting | null;
  pairing: PairingStatus;
}

/** Mirrors `QrPairing` in src-tauri/src/wifi/manager.rs. */
export interface QrPairing {
  /** The text in the QR code. */
  payload: string;
  /** The QR code as an SVG document. */
  svg: string;
}

/** Mirrors `CodePairOutcome` in src-tauri/src/wifi/manager.rs. */
export type CodePairOutcome =
  { kind: "connected"; name: string } | { kind: "needs_connect_port"; host: string };

/** Sent whenever the Wi-Fi status changes. */
export const WIFI_STATUS_EVENT = "wifi-status";

/** Image sizes the user can pick, in percent (mirrors `SCALES` in src-tauri/src/screenshot/resize.rs). */
export const IMAGE_SCALES = [100, 75, 50] as const;
export type ImageScale = (typeof IMAGE_SCALES)[number];

/** Mirrors `AppSettings` in src-tauri/src/settings.rs. */
export interface AppSettings {
  keepCopies: boolean;
  /** Where copies go; null means the default folder. */
  saveFolder: string | null;
  sound: boolean;
  notifications: boolean;
  startWithWindows: boolean;
  imageScale: ImageScale;
  /** Extra phone folders to watch, as full paths. */
  customFolders: string[];
  /** Remind to turn off Wireless debugging when a Wi-Fi session ends. */
  wifiReminder: boolean;
  /** The first-run wizard was finished or skipped. */
  setupDone: boolean;
  /** Check for a newer ShotHop on start and every 6 hours. */
  checkUpdates: boolean;
  /** Listen for screenshots from an iPhone on the local network. Off by default. */
  iphoneReceiver: boolean;
  /** Port the iPhone receiver listens on (the next free one if it's busy). */
  iphonePort: number;
}

/** Mirrors `SettingsView` in src-tauri/src/settings.rs. */
export interface SettingsView {
  settings: AppSettings;
  /** Where copies go when no folder is chosen. */
  defaultSaveFolder: string | null;
}

/** Screens the tray can ask the window to show. */
export type ShellAction = "main" | "settings" | "about" | "pair";
/** Sent when the tray asks the window to show a screen. */
export const SHELL_ACTION_EVENT = "shell-action";
/** Sent with a plain-English error from a tray action. */
export const SHELL_ERROR_EVENT = "shell-error";
/** Sent when ShotHop ends a Wi-Fi session: remind to turn off Wireless debugging. */
export const WIFI_REMINDER_EVENT = "wifi-reminder";

/** Mirrors `UpdateInfo` in src-tauri/src/updater.rs. */
export interface UpdateInfo {
  version: string;
  /** Release notes from `latest.json` (may be empty). */
  notes: string;
  /** Set for a critical update: one line saying why. */
  critical: string | null;
}

/** Mirrors `UpdateState` in src-tauri/src/updater.rs. */
export type UpdateState =
  | { state: "idle" }
  | { state: "checking" }
  | { state: "upToDate" }
  | { state: "available"; update: UpdateInfo }
  | { state: "downloading"; update: UpdateInfo; percent: number | null }
  | { state: "ready"; update: UpdateInfo }
  | { state: "installing"; update: UpdateInfo }
  | { state: "failed"; update: UpdateInfo; message: string }
  | { state: "error"; message: string };

/** Mirrors `UpdateStatus` in src-tauri/src/updater.rs. */
export type UpdateStatus = UpdateState & {
  currentVersion: string;
  /** "Later" (24 hours) or "Skip this version" hides the banner. Never for a critical update. */
  dismissed: boolean;
  /** "Skip this version" was chosen for the version on offer. */
  skipped: boolean;
  /** Automatic checks are on. */
  autoCheck: boolean;
};

/** Sent whenever the update status changes. */
export const UPDATE_STATUS_EVENT = "update-status";

/** Mirrors `IphoneState` in src-tauri/src/iphone/manager.rs. */
export type IphoneState = "off" | "listening" | "error";

/** Mirrors `LastReceived` in src-tauri/src/iphone/manager.rs. */
export interface LastReceived {
  /** Milliseconds since the Unix epoch. */
  time: number;
  /** The phone's name ("iPhone" if the shortcut didn't send one). */
  phone: string;
}

/** Mirrors `IphoneStatus` in src-tauri/src/iphone/manager.rs. Never holds the token. */
export interface IphoneStatus {
  state: IphoneState;
  /** The port in use while listening (the chosen one, or the next free one). */
  port: number | null;
  /** The port chosen in Settings. */
  requestedPort: number;
  /** What's going on, in plain English. */
  message: string;
  lastReceived: LastReceived | null;
  /** When a phone last used the current pairing, in ms since the Unix epoch. */
  lastContact: number | null;
}

/** Mirrors `IphonePairing` in src-tauri/src/iphone/manager.rs: QR 2 and what it holds. */
export interface IphonePairing {
  /** The compact JSON in QR 2 (holds the token: never show it as text). */
  payload: string;
  /** QR 2 as an SVG document. */
  qrSvg: string;
  pcName: string;
  /** "<hostname>.local", when the PC has a usable host name. */
  host: string | null;
  /** The PC's private IPv4 addresses, best first. */
  addresses: string[];
  port: number;
}

/** Sent whenever the iPhone receiver's status changes. */
export const IPHONE_STATUS_EVENT = "iphone-status";

export function getAdbVersion(): Promise<AdbVersion> {
  return invoke<AdbVersion>("adb_version");
}

export function getUpdateStatus(): Promise<UpdateStatus> {
  return invoke<UpdateStatus>("get_update_status");
}

/** Checks GitHub for a newer ShotHop now. */
export function checkForUpdates(): Promise<UpdateStatus> {
  return invoke<UpdateStatus>("check_for_updates");
}

/** "Update now" / "Try again": downloads the update and checks its signature. Installs nothing. */
export function downloadUpdate(): Promise<UpdateStatus> {
  return invoke<UpdateStatus>("download_update");
}

/** "Restart now": installs the downloaded update; ShotHop closes and reopens. */
export function restartToUpdate(): Promise<UpdateStatus> {
  return invoke<UpdateStatus>("restart_to_update");
}

/** "Later": no update banner for this version for 24 hours. */
export function dismissUpdate(): Promise<UpdateStatus> {
  return invoke<UpdateStatus>("dismiss_update");
}

/** "Skip this version": no banner until the next version. */
export function skipUpdate(): Promise<UpdateStatus> {
  return invoke<UpdateStatus>("skip_update");
}

/** Opens the release page of `version` (notes and downloads) in the browser. */
export function openReleaseNotes(version: string): Promise<void> {
  return invoke<void>("open_release_notes", { version });
}

export function onUpdateStatus(handler: (status: UpdateStatus) => void): Promise<UnlistenFn> {
  return listen<UpdateStatus>(UPDATE_STATUS_EVENT, (event) => handler(event.payload));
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

/** The Wi-Fi status: mode, saved phones, reconnecting and pairing progress. */
export function getWifiStatus(): Promise<WifiStatus> {
  return invoke<WifiStatus>("get_wifi_status");
}

/** Calls `handler` with every new Wi-Fi status. Resolves to a function that stops listening. */
export function onWifiStatus(handler: (status: WifiStatus) => void): Promise<UnlistenFn> {
  return listen<WifiStatus>(WIFI_STATUS_EVENT, (event) => handler(event.payload));
}

/** Makes a QR code and waits in the background for the phone to scan it. */
export function startQrPairing(): Promise<QrPairing> {
  return invoke<QrPairing>("start_qr_pairing");
}

/** Stops a pairing in progress. */
export function cancelPairing(): Promise<WifiStatus> {
  return invoke<WifiStatus>("cancel_pairing");
}

/** Pairs with the "ip:port" and 6-digit code shown on the phone, then connects. */
export function pairWithCode(address: string, code: string): Promise<CodePairOutcome> {
  return invoke<CodePairOutcome>("pair_with_code", { address, code });
}

/** Connects to a phone at "ip:port". Resolves to the phone's name. */
export function connectWifi(address: string): Promise<string> {
  return invoke<string>("connect_wifi", { address });
}

/** Sets up Wi-Fi through the USB cable. Resolves to the phone's name. */
export function setupWifiWithCable(serial: string | null): Promise<string> {
  return invoke<string>("setup_wifi_with_cable", { serial });
}

/** Connects to a saved phone now. Resolves to the phone's name. */
export function connectSavedPhone(id: string): Promise<string> {
  return invoke<string>("connect_saved_phone", { id });
}

/** Forgets a saved phone. */
export function forgetPhone(id: string): Promise<WifiStatus> {
  return invoke<WifiStatus>("forget_phone", { id });
}

/** Switches between USB and Wi-Fi. */
export function setConnectionMode(mode: ConnectionMode): Promise<WifiStatus> {
  return invoke<WifiStatus>("set_connection_mode", { mode });
}

/** This session's recent screenshots, newest first (at most 20). */
export function getHistory(): Promise<ScreenshotCopied[]> {
  return invoke<ScreenshotCopied[]>("get_history");
}

/** Puts a recent screenshot on the clipboard again. */
export function copyAgain(id: number): Promise<ScreenshotCopied> {
  return invoke<ScreenshotCopied>("copy_again", { id });
}

/** Opens the screenshot's folder in Explorer with the file selected. */
export function showInFolder(id: number): Promise<void> {
  return invoke<void>("show_in_folder", { id });
}

/** The settings, plus the default save folder. */
export function getSettings(): Promise<SettingsView> {
  return invoke<SettingsView>("get_settings");
}

/** Checks, saves and applies new settings. Resolves to what's now in effect. */
export function updateSettings(settings: AppSettings): Promise<SettingsView> {
  return invoke<SettingsView>("update_settings", { settings });
}

/** Asks the user for a save folder. Resolves to the folder, or null if cancelled. */
export function chooseSaveFolder(): Promise<string | null> {
  return invoke<string | null>("choose_save_folder");
}

/**
 * Asks where to save, then writes a zip with ShotHop's logs and versions (no
 * screenshots or personal data). Resolves to its path, or null if cancelled.
 */
export function exportLogs(): Promise<string | null> {
  return invoke<string | null>("export_logs");
}

/** Calls `handler` when ShotHop should remind to turn off Wireless debugging. */
export function onWifiReminder(handler: () => void): Promise<UnlistenFn> {
  return listen<null>(WIFI_REMINDER_EVENT, () => handler());
}

/** Calls `handler` when the tray asks the window to show a screen. */
export function onShellAction(handler: (action: ShellAction) => void): Promise<UnlistenFn> {
  return listen<ShellAction>(SHELL_ACTION_EVENT, (event) => handler(event.payload));
}

/** Calls `handler` with errors from tray actions. */
export function onShellError(handler: (message: string) => void): Promise<UnlistenFn> {
  return listen<string>(SHELL_ERROR_EVENT, (event) => handler(event.payload));
}

/** Mirrors `PendingRequests` in src-tauri/src/window.rs. */
export interface PendingShellRequests {
  action: ShellAction | null;
  error: string | null;
  wifiReminder: boolean;
}

/**
 * Collects what was asked of the window before its page listened (the window
 * is created when opened). Call once, after subscribing to the shell events;
 * later requests arrive as events.
 */
export function takeShellRequests(): Promise<PendingShellRequests> {
  return invoke<PendingShellRequests>("take_shell_requests");
}

/** The iPhone receiver's status. */
export function getIphoneStatus(): Promise<IphoneStatus> {
  return invoke<IphoneStatus>("get_iphone_status");
}

/** Calls `handler` with every new iPhone receiver status. */
export function onIphoneStatus(handler: (status: IphoneStatus) => void): Promise<UnlistenFn> {
  return listen<IphoneStatus>(IPHONE_STATUS_EVENT, (event) => handler(event.payload));
}

/** QR 2, the pairing data for the shortcut. Fails while the receiver is off. */
export function getIphonePairing(): Promise<IphonePairing> {
  return invoke<IphonePairing>("get_iphone_pairing");
}

/** Makes a new pairing token: iPhones paired before must scan QR 2 again. */
export function resetIphonePairing(): Promise<IphoneStatus> {
  return invoke<IphoneStatus>("reset_iphone_pairing");
}

/** A QR code (SVG) for an https:// link. */
export function qrCodeSvg(text: string): Promise<string> {
  return invoke<string>("qr_code_svg", { text });
}

/** Opens the shortcut recipe (docs/iphone-shortcut.md) in the browser. */
export function openIphoneGuide(): Promise<void> {
  return invoke<void>("open_iphone_guide");
}

/** Turns an SVG document into an image URL (the CSP allows data: images). */
export function svgUrl(svg: string): string {
  return `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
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
