import { ArrowLeft } from "lucide-react";
import { Troubleshooting } from "@/components/Troubleshooting";
import { Button } from "@/components/ui/button";
import type { TroubleTopic } from "@/lib/troubleshooting";

interface HelpScreenProps {
  topic?: TroubleTopic;
  onBack: () => void;
  onRunSetup: () => void;
}

/** The troubleshooting panel as a full-window screen. */
export function HelpScreen({ topic, onBack, onRunSetup }: HelpScreenProps) {
  return (
    <div className="space-y-4" data-testid="help-screen">
      <header className="flex items-center gap-2">
        <Button variant="ghost" size="icon-sm" aria-label="Back" onClick={onBack} autoFocus>
          <ArrowLeft aria-hidden />
        </Button>
        <h1 className="text-xl font-semibold">Help</h1>
      </header>
      <Troubleshooting topic={topic} />
      <div className="space-y-2 text-sm text-muted-foreground">
        <p>New phone, or set up the old one again?</p>
        <Button variant="outline" size="sm" onClick={onRunSetup}>
          Run setup again
        </Button>
        <p>
          Still stuck? Use <strong className="font-semibold">Settings &gt; Export logs</strong> and
          attach the zip to a bug report on ShotHop's GitHub page. It holds no screenshots or
          personal data.
        </p>
      </div>
    </div>
  );
}
