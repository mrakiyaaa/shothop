import { Link2, Link2Off, Loader2 } from "lucide-react";
import { Button } from "@/components/ui/button";
import type { ConnectionAction } from "@/lib/connection";

interface ConnectionButtonProps {
  action: ConnectionAction;
  busy: boolean;
  onConnect: (phoneId: string) => void;
  onDisconnect: () => void;
}

export function ConnectionButton({ action, busy, onConnect, onDisconnect }: ConnectionButtonProps) {
  if (!action) return null;
  const Icon = busy ? Loader2 : action.kind === "connect" ? Link2 : Link2Off;
  return (
    <Button
      size="sm"
      variant="outline"
      disabled={busy}
      onClick={() => (action.kind === "connect" ? onConnect(action.phoneId) : onDisconnect())}
      data-testid="connection-button"
    >
      <Icon aria-hidden data-icon="inline-start" className={busy ? "animate-spin" : undefined} />
      {action.label}
    </Button>
  );
}
