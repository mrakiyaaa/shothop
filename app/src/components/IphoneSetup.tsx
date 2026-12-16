import { CheckCircle2, CircleAlert, ExternalLink, Loader2, QrCode, Smartphone } from "lucide-react";
import { type ReactNode, useEffect, useState } from "react";
import { Button } from "@/components/ui/button";
import { iphoneSetupUrl, iphoneShortcutUrl } from "@/config/iphone";
import {
  type IphonePairing,
  type IphoneStatus,
  errorMessage,
  getIphonePairing,
  openIphoneGuide,
  qrCodeSvg,
  svgUrl,
} from "@/lib/api";
import { iphoneSummary } from "@/lib/iphone";
import { cn } from "@/lib/utils";

function Step({ n, title, children }: { n: number; title: string; children: ReactNode }) {
  return (
    <li className="space-y-2 rounded-xl border p-3">
      <h3 className="text-sm font-semibold">
        {n}. {title}
      </h3>
      <div className="space-y-2 text-sm">{children}</div>
    </li>
  );
}

function Qr({ svg, label, testId }: { svg: string; label: string; testId: string }) {
  return (
    <img
      src={svgUrl(svg)}
      alt={label}
      data-testid={testId}
      width={176}
      height={176}
      className="size-44 rounded-md border bg-white"
    />
  );
}

/** Turns a web link into a QR code (SVG), fetched from the core. */
function useQrSvg(url: string): { svg: string | null; error: string | null } {
  const [state, setState] = useState<{ url: string; svg: string | null; error: string | null }>({
    url: "",
    svg: null,
    error: null,
  });

  useEffect(() => {
    let active = true;
    qrCodeSvg(url)
      .then((svg) => {
        if (active) setState({ url, svg, error: null });
      })
      .catch((e: unknown) => {
        if (active) setState({ url, svg: null, error: errorMessage(e) });
      });
    return () => {
      active = false;
    };
  }, [url]);

  return state.url === url ? state : { svg: null, error: null };
}

/** Opens the iPhone setup guide (`iphoneSetupUrl`) in the default browser. */
function OpenGuide({ variant, children }: { variant: "outline" | "link"; children: ReactNode }) {
  const [error, setError] = useState<string | null>(null);
  return (
    <>
      <Button
        variant={variant}
        size="sm"
        className={variant === "link" ? "h-auto px-0" : undefined}
        onClick={() => {
          setError(null);
          openIphoneGuide().catch((e: unknown) => setError(errorMessage(e)));
        }}
      >
        <ExternalLink aria-hidden data-icon="inline-start" />
        {children}
      </Button>
      {error && (
        <p role="alert" className="text-destructive">
          {error}
        </p>
      )}
    </>
  );
}

function QrOrStatus({
  svg,
  error,
  label,
  testId,
}: {
  svg: string | null;
  error: string | null;
  label: string;
  testId: string;
}) {
  if (svg) return <Qr svg={svg} label={label} testId={testId} />;
  if (error)
    return (
      <p role="alert" className="text-destructive">
        {error}
      </p>
    );
  return <Loader2 aria-hidden className="size-5 animate-spin" />;
}

/**
 * QR 1. Normally a QR code of the setup guide (`iphoneSetupUrl`), to open it on the iPhone, and a
 * button to open it on the PC: everyone builds the shortcut from the guide. If the owner ever
 * sets `iphoneShortcutUrl`, it is the shortcut's iCloud link as a QR code instead.
 */
function ShortcutQr({ url }: { url: string }) {
  const { svg, error } = useQrSvg(url || iphoneSetupUrl);

  if (!url) {
    return (
      <div className="space-y-2" data-testid="shortcut-guide">
        <p className="text-muted-foreground">
          You build the shortcut once on your iPhone. The setup guide shows each step; then come
          back to step 2.
        </p>
        <p>Scan with your iPhone camera to open the setup guide</p>
        <QrOrStatus
          svg={svg}
          error={error}
          label="QR code to open the iPhone setup guide"
          testId="guide-qr"
        />
        <OpenGuide variant="outline">Open the setup guide</OpenGuide>
      </div>
    );
  }
  return (
    <div className="space-y-2">
      <p>
        Scan this with the iPhone's Camera and tap <strong>Add Shortcut</strong>.
      </p>
      <QrOrStatus
        svg={svg}
        error={error}
        label="QR code to install the ShotHop shortcut"
        testId="shortcut-qr"
      />
      <p className="text-xs break-all text-muted-foreground">{url}</p>
      <OpenGuide variant="link">Setup guide</OpenGuide>
    </div>
  );
}

/** QR 2 itself, fetched when it mounts; unmounting forgets it (it holds the token). */
function PairingCode() {
  const [pairing, setPairing] = useState<IphonePairing | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    getIphonePairing()
      .then((p) => {
        if (active) setPairing(p);
      })
      .catch((e: unknown) => {
        if (active) setError(errorMessage(e));
      });
    return () => {
      active = false;
    };
  }, []);

  return (
    <>
      {pairing && (
        <>
          <Qr svg={pairing.qrSvg} label="Pairing QR code for the shortcut" testId="pairing-qr" />
          <p className="text-xs text-muted-foreground" data-testid="pairing-details">
            {pairing.pcName}, {[pairing.host, ...pairing.addresses].filter(Boolean).join(", ")},
            port {pairing.port}
          </p>
        </>
      )}
      {!pairing && !error && <Loader2 aria-hidden className="size-5 animate-spin" />}
      {error && (
        <p role="alert" className="text-destructive">
          {error}
        </p>
      )}
    </>
  );
}

