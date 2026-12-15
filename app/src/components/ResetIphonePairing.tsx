import { RotateCcw } from "lucide-react";
import { useState } from "react";
import { Button } from "@/components/ui/button";

/** "Reset iPhone pairing", with a confirmation: paired iPhones must scan again. */
export function ResetIphonePairing({ busy, onReset }: { busy: boolean; onReset: () => void }) {
  const [confirming, setConfirming] = useState(false);
  if (!confirming) {
    return (
      <Button variant="outline" size="sm" disabled={busy} onClick={() => setConfirming(true)}>
        <RotateCcw aria-hidden data-icon="inline-start" />
        Reset iPhone pairing...
      </Button>
    );
  }
  return (
    <div className="space-y-2 rounded-xl border p-3 text-sm" data-testid="reset-iphone-confirm">
      <p>
        iPhones paired now stop working until they scan the new pairing code. Use this if a phone
        was lost or someone else scanned the code.
      </p>
      <div className="flex gap-2">
        <Button
          variant="destructive"
          size="sm"
          disabled={busy}
          onClick={() => {
            setConfirming(false);
            onReset();
          }}
        >
          Reset pairing
        </Button>
        <Button variant="ghost" size="sm" onClick={() => setConfirming(false)}>
          Cancel
        </Button>
      </div>
    </div>
  );
}
