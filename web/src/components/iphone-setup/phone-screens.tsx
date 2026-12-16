// Phone illustrations for the iPhone setup guide: simple sketches of each step's screen, drawn
// with HTML/CSS and generic icons (no Apple artwork, screenshots or fonts). Each card slides in
// one after another (the `phone-card` class in globals.css); with reduced motion they're all
// shown at once.
import type { CSSProperties, ReactNode } from "react";
import {
  Accessibility,
  Bell,
  Camera,
  Check,
  ChevronRight,
  FileText,
  Globe,
  Hand,
  ImageIcon,
  Keyboard,
  Plus,
  QrCode,
  RefreshCw,
  Save,
  Shield,
  Share,
  Wifi,
  type LucideIcon,
} from "lucide-react";

type Card =
  | { kind: "row"; icon: LucideIcon; title: string; detail?: string; done?: boolean }
  | { kind: "path"; title: string; done?: boolean }
  | { kind: "toggle"; title: string }
  | { kind: "field"; label: string; value: string }
  | { kind: "button"; icon: LucideIcon; title: string }
  | { kind: "qr" }
  | { kind: "dialog"; title: string; button: string }
  | { kind: "banner"; title: string; detail: string }
  | { kind: "keys"; keys: string[]; detail: string };

interface Screen {
  title: string;
  cards: Card[];
}

/** One screen per step of `iphoneSetupSteps`, in the same order. */
export const phoneScreens: Screen[] = [
  {
    title: "Shortcuts",
    cards: [
      { kind: "button", icon: Plus, title: "New shortcut" },
      { kind: "field", label: "Rename", value: "Send to ShotHop" },
      {
        kind: "row",
        icon: Check,
        title: "Send to ShotHop",
        detail: "Ready for actions",
        done: true,
      },
    ],
  },
  {
    title: "Send to ShotHop",
    cards: [
      { kind: "row", icon: Camera, title: "Take Screenshot", detail: "If there's no input" },
      { kind: "row", icon: FileText, title: "Get File from Folder", detail: "ShotHop/config.json" },
      { kind: "row", icon: QrCode, title: "Scan QR/Barcode", detail: "If the file is missing" },
      { kind: "row", icon: Save, title: "Save File", detail: "ShotHop/config.json" },
      { kind: "row", icon: ImageIcon, title: "Convert Image", detail: "to PNG" },
      { kind: "row", icon: Globe, title: "Get Contents of URL", detail: "POST · Bearer token" },
      { kind: "row", icon: Bell, title: "Show Notification", detail: "Sent to ShotHop" },
    ],
  },
  {
    title: "Details",
    cards: [
      { kind: "toggle", title: "Show in Share Sheet" },
      { kind: "row", icon: Share, title: "Receive Images", detail: "from Share Sheet" },
      { kind: "row", icon: ChevronRight, title: "If there's no input", detail: "Continue" },
    ],
  },
  {
    title: "Scan QR 2",
    cards: [
      { kind: "qr" },
      {
        kind: "dialog",
        title: "Allow Shortcuts to find devices on your local network?",
        button: "Allow",
      },
      { kind: "row", icon: Check, title: "Paired with your PC", done: true },
    ],
  },
  {
    title: "Settings",
    cards: [
      { kind: "path", title: "Accessibility" },
      { kind: "path", title: "Touch" },
      { kind: "path", title: "Back Tap" },
      { kind: "path", title: "Double Tap" },
      { kind: "path", title: "Send to ShotHop", done: true },
    ],
  },
  {
    title: "Test",
    cards: [
      { kind: "row", icon: Hand, title: "Double-tap", detail: "the back of the iPhone" },
      { kind: "banner", title: "Shortcuts", detail: "Sent to ShotHop" },
      { kind: "keys", keys: ["Ctrl", "V"], detail: "on your PC" },
    ],
  },
  {
    title: "Checklist",
    cards: [
      { kind: "row", icon: Wifi, title: "Same Wi-Fi", detail: "iPhone and PC", done: true },
      { kind: "row", icon: Shield, title: "Firewall", detail: "Allow on private networks" },
      { kind: "row", icon: Wifi, title: "Office Wi-Fi?", detail: "Use Personal Hotspot" },
      { kind: "row", icon: RefreshCw, title: "Reset pairing?", detail: "Scan QR 2 again" },
    ],
  },
];

const cardBase = "phone-card rounded-xl bg-card text-card-foreground shadow-sm ring-1 ring-border";

function IconTile({ icon: Icon, done }: { icon: LucideIcon; done?: boolean }) {
  return (
    <span
      className={`flex size-7 shrink-0 items-center justify-center rounded-lg ${
        done ? "bg-emerald-600 text-white" : "bg-brand text-brand-foreground"
      }`}
    >
      <Icon className="size-4" aria-hidden="true" />
    </span>
  );
}

// A made-up QR-like pattern: three corner squares and a fixed scatter of dots.
const qrDots = [
  [9, 2],
  [11, 3],
  [9, 5],
  [12, 6],
  [2, 9],
  [5, 10],
  [8, 9],
  [10, 10],
  [13, 9],
  [16, 10],
  [18, 9],
  [9, 12],
  [12, 13],
  [15, 12],
  [17, 14],
  [10, 15],
  [13, 16],
  [16, 17],
  [11, 18],
  [18, 18],
];

