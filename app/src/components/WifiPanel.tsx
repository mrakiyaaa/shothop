import { Loader2, Trash2, Usb, Wifi } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import type { ConnectionMode, PairMethod, SavedPhone, WifiStatus } from "@/lib/api";
import { cn } from "@/lib/utils";

const METHOD: Record<PairMethod, string> = {
  qr_code: "QR code",
  pairing_code: "pairing code",
  cable: "cable once",
  address: "address",
};

interface ModeSwitchProps {
  mode: ConnectionMode | null;
  busy: boolean;
  onChange: (mode: ConnectionMode) => void;
}

/** USB or Wi-Fi. */
export function ModeSwitch({ mode, busy, onChange }: ModeSwitchProps) {
  const options: { value: ConnectionMode; label: string; Icon: typeof Usb }[] = [
    { value: "usb", label: "USB", Icon: Usb },
    { value: "wifi", label: "Wi-Fi", Icon: Wifi },
  ];
  return (
    <div role="group" aria-label="Connect by" className="inline-flex rounded-lg border p-0.5">
      {options.map(({ value, label, Icon }) => (
        <Button
          key={value}
          size="sm"
          variant={mode === value ? "secondary" : "ghost"}
          aria-pressed={mode === value}
          disabled={busy || mode === null}
          onClick={() => {
            if (mode !== value) onChange(value);
          }}
          className={cn(mode === value && "font-semibold")}
        >
          <Icon aria-hidden data-icon="inline-start" />
          {label}
        </Button>
      ))}
    </div>
  );
}

interface SavedPhonesProps {
  phones: SavedPhone[];
  currentPhone: string | null;
  /** The current phone is connected and ready over Wi-Fi. */
  currentReady: boolean;
  busyId: string | null;
  onConnect: (id: string) => void;
  onForget: (id: string) => void;
}

/** Phones ShotHop has connected to over Wi-Fi. */
export function SavedPhones({
  phones,
  currentPhone,
  currentReady,
  busyId,
  onConnect,
  onForget,
}: SavedPhonesProps) {
  if (phones.length === 0) return null;
  return (
    <section aria-labelledby="saved-phones-title" className="space-y-2">
      <h2 id="saved-phones-title" className="text-sm font-medium">
        Saved Wi-Fi phones
      </h2>
      <ul className="space-y-2" data-testid="saved-phones">
        {phones.map((p) => {
          const name = p.model ?? "Phone";
          const connectedNow = p.id === currentPhone && currentReady;
          const busy = busyId === p.id;
          return (
            <li key={p.id}>
              <Card size="sm" data-testid="saved-phone">
                <CardContent className="flex items-center gap-2">
                  <div className="min-w-0 flex-1">
                    <p className="flex items-center gap-2 truncate text-sm font-medium">
                      {name}
                      {connectedNow && <Badge variant="secondary">Connected</Badge>}
                    </p>
                    <p className="truncate text-xs text-muted-foreground">
                      {p.lastAddress}, paired by {METHOD[p.method]}
                    </p>
                  </div>
                  {!connectedNow && (
                    <Button
                      size="sm"
                      variant="outline"
                      disabled={busyId !== null}
                      onClick={() => onConnect(p.id)}
                    >
                      {busy && <Loader2 aria-hidden className="animate-spin" />}
                      Connect
                    </Button>
                  )}
                  <Button
                    size="icon-sm"
                    variant="ghost"
                    aria-label={`Forget ${name}`}
                    disabled={busyId !== null}
                    onClick={() => onForget(p.id)}
                  >
                    <Trash2 aria-hidden />
                  </Button>
                </CardContent>
              </Card>
            </li>
          );
        })}
      </ul>
    </section>
  );
}

/** Everything Wi-Fi in the main window: mode switch, pair button, saved phones. */
export function WifiPanel({
  status,
  currentReady,
  busy,
  onModeChange,
  onPair,
  onConnect,
  onForget,
}: {
  status: WifiStatus | null;
  currentReady: boolean;
  busy: string | null;
  onModeChange: (mode: ConnectionMode) => void;
  onPair: () => void;
  onConnect: (id: string) => void;
  onForget: (id: string) => void;
}) {
  return (
    <div className="space-y-3" data-testid="wifi-panel">
      <div className="flex items-center justify-between gap-2">
        <ModeSwitch mode={status?.mode ?? null} busy={busy === "mode"} onChange={onModeChange} />
        <Button variant="outline" size="sm" onClick={onPair}>
          <Wifi aria-hidden data-icon="inline-start" />
          Pair over Wi-Fi
        </Button>
      </div>
      <SavedPhones
        phones={status?.savedPhones ?? []}
        currentPhone={status?.currentPhone ?? null}
        currentReady={currentReady}
        busyId={busy === "mode" ? null : busy}
        onConnect={onConnect}
        onForget={onForget}
      />
    </div>
  );
}
