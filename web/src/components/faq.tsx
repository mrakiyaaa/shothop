import { ChevronDown } from "lucide-react";
import Link from "next/link";
import type { ReactNode } from "react";
import { cn } from "@/lib/utils";

const questions: { q: string; a: ReactNode }[] = [
  {
    q: "Is ShotHop free?",
    a: "Yes. It's free and open source under the MIT License, with no ads, accounts or paid tiers.",
  },
  {
    q: "Which phones and PCs does it work with?",
    a: "Android phones on Android 8 or later over USB, and Android 11 or later over Wi-Fi, including Samsung, Huawei (EMUI and HarmonyOS 2 to 4), Pixel and other brands. From ShotHop 1.1, iPhones can send screenshots too, through a free Shortcut over your Wi-Fi. The PC needs Windows 10 or 11; macOS and Linux aren't supported yet.",
  },
  {
    q: "Do I need to install anything on my phone?",
    a: (
      <>
        No app is needed on the phone. You turn on Developer options and USB debugging (or Wireless
        debugging) once; the{" "}
        <Link href="/setup" className="text-brand underline underline-offset-4">
          setup guide
        </Link>{" "}
        shows how for each brand.
      </>
    ),
  },
  {
    q: "Do my screenshots go to the cloud?",
    a: (
      <>
        Never. They travel from your phone to your PC over your cable or your local Wi-Fi and stay
        there. There are no accounts and no telemetry. See the{" "}
        <Link href="/privacy" className="text-brand underline underline-offset-4">
          privacy page
        </Link>
        .
      </>
    ),
  },
  {
    q: "How fast is it?",
    a: "About two seconds over USB and three over Wi-Fi, from the moment the phone saves the screenshot to the picture being on your clipboard.",
  },
  {
    q: "Where can I paste?",
    a: "Anywhere that accepts a pasted picture: Excel, Word, PowerPoint, Teams, Outlook, Slack and web apps in your browser.",
  },
  {
    q: "Why does Windows warn me when I install it?",
    a: "The installer isn't code-signed yet, so Windows SmartScreen may say it doesn't recognise it. Choose More info, then Run anyway. The source code and checksums for every file are on GitHub.",
  },
  {
    q: "Is it safe to leave USB or Wireless debugging on?",
    a: "Debugging lets a computer you've approved control the phone. ShotHop only reads new screenshots, and reminds you to turn Wireless debugging off when you finish. Turn it off when you're on networks you don't trust.",
  },
];

/** Questions and answers as native disclosure widgets: keyboard accessible, no script. */
export function Faq({ className }: { className?: string }) {
  return (
    <div className={cn("divide-y rounded-xl border bg-background", className)}>
      {questions.map(({ q, a }) => (
        <details key={q} className="group px-5">
          <summary className="flex min-h-12 cursor-pointer list-none items-center justify-between gap-4 py-3 font-medium focus-visible:rounded-md focus-visible:ring-3 focus-visible:ring-ring/60 focus-visible:outline-none [&::-webkit-details-marker]:hidden">
            {q}
            <ChevronDown
              aria-hidden="true"
              className="size-4 shrink-0 text-muted-foreground transition-transform group-open:rotate-180"
            />
          </summary>
          <div className="pb-4 text-muted-foreground">{a}</div>
        </details>
      ))}
    </div>
  );
}