function QrSketch() {
  const corner = (x: number, y: number) => (
    <g key={`${x}-${y}`}>
      <rect x={x} y={y} width={7} height={7} rx={1} fill="none" stroke="currentColor" />
      <rect x={x + 2} y={y + 2} width={3} height={3} fill="currentColor" />
    </g>
  );
  return (
    <svg viewBox="0 0 21 21" className="size-24" aria-hidden="true">
      {corner(0.5, 0.5)}
      {corner(13.5, 0.5)}
      {corner(0.5, 13.5)}
      {qrDots.map(([x, y]) => (
        <rect key={`${x}-${y}`} x={x} y={y} width={1.6} height={1.6} fill="currentColor" />
      ))}
    </svg>
  );
}

function renderCard(card: Card): ReactNode {
  switch (card.kind) {
    case "row":
      return (
        <div className={`${cardBase} flex items-center gap-2.5 px-2.5 py-2`}>
          <IconTile icon={card.icon} done={card.done} />
          <span className="min-w-0">
            <span className="block truncate text-[0.78rem] font-semibold">{card.title}</span>
            {card.detail ? (
              <span className="block truncate text-[0.7rem] text-muted-foreground">
                {card.detail}
              </span>
            ) : null}
          </span>
        </div>
      );
    case "path":
      return (
        <div className={`${cardBase} flex items-center justify-between px-3 py-2 text-[0.8rem]`}>
          <span className="flex items-center gap-2">
            {card.done ? null : (
              <Accessibility className="size-3.5 text-muted-foreground" aria-hidden="true" />
            )}
            <span className={card.done ? "font-semibold" : ""}>{card.title}</span>
          </span>
          {card.done ? (
            <Check className="size-4 text-emerald-600" aria-hidden="true" />
          ) : (
            <ChevronRight className="size-4 text-muted-foreground" aria-hidden="true" />
          )}
        </div>
      );
    case "toggle":
      return (
        <div className={`${cardBase} flex items-center justify-between px-3 py-2.5 text-[0.8rem]`}>
          <span className="font-semibold">{card.title}</span>
          <span className="flex h-5 w-9 items-center justify-end rounded-full bg-emerald-600 p-0.5">
            <span className="size-4 rounded-full bg-white shadow" />
          </span>
        </div>
      );
    case "field":
      return (
        <div className={`${cardBase} px-3 py-2`}>
          <span className="block text-[0.7rem] text-muted-foreground">{card.label}</span>
          <span className="block border-b-2 border-brand pb-0.5 text-[0.85rem] font-semibold">
            {card.value}
          </span>
        </div>
      );
    case "button":
      return (
        <div className="phone-card flex items-center gap-2 self-end rounded-full bg-brand px-3 py-1.5 text-[0.78rem] font-semibold text-brand-foreground shadow-sm">
          <card.icon className="size-4" aria-hidden="true" />
          {card.title}
        </div>
      );
    case "qr":
      return (
        <div className="phone-card mx-auto rounded-2xl border-2 border-dashed border-brand p-3 text-foreground">
          <QrSketch />
        </div>
      );
    case "dialog":
      return (
        <div className={`${cardBase} overflow-hidden text-center`}>
          <p className="px-3 pt-3 pb-2 text-[0.75rem] leading-snug font-semibold">{card.title}</p>
          <div className="grid grid-cols-2 border-t text-[0.78rem]">
            <span className="py-2 text-muted-foreground">Don&apos;t Allow</span>
            <span className="border-l py-2 font-semibold text-brand">{card.button}</span>
          </div>
        </div>
      );
    case "banner":
      return (
        <div className={`${cardBase} flex items-center gap-2.5 px-2.5 py-2`}>
          <IconTile icon={Bell} />
          <span>
            <span className="block text-[0.65rem] tracking-wide text-muted-foreground uppercase">
              {card.title}
            </span>
            <span className="block text-[0.8rem] font-semibold">{card.detail}</span>
          </span>
        </div>
      );
    case "keys":
      return (
        <div className={`${cardBase} flex items-center gap-2 px-3 py-2.5`}>
          <Keyboard className="size-4 text-muted-foreground" aria-hidden="true" />
          {card.keys.map((key, i) => (
            <span key={key} className="flex items-center gap-1">
              {i > 0 ? <span className="text-[0.7rem] text-muted-foreground">+</span> : null}
              <kbd className="rounded-md border border-b-2 bg-muted px-1.5 py-0.5 font-mono text-[0.75rem]">
                {key}
              </kbd>
            </span>
          ))}
          <span className="text-[0.7rem] text-muted-foreground">{card.detail}</span>
        </div>
      );
  }
}

/**
 * The phone frame with one step's screen. `label` is the text alternative; the drawing inside
 * is decorative. Changing `step` remounts the cards, which replays their animation.
 */
export function PhoneMockup({ step, label }: { step: number; label: string }) {
  const screen = phoneScreens[step];
  return (
    <div
      role="img"
      aria-label={label}
      data-testid="phone"
      className="relative mx-auto aspect-[9/19] w-full rounded-[2.6rem] border-[6px] border-neutral-800 bg-neutral-800 shadow-xl dark:border-neutral-700 dark:bg-neutral-700"
    >
      <div className="absolute inset-0 overflow-hidden rounded-[2.2rem] bg-muted">
        <div className="mx-auto mt-2 h-5 w-20 rounded-full bg-neutral-800 dark:bg-neutral-700" />
        <div key={step} className="flex h-full flex-col gap-2 px-3 pt-3">
          <p className="phone-card px-1 text-lg font-bold tracking-tight" style={delay(0)}>
            {screen.title}
          </p>
          {screen.cards.map((card, i) => (
            <div key={i} style={delay(i + 1)} className="phone-slot flex flex-col">
              {renderCard(card)}
            </div>
          ))}
        </div>
      </div>
    </div>
  );
}

function delay(i: number): CSSProperties {
  return { "--i": i } as CSSProperties;
}
