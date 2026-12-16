import type { Metadata } from "next";
import Link from "next/link";
import { IphoneSetupGuide } from "@/components/iphone-setup/guide";
import { brand } from "@/config/brand";

export const metadata: Metadata = {
  title: "iPhone setup",
  description:
    "Step by step: build the free Send to ShotHop shortcut on your iPhone, pair it with ShotHop, turn on Back Tap and paste iPhone screenshots on your PC with Ctrl+V.",
  alternates: { canonical: "/iphone-setup" },
};

export default function IphoneSetupPage() {
  return (
    <article className="mx-auto max-w-5xl px-4 py-12 sm:px-6">
      <h1 className="text-4xl font-bold tracking-tight">Set up your iPhone</h1>
      <p className="mt-4 max-w-2xl text-lg text-muted-foreground">
        Build the free <strong>Send to ShotHop</strong> shortcut once, pair it with ShotHop on your
        PC, and double-tap the back of your iPhone to send a screenshot to the clipboard. The iPhone
        and the PC must be on the same Wi-Fi.
      </p>
      <p className="mt-2 text-sm text-muted-foreground">
        Use the arrow keys or swipe the phone to move between steps. Android?{" "}
        <Link href="/setup" className="text-brand underline underline-offset-4">
          See the Setup guide
        </Link>
        . The same steps on one page:{" "}
        <a
          href={`${brand.repo.url}/blob/master/docs/iphone-shortcut.md`}
          className="text-brand underline underline-offset-4"
        >
          Send to ShotHop recipe
        </a>
        .
      </p>
      <div className="mt-10">
        <IphoneSetupGuide />
      </div>
    </article>
  );
}
