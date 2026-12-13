import { ShieldAlert } from "lucide-react";
import { Button } from "@/components/ui/button";

interface WifiReminderProps {
  onDismiss: () => void;
  /** "Don't remind me again". */
  onNever: () => void;
  busy?: boolean;
}

/** Reminds the user to turn off Wireless debugging after a Wi-Fi session (FR-23). */
export function WifiReminder({ onDismiss, onNever, busy = false }: WifiReminderProps) {
  return (
    <section
      role="status"
      aria-labelledby="wifi-reminder-title"
      data-testid="wifi-reminder"
      className="space-y-2 rounded-xl border border-amber-500/50 bg-amber-500/10 p-3"
    >
      <h2 id="wifi-reminder-title" className="flex items-center gap-2 text-sm font-semibold">
        <ShieldAlert aria-hidden className="size-4 shrink-0" />
        Turn off Wireless debugging
      </h2>
      <p className="text-sm">
        ShotHop has ended its Wi-Fi connection. If you're done, turn off{" "}
        <strong className="font-semibold">Wireless debugging</strong> on your phone (Settings &gt;
        Developer options), so other devices on the network can't ask to pair with it.
      </p>
      <p className="text-sm">
        Set it up with <strong className="font-semibold">Use cable once</strong>? Restart the phone:
        until then it keeps listening for debugging connections on the network.
      </p>
      <div className="flex flex-wrap gap-2">
        <Button size="sm" onClick={onDismiss}>
          Got it
        </Button>
        <Button variant="ghost" size="sm" disabled={busy} onClick={onNever}>
          Don't remind me again
        </Button>
      </div>
    </section>
  );
}
