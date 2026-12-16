import type { Metadata } from "next";
import Link from "next/link";
import {
  Bell,
  Cable,
  FolderDown,
  History,
  Lock,
  Package,
  RefreshCw,
  Send,
  Smartphone,
  Wifi,
} from "lucide-react";
import { DemoPlaceholder } from "@/components/demo-placeholder";
import { DownloadButton } from "@/components/download-button";
import { Faq } from "@/components/faq";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { brand } from "@/config/brand";
import { getDownload } from "@/lib/github";

export const metadata: Metadata = {
  alternates: { canonical: "/" },
};

const steps = [
  {
    title: "Connect your phone",
    text: "Plug in a USB cable, or pair over Wi-Fi with a QR code. The setup wizard walks you through turning on USB debugging once.",
  },
  {
    title: "Take a screenshot",
    text: "Use your phone's usual buttons. ShotHop notices the new screenshot within about a second.",
  },
  {
    title: "Paste it on your PC",
    text: "Press Ctrl+V in Excel, Word, Teams, Outlook or your browser. The picture is already on the clipboard.",
  },
] as const;

interface Feature {
  icon: typeof Cable;
  title: string;
  text: string;
  /** Marks a feature added after 1.0. */
  since?: string;
  /** A link after the text. */
  link?: { href: string; label: string };
}

const features: readonly Feature[] = [
  {
    icon: Cable,
    title: "USB or Wi-Fi",
    text: "Works over a cable on Android 8 and later, or wirelessly on Android 11 and later. Switch any time.",
  },
  {
    icon: Wifi,
    title: "Reconnects by itself",
    text: "Remembers your phone, reconnects after a drop, and copies screenshots taken while it was away.",
  },
  {
    icon: Smartphone,
    title: "Samsung, Huawei and more",
    text: "Watches each brand's screenshot folders, and you can add your own.",
  },
  {
    icon: Send,
    title: "iPhone too",
    text: "Double-tap the back of your iPhone and a free Shortcut sends the screenshot to ShotHop over your Wi-Fi.",
    since: "1.1",
    link: { href: "/iphone-setup", label: "iPhone setup guide" },
  },
  {
    icon: FolderDown,
    title: "Keeps a copy",
    text: "Saves every screenshot to your Pictures folder too, or not at all if you prefer.",
  },
  {
    icon: History,
    title: "Last 20 at hand",
    text: "Click a recent screenshot to copy it again. Shrink images before copying if you like.",
  },
  {
    icon: Bell,
    title: "Quiet in the tray",
    text: "A small notification and chime when a copy lands, both optional. Pause whenever you want.",
  },
  {
    icon: Lock,
    title: "Private by design",
    text: "No account, no cloud, no telemetry. Screenshots go from your phone to your PC and nowhere else.",
  },
  {
    icon: RefreshCw,
    title: "Keeps itself up to date",
    text: "A banner tells you when a new version is out. It updates only when you click.",
  },
  {
    icon: Package,
    title: "Nothing else to install",
    text: "Android's adb tool is built in. A per-user installer that needs no admin rights, or a portable zip.",
  },
];

export default async function Home() {
  const download = await getDownload();
  return (
    <>
      <section className="mx-auto grid max-w-5xl items-center gap-10 px-4 pt-12 pb-16 sm:px-6 md:grid-cols-2 md:pt-20">
        <div className="flex flex-col items-center text-center sm:items-start sm:text-left">
          <p className="mb-3 text-sm font-medium text-brand">Free and open source for Windows</p>
          <h1 className="text-4xl font-bold tracking-tight text-balance sm:text-5xl">
            {brand.promise}
          </h1>
          <p className="mt-5 text-lg text-pretty text-muted-foreground">
            ShotHop copies every new Android screenshot to your Windows clipboard over USB or Wi-Fi,
            ready for Ctrl+V. No emailing yourself, no cloud, no cables to fiddle with.
          </p>
          <DownloadButton download={download} className="mt-8" />
          <p className="mt-4 text-sm text-muted-foreground">
            New to it?{" "}
            <Link href="/setup" className="text-brand underline underline-offset-4">
              Read the setup guide
            </Link>{" "}
            or{" "}
            <a href={brand.repo.url} className="text-brand underline underline-offset-4">
              view the source on GitHub
            </a>
            .
          </p>
        </div>
        <DemoPlaceholder />
      </section>

      <section aria-labelledby="how" className="border-t bg-muted/40">
        <div className="mx-auto max-w-5xl px-4 py-16 sm:px-6">
          <h2 id="how" className="text-3xl font-bold tracking-tight">
            How it works
          </h2>
          <ol className="mt-8 grid gap-6 md:grid-cols-3">
            {steps.map((step, i) => (
              <li key={step.title} className="flex gap-4">
                <span
                  aria-hidden="true"
                  className="flex size-9 shrink-0 items-center justify-center rounded-full bg-brand font-semibold text-brand-foreground"
                >
                  {i + 1}
                </span>
                <div>
                  <h3 className="font-semibold">{step.title}</h3>
                  <p className="mt-1 text-muted-foreground">{step.text}</p>
                </div>
              </li>
            ))}
          </ol>
        </div>
      </section>

      <section aria-labelledby="features" className="mx-auto max-w-5xl px-4 py-16 sm:px-6">
        <h2 id="features" className="text-3xl font-bold tracking-tight">
          Features
        </h2>
        <ul className="mt-8 grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
          {features.map(({ icon: Icon, title, text, since, link }) => (
            <li key={title}>
              <Card className="h-full">
                <CardHeader>
                  <Icon aria-hidden="true" className="size-5 text-brand" />
                  <CardTitle>
                    <h3>
                      {title}
                      {since ? (
                        <span className="ml-2 rounded-full bg-brand px-2 py-0.5 align-middle text-xs font-medium text-brand-foreground">
                          New in {since}
                        </span>
                      ) : null}
                    </h3>
                  </CardTitle>
                </CardHeader>
                <CardContent className="text-muted-foreground">
                  {text}
                  {link ? (
                    <>
                      {" "}
                      <Link href={link.href} className="text-brand underline underline-offset-4">
                        {link.label}
                      </Link>
                    </>
                  ) : null}
                </CardContent>
              </Card>
            </li>
          ))}
        </ul>
      </section>

      <section aria-labelledby="faq" className="border-t bg-muted/40">
        <div className="mx-auto max-w-3xl px-4 py-16 sm:px-6">
          <h2 id="faq" className="text-3xl font-bold tracking-tight">
            Questions
          </h2>
          <Faq className="mt-8" />
        </div>
      </section>

      <section className="mx-auto flex max-w-5xl flex-col items-center px-4 py-16 text-center sm:px-6">
        <h2 className="text-3xl font-bold tracking-tight">Ready to stop emailing yourself?</h2>
        <p className="mt-3 text-muted-foreground">
          Install ShotHop, connect your phone once, and paste.
        </p>
        <DownloadButton download={download} id="download-bottom" className="mt-6 sm:items-center" />
      </section>
    </>
  );
}
