import { CheckCircle2, Loader2 } from "lucide-react";
import { type FormEvent, useEffect, useId, useRef, useState } from "react";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import {
  type Device,
  type PairingStatus,
  type QrPairing,
  cancelPairing,
  connectWifi,
  deviceName,
  errorMessage,
  pairWithCode,
  setupWifiWithCable,
  startQrPairing,
} from "@/lib/api";

export type PairTab = "qr" | "code" | "cable";

interface PairDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  /** Pairing progress from the core's `wifi-status` event. */
  pairing: PairingStatus | null;
  /** The ready USB phone, for the cable-once setup. */
  usbPhone: Device | null;
  initialTab?: PairTab;
}

/** Turns an SVG document into an image URL. */
function svgUrl(svg: string): string {
  return `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
}

const BUSY_STATES = new Set(["waiting_for_scan", "pairing", "connecting"]);

function Progress({ pairing }: { pairing: PairingStatus | null }) {
  if (!pairing || pairing.state === "idle" || !pairing.message) return null;
  const busy = BUSY_STATES.has(pairing.state);
  return (
    <p
      role="status"
      aria-live="polite"
      data-testid="pairing-status"
      data-state={pairing.state}
      className="flex items-start gap-2 text-sm text-muted-foreground"
    >
      {busy && <Loader2 aria-hidden className="mt-0.5 size-4 shrink-0 animate-spin" />}
      {pairing.state === "connected" && (
        <CheckCircle2 aria-hidden className="mt-0.5 size-4 shrink-0 text-emerald-600" />
      )}
      <span className={pairing.state === "failed" ? "text-destructive" : undefined}>
        {pairing.message}
      </span>
    </p>
  );
}

function ErrorText({ message }: { message: string | null }) {
  if (!message) return null;
  return (
    <p role="alert" className="text-sm text-destructive" data-testid="pair-error">
      {message}
    </p>
  );
}

function QrTab({ active, pairing }: { active: boolean; pairing: PairingStatus | null }) {
  const [round, setRound] = useState(0);
  const [qr, setQr] = useState<{ round: number; value: QrPairing } | null>(null);
  const [failure, setFailure] = useState<{ round: number; message: string } | null>(null);
  const activeRef = useRef(active);

  useEffect(() => {
    activeRef.current = active;
  }, [active]);

  useEffect(() => {
    if (!active) return;
    let current = true;
    startQrPairing()
      .then((value) => {
        if (current) setQr({ round, value });
        // Closed before the code arrived: stop the pairing it started.
        else if (!activeRef.current) void cancelPairing().catch(() => undefined);
      })
      .catch((e: unknown) => {
        if (current) setFailure({ round, message: errorMessage(e) });
      });
    return () => {
      current = false;
    };
  }, [active, round]);

  const code = qr?.round === round ? qr.value : null;
  const error = failure?.round === round ? failure.message : null;
  const ended = pairing?.state === "failed";

  return (
    <div className="space-y-3">
      <ol className="list-decimal space-y-1 pl-5 text-sm">
        <li>Connect your phone to the same Wi-Fi as this PC.</li>
        <li>
          On your phone, open <strong>Developer options</strong> &gt;{" "}
          <strong>Wireless debugging</strong> and turn it on.
        </li>
        <li>
          Tap <strong>Pair device with QR code</strong> and scan this code.
        </li>
      </ol>
      <div className="flex min-h-56 items-center justify-center">
        {code ? (
          <img
            src={svgUrl(code.svg)}
            alt="QR code for pairing your phone over Wi-Fi"
            className="size-56 rounded-md bg-white"
            data-testid="qr-code"
          />
        ) : (
          !error && <Loader2 aria-label="Making the QR code" className="size-6 animate-spin" />
        )}
      </div>
      {code && <Progress pairing={pairing} />}
      <ErrorText message={error} />
      {(ended || error) && (
        <Button variant="outline" onClick={() => setRound((r) => r + 1)}>
          Make a new code
        </Button>
      )}
    </div>
  );
}

function CodeTab({ pairing }: { pairing: PairingStatus | null }) {
  const ids = { address: useId(), code: useId(), port: useId() };
  const [address, setAddress] = useState("");
  const [code, setCode] = useState("");
  const [port, setPort] = useState("");
  const [host, setHost] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [done, setDone] = useState<string | null>(null);

  async function pair(e: FormEvent) {
    e.preventDefault();
    setBusy(true);
    setError(null);
    try {
      const outcome = await pairWithCode(address, code);
      if (outcome.kind === "connected") setDone(outcome.name);
      else setHost(outcome.host);
    } catch (err: unknown) {
      setError(errorMessage(err));
    } finally {
      setBusy(false);
    }
  }

  async function connect(e: FormEvent) {
    e.preventDefault();
    setBusy(true);
    setError(null);
    try {
      setDone(await connectWifi(`${host}:${port.trim()}`));
    } catch (err: unknown) {
      setError(errorMessage(err));
    } finally {
      setBusy(false);
    }
  }

  if (done) {
    return (
      <p role="status" className="flex items-center gap-2 text-sm" data-testid="pair-done">
        <CheckCircle2 aria-hidden className="size-4 text-emerald-600" />
        Connected to {done} over Wi-Fi.
      </p>
    );
  }

  if (host) {
    return (
      <form className="space-y-3" onSubmit={(e) => void connect(e)}>
        <p className="text-sm">
          Paired. Now type the port shown at the top of <strong>Wireless debugging</strong>, after{" "}
          {host}:
        </p>
        <div className="space-y-1.5">
          <Label htmlFor={ids.port}>Port</Label>
          <Input
            id={ids.port}
            inputMode="numeric"
            placeholder="41235"
            value={port}
            onChange={(e) => setPort(e.target.value)}
          />
        </div>
        <ErrorText message={error} />
        <Button type="submit" disabled={busy || port.trim() === ""}>
          {busy && <Loader2 aria-hidden className="animate-spin" />}
          Connect
        </Button>
      </form>
    );
  }

  return (
    <form className="space-y-3" onSubmit={(e) => void pair(e)}>
      <p className="text-sm">
        On your phone, open <strong>Wireless debugging</strong> and tap{" "}
        <strong>Pair device with pairing code</strong>. Type what it shows:
      </p>
      <div className="space-y-1.5">
        <Label htmlFor={ids.address}>IP address and port</Label>
        <Input
          id={ids.address}
          placeholder="192.168.1.20:37099"
          value={address}
          onChange={(e) => setAddress(e.target.value)}
        />
      </div>
      <div className="space-y-1.5">
        <Label htmlFor={ids.code}>Wi-Fi pairing code</Label>
        <Input
          id={ids.code}
          inputMode="numeric"
          autoComplete="one-time-code"
          placeholder="123456"
          value={code}
          onChange={(e) => setCode(e.target.value)}
        />
      </div>
      {busy && <Progress pairing={pairing} />}
      <ErrorText message={error} />
      <Button type="submit" disabled={busy || address.trim() === "" || code.trim() === ""}>
        {busy && <Loader2 aria-hidden className="animate-spin" />}
        Pair
      </Button>
    </form>
  );
}

function CableTab({ usbPhone }: { usbPhone: Device | null }) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [done, setDone] = useState<string | null>(null);

  async function setup() {
    setBusy(true);
    setError(null);
    try {
      setDone(await setupWifiWithCable(usbPhone?.serial ?? null));
    } catch (err: unknown) {
      setError(errorMessage(err));
    } finally {
      setBusy(false);
    }
  }

  if (done) {
    return (
      <p role="status" className="flex items-center gap-2 text-sm" data-testid="pair-done">
        <CheckCircle2 aria-hidden className="size-4 text-emerald-600" />
        Connected to {done} over Wi-Fi. You can unplug the cable.
      </p>
    );
  }

  return (
    <div className="space-y-3">
      <p className="text-sm">
        For Android 10 and older. Plug the phone in with USB debugging on, make sure it&apos;s on
        the same Wi-Fi as this PC, then set up Wi-Fi. Afterwards you can unplug the cable.
        Restarting the phone turns this off, so you&apos;d need the cable again.
      </p>
      {usbPhone ? (
        <Button onClick={() => void setup()} disabled={busy}>
          {busy && <Loader2 aria-hidden className="animate-spin" />}
          Set up Wi-Fi for {deviceName(usbPhone)}
        </Button>
      ) : (
        <p className="text-sm text-muted-foreground" data-testid="cable-needs-usb">
          Plug your phone in with a USB cable first.
        </p>
      )}
      <ErrorText message={error} />
    </div>
  );
}

/** Pair over Wi-Fi: QR code, pairing code, or the cable once. */
export function PairDialog({
  open,
  onOpenChange,
  pairing,
  usbPhone,
  initialTab = "qr",
}: PairDialogProps) {
  const [tab, setTab] = useState<PairTab>(initialTab);

  function changeTab(next: string) {
    if (tab === "qr" && next !== "qr") void cancelPairing().catch(() => undefined);
    setTab(next as PairTab);
  }

  function changeOpen(next: boolean) {
    if (!next) void cancelPairing().catch(() => undefined);
    onOpenChange(next);
  }

  return (
    <Dialog open={open} onOpenChange={changeOpen}>
      <DialogContent className="max-h-[calc(100%-2rem)] overflow-y-auto">
        <DialogHeader>
          <DialogTitle>Pair over Wi-Fi</DialogTitle>
          <DialogDescription>
            Android 11 and newer can pair without a cable. Your phone and this PC must be on the
            same Wi-Fi.
          </DialogDescription>
        </DialogHeader>
        <Tabs value={tab} onValueChange={changeTab}>
          <TabsList className="w-full">
            <TabsTrigger value="qr">QR code</TabsTrigger>
            <TabsTrigger value="code">Pairing code</TabsTrigger>
            <TabsTrigger value="cable">Use cable once</TabsTrigger>
          </TabsList>
          <TabsContent value="qr" className="pt-2">
            <QrTab active={open && tab === "qr"} pairing={pairing} />
          </TabsContent>
          <TabsContent value="code" className="pt-2">
            <CodeTab pairing={pairing} />
          </TabsContent>
          <TabsContent value="cable" className="pt-2">
            <CableTab usbPhone={usbPhone} />
          </TabsContent>
        </Tabs>
      </DialogContent>
    </Dialog>
  );
}
