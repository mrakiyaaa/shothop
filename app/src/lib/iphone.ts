// Wording for the iPhone receiver's state, shared by the status card and the setup panel.
import type { IphoneStatus } from "@/lib/api";
import { formatTime } from "@/lib/format";

/** One line about the iPhone receiver: off, waiting, or the last screenshot. */
export function iphoneSummary(status: IphoneStatus | null): string {
  if (!status) return "Checking...";
  switch (status.state) {
    case "off":
      return "Off";
    case "error":
      return status.message;
    case "listening": {
      const last = status.lastReceived;
      if (last) return `Last received ${formatTime(last.time)} from ${last.phone}`;
      return `Waiting for a screenshot (port ${status.port ?? status.requestedPort})`;
    }
  }
}
