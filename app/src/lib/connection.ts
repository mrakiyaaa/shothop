import type { DeviceStatus, WifiStatus } from "@/lib/api";

/** What the status card's button does. */
export type ConnectionAction =
  | { kind: "disconnect"; label: string }
  | { kind: "connect"; label: string; phoneId: string }
  | null;

/**
 * Wi-Fi phones can be connected and disconnected from the window; a USB
 * phone connects by plugging it in, so it gets no button.
 */
export function connectionAction(
  device: DeviceStatus | null,
  wifi: WifiStatus | null,
): ConnectionAction {
  if (!device || !wifi) return null;
  const active = device.active;
  if (device.state === "reconnecting") return { kind: "disconnect", label: "Stop reconnecting" };
  if (device.state === "connected" && active?.transport === "wifi") {
    return { kind: "disconnect", label: "Disconnect Wi-Fi" };
  }
  const ready = device.state === "connected" || device.state === "needs_authorization";
  const phone =
    wifi.savedPhones.find((p) => p.id === wifi.currentPhone) ?? wifi.savedPhones[0] ?? null;
  if (!ready && phone) {
    return { kind: "connect", label: `Connect to ${phone.model ?? "phone"}`, phoneId: phone.id };
  }
  return null;
}
