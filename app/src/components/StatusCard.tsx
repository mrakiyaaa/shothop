import { CircleAlert, Smartphone, Usb, Wifi, WifiOff } from "lucide-react";
import type { ReactNode } from "react";
import { Badge } from "@/components/ui/badge";
import { Card, CardContent } from "@/components/ui/card";
import { Button } from "@/components/ui/button";
import {
  type ConnectionState,
  type DeviceStatus,
  type IphoneStatus,
  deviceName,
  transportLabel,
} from "@/lib/api";
import { iphoneSummary } from "@/lib/iphone";
import { cn } from "@/lib/utils";

const DOT: Record<ConnectionState | "loading", string> = {
  loading: "bg-muted-foreground/40",
  waiting: "bg-muted-foreground/60",
  needs_authorization: "bg-amber-500",
  connected: "bg-emerald-500",
  reconnecting: "bg-amber-500 motion-safe:animate-pulse",
  error: "bg-destructive",
};

function title(status: DeviceStatus): string {
  switch (status.state) {
    case "connected":
      return status.active ? deviceName(status.active) : "Connected";
    case "needs_authorization":
      return "Waiting for you to tap Allow";
    case "reconnecting":
      return "Reconnecting...";
    case "error":
      return "adb isn't responding";
    case "waiting":
      return status.active ? deviceName(status.active) : "No phone connected";
  }
}

/** The connection status: phone, USB or Wi-Fi, and what to do next. */
export function StatusCard({
  status,
  children,
  iphone,
  onIphone,
}: {
  status: DeviceStatus | null;
  /** Buttons shown under the message (connect, disconnect). */
  children?: ReactNode;
  /** The iPhone receiver; the iPhone line shows when given. */
  iphone?: IphoneStatus | null;
  /** Opens the iPhone setup panel. */
  onIphone?: () => void;
}) {
  const state = status?.state ?? "loading";
  const active = status?.active ?? null;
  const Icon = state === "error" ? CircleAlert : state === "reconnecting" ? WifiOff : Smartphone;

  return (
    <Card data-testid="status-card" data-state={state}>
      <CardContent className="flex items-start gap-3">
        <div className="relative mt-0.5 shrink-0">
          <Icon aria-hidden className="size-8 text-muted-foreground" />
          <span
            aria-hidden
            className={cn(
              "absolute -right-0.5 -bottom-0.5 size-3 rounded-full ring-2 ring-card",
              DOT[state],
            )}
          />
        </div>
        <div className="min-w-0 flex-1 space-y-1">
          <div className="flex flex-wrap items-center gap-2">
            <h2 className="truncate text-base font-semibold" data-testid="status-title">
              {status ? title(status) : "Starting..."}
            </h2>
            {active && (
              <Badge variant="secondary" data-testid="transport">
                {active.transport === "usb" ? (
                  <Usb aria-hidden data-icon="inline-start" />
                ) : (
                  <Wifi aria-hidden data-icon="inline-start" />
                )}
                {transportLabel(active.transport)}
              </Badge>
            )}
          </div>
          <p
            role="status"
            aria-live="polite"
            className="text-sm text-muted-foreground"
            data-testid="status-message"
          >
            {status ? status.message : "Looking for your phone..."}
          </p>
          {children && <div className="flex flex-wrap gap-2 pt-1">{children}</div>}
          {iphone !== undefined && (
            <div
              className="flex items-start gap-2 border-t pt-2 text-sm"
              data-testid="iphone-line"
              data-state={iphone?.state ?? "loading"}
            >
              <p className={cn("min-w-0 flex-1", iphone?.state === "error" && "text-destructive")}>
                <span className="font-medium">iPhone:</span> {iphoneSummary(iphone)}
              </p>
              {onIphone && (
                <Button variant="link" size="sm" className="h-auto px-0" onClick={onIphone}>
                  {iphone?.state === "listening" ? "iPhone setup" : "Set up iPhone"}
                </Button>
              )}
            </div>
          )}
        </div>
      </CardContent>
    </Card>
  );
}