/** QR 2: the pairing data. Shown until a phone uses it, then hidden again. */
function PairingQr({ status }: { status: IphoneStatus }) {
  // The phone's last contact when QR 2 was shown (undefined: hidden). Any
  // newer contact means a phone used the pairing, so the code (it holds
  // the token) is hidden again.
  const [shownWith, setShownWith] = useState<number | null | undefined>(
    status.lastContact === null ? null : undefined,
  );

  // After a reset (no contact any more), show the new code.
  const [prevContact, setPrevContact] = useState(status.lastContact);
  if (prevContact !== status.lastContact) {
    setPrevContact(status.lastContact);
    if (status.lastContact === null) setShownWith(null);
  }

  const visible = shownWith !== undefined && status.lastContact === shownWith;

  if (!visible) {
    return (
      <div className="space-y-2" data-testid="pairing-hidden">
        <p className="flex items-center gap-2">
          <CheckCircle2 aria-hidden className="size-4 text-emerald-600" />
          {status.lastReceived
            ? `Paired. Last screenshot from ${status.lastReceived.phone}.`
            : "Paired. Your iPhone has reached ShotHop."}
        </p>
        <Button variant="outline" size="sm" onClick={() => setShownWith(status.lastContact)}>
          <QrCode aria-hidden data-icon="inline-start" />
          Show the pairing code again
        </Button>
        <p className="text-xs text-muted-foreground">
          For another iPhone, or one that asks to scan again.
        </p>
      </div>
    );
  }
  return (
    <div className="space-y-2">
      <p>
        When the shortcut asks for the pairing code (the first time you run it), point the iPhone at
        this code.
      </p>
      {/* A new port or a new token means new pairing data. */}
      <PairingCode key={`${String(shownWith)}-${status.port}`} />
      <p className="text-xs text-muted-foreground">
        The code works only on your network. Don't share a photo of it.
      </p>
    </div>
  );
}

interface IphoneSetupProps {
  status: IphoneStatus | null;
  /** "Receive from iPhone" is on in Settings. */
  enabled: boolean;
  /** Saving settings. */
  busy: boolean;
  onEnable: () => void;
  onHelp: () => void;
  /** The shortcut's iCloud link (config `iphoneShortcutUrl`). */
  shortcutUrl?: string;
}

/** Everything to set up an iPhone: turn on, install, pair, Back Tap. */
export function IphoneSetup({
  status,
  enabled,
  busy,
  onEnable,
  onHelp,
  shortcutUrl = iphoneShortcutUrl,
}: IphoneSetupProps) {
  const state = enabled ? (status?.state ?? "off") : "off";
  return (
    <div className="space-y-4" data-testid="iphone-setup" data-state={state}>
      <p className="text-sm">
        Your iPhone sends each screenshot to this PC over your Wi-Fi with an Apple Shortcut. No app
        to install from the App Store, no cloud.
      </p>

      <div
        role="status"
        aria-live="polite"
        data-testid="iphone-state"
        className={cn(
          "flex items-start gap-2 rounded-xl border p-3 text-sm",
          state === "error" && "text-destructive",
        )}
      >
        {state === "error" ? (
          <CircleAlert aria-hidden className="mt-0.5 size-4 shrink-0" />
        ) : (
          <Smartphone aria-hidden className="mt-0.5 size-4 shrink-0 text-muted-foreground" />
        )}
        <div className="min-w-0 flex-1 space-y-2">
          <p>
            {!enabled
              ? "Receiving from iPhone is off."
              : state === "listening"
                ? iphoneSummary(status)
                : state === "off"
                  ? "Starting..."
                  : (status?.message ?? "Starting...")}
          </p>
          {state === "listening" && status?.port !== status?.requestedPort && (
            <p className="text-xs text-muted-foreground">{status?.message}</p>
          )}
          {!enabled && (
            <Button size="sm" disabled={busy} onClick={onEnable}>
              Turn on Receive from iPhone
            </Button>
          )}
        </div>
      </div>

      {enabled && state === "listening" && status && (
        <ol className="space-y-3">
          <Step n={1} title={shortcutUrl ? "Install the shortcut" : "Build the shortcut"}>
            <ShortcutQr url={shortcutUrl} />
          </Step>
          <Step n={2} title="Pair it with this PC">
            <PairingQr status={status} />
          </Step>
          <Step n={3} title="Send screenshots with a double tap">
            <p>
              On the iPhone, open{" "}
              <strong>Settings &gt; Accessibility &gt; Touch &gt; Back Tap &gt; Double Tap</strong>{" "}
              and pick <strong>Send to ShotHop</strong>.
            </p>
            <p>
              Now double-tap the back of the iPhone: it takes a screenshot and sends it. Or share
              any screenshot to <strong>Send to ShotHop</strong> from the Share sheet.
            </p>
            <p className="text-muted-foreground">
              The first time, allow Shortcuts to find devices on your local network, and allow
              ShotHop in Windows Firewall on private networks.
            </p>
          </Step>
        </ol>
      )}

      <Button variant="link" size="sm" className="px-0" onClick={onHelp}>
        iPhone not sending?
      </Button>
    </div>
  );
}
