import { ArrowLeft } from "lucide-react";
import { IphoneSetup } from "@/components/IphoneSetup";
import { ResetIphonePairing } from "@/components/ResetIphonePairing";
import { Button } from "@/components/ui/button";
import type { IphoneStatus } from "@/lib/api";

interface IphoneScreenProps {
  status: IphoneStatus | null;
  enabled: boolean;
  busy: boolean;
  /** A failed command, in plain English. */
  error: string | null;
  resetting: boolean;
  onEnable: () => void;
  onReset: () => void;
  onBack: () => void;
  onHelp: () => void;
  shortcutUrl?: string;
}

/** iPhone setup as a full-window screen (from the main window and the tray). */
export function IphoneScreen({
  status,
  enabled,
  busy,
  error,
  resetting,
  onEnable,
  onReset,
  onBack,
  onHelp,
  shortcutUrl,
}: IphoneScreenProps) {
  return (
    <div className="space-y-4" data-testid="iphone-screen">
      <header className="flex items-center gap-2">
        <Button variant="ghost" size="icon-sm" aria-label="Back" onClick={onBack} autoFocus>
          <ArrowLeft aria-hidden />
        </Button>
        <h1 className="text-xl font-semibold">iPhone</h1>
      </header>
      <IphoneSetup
        status={status}
        enabled={enabled}
        busy={busy}
        onEnable={onEnable}
        onHelp={onHelp}
        shortcutUrl={shortcutUrl}
      />
      {enabled && <ResetIphonePairing busy={resetting} onReset={onReset} />}
      {error && (
        <p role="alert" className="text-sm text-destructive" data-testid="iphone-error">
          {error}
        </p>
      )}
    </div>
  );
}
