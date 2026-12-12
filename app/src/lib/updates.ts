import type { UpdateStatus } from "@/lib/api";

/** Whether the main screen's update banner has anything to show. */
export function showUpdateBanner(status: UpdateStatus | null): boolean {
  if (!status) return false;
  switch (status.state) {
    case "available":
      return !status.dismissed;
    case "downloading":
    case "ready":
    case "installing":
    case "failed":
      return true;
    default:
      return false;
  }
}
