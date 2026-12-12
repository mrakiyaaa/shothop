// Typed wrappers around the Rust core's Tauri commands.
// The UI calls Rust only through this module.
import { invoke } from "@tauri-apps/api/core";

/** Version of the bundled adb (mirrors `AdbVersion` in src-tauri/src/adb/version.rs). */
export interface AdbVersion {
  /** adb protocol version, for example "1.0.41". */
  adb: string;
  /** Platform-Tools release, for example "37.0.3-16887417", when adb reports it. */
  platformTools: string | null;
}

export function getAdbVersion(): Promise<AdbVersion> {
  return invoke<AdbVersion>("adb_version");
}

/** Turns a rejected command into a message for the UI. Rust errors arrive as strings. */
export function errorMessage(error: unknown): string {
  if (typeof error === "string") return error;
  if (error instanceof Error) return error.message;
  return "Unknown error";
}
