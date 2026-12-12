import type { UpdateStatus } from "@/lib/api";

/** Whether the main screen's update banner has anything to show. */
export function showUpdateBanner(status: UpdateStatus | null): boolean {
  if (!status) return false;
  if (status.state === "available") return !status.dismissed;
  return status.state === "downloading" || status.state === "installing";
}
