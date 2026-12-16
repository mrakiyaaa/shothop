import type { Metadata } from "next";
import Link from "next/link";
import { Rich } from "@/components/markdown";
import { brand } from "@/config/brand";

export const metadata: Metadata = {
  title: "Setup guide",
  description:
    "Set up ShotHop with a Samsung, Huawei or other Android phone, over USB or Wi-Fi, or with an iPhone through a Shortcut: Developer options, USB debugging, Wireless debugging, pairing and Back Tap.",
  alternates: { canonical: "/setup" },
};

interface BrandGuide {
  id: string;
  name: string;
  hint: string;
  developerOptions: string;
  usb: string[];
  wifi: string[];
}

// Same steps as the app's setup wizard (app/src/lib/phoneGuides.ts).
const brands: BrandGuide[] = [
  {
    id: "samsung",
    name: "Samsung",
    hint: "Galaxy phones with One UI",
    developerOptions:
      'Open **Settings > About phone > Software information** and tap **Build number** 7 times. Enter your PIN if asked. You\'ll see "Developer mode has been turned on".',
    usb: [
      "Go back to **Settings**, open **Developer options** (at the bottom) and turn on **USB debugging**.",
    ],
    wifi: [
      "Connect the phone to the same Wi-Fi as your PC. Open **Settings > Developer options** and turn on **Wireless debugging** (Android 11 or later).",
    ],
  },
  {
    id: "huawei",
    name: "Huawei",
    hint: "EMUI, or HarmonyOS 2, 3 or 4",
    developerOptions:
      "Open **Settings > About phone** and tap **Build number** 7 times (on some models it's **Software version**). Enter your PIN if asked.",
    usb: [
      "Open **Settings > System & updates > Developer options**. Turn on **USB debugging** and **Allow ADB debugging in charge only mode**.",
      "When you plug in the cable, pick **Transfer files** in the **Use USB to** prompt on the phone.",
    ],
    wifi: [
      "Connect the phone to the same Wi-Fi as your PC. Open **Settings > System & updates > Developer options** and turn on **Wireless debugging** if your phone has it.",
      "No **Wireless debugging**? Turn on **USB debugging** instead and use **Use cable once** (below).",
    ],
  },
  {
    id: "other",
    name: "Other Android phones",
    hint: "Pixel, Xiaomi, OnePlus, Motorola and others",
    developerOptions:
      "Open **Settings > About phone** and tap **Build number** 7 times. Enter your PIN if asked. On some phones it's under **Software information** or **Version**.",
    usb: [
      'Open **Settings > System > Developer options** (or search Settings for "Developer") and turn on **USB debugging**.',
    ],
    wifi: [
      "Connect the phone to the same Wi-Fi as your PC. Open **Settings > System > Developer options** and turn on **Wireless debugging** (Android 11 or later).",
      "Android 10 or older? Turn on **USB debugging** instead and use **Use cable once** (below).",
    ],
  },
];

const allowStep =
  "Plug the phone into your PC with a data cable and unlock it. When it asks **Allow USB debugging?**, tick **Always allow from this computer** and tap **Allow**.";

function Steps({ items }: { items: string[] }) {
  return (
    <ol className="list-decimal space-y-2 pl-6">
      {items.map((item) => (
        <li key={item}>
          <Rich text={item} />
        </li>
      ))}
    </ol>
  );
}

const sectionClass = "scroll-mt-6 space-y-4";

const iphoneGuideUrl = `${brand.repo.url}/blob/master/docs/iphone-shortcut.md`;

// Same steps as the app's iPhone panel (app/src/components/IphoneSetup.tsx).
const iphoneSteps = [
  "In ShotHop, open **Settings** and turn on **Receive from iPhone** (or choose **iPhone** in the setup wizard). Windows may ask whether ShotHop can use the network: allow **Private networks**.",
  "Open ShotHop’s **iPhone** panel. Scan the first QR code with the iPhone camera to open the setup guide, and build the **Send to ShotHop** shortcut once by following it.",
  "Run the shortcut once from the Shortcuts app and scan the second QR code, the pairing code. When the iPhone asks to find devices on your local network, tap **Allow**.",
  "On the iPhone, open **Settings > Accessibility > Touch > Back Tap > Double Tap** and pick **Send to ShotHop**.",
  "Double-tap the back of the iPhone. The shortcut takes a screenshot and sends it to ShotHop, which copies it to the clipboard. Press **Ctrl+V** on the PC.",
];

export default function SetupPage() {
  return (
    <article className="mx-auto max-w-3xl px-4 py-12 leading-relaxed sm:px-6">
      <h1 className="text-4xl font-bold tracking-tight">Setup guide</h1>
      <p className="mt-4 text-lg text-muted-foreground">
        ShotHop’s setup wizard walks you through all of this when you first start it. This page has
        the same steps, so you can read them on another screen.
      </p>

      <nav aria-label="On this page" className="mt-8 rounded-xl border p-5">
        <h2 className="font-semibold">On this page</h2>
        <ul className="mt-2 grid gap-1 text-brand sm:grid-cols-2">
          <li>
            <a href="#install" className="underline underline-offset-4">
              1. Install ShotHop
            </a>
          </li>
          <li>
            <a href="#developer-options" className="underline underline-offset-4">
              2. Turn on Developer options
            </a>
          </li>
          <li>
            <a href="#usb" className="underline underline-offset-4">
              3a. Connect over USB
            </a>
          </li>
          <li>
            <a href="#wifi" className="underline underline-offset-4">
              3b. Connect over Wi-Fi
            </a>
          </li>
          <li>
            <a href="#screenshot" className="underline underline-offset-4">
              4. Take a screenshot
            </a>
          </li>
          <li>
            <a href="#iphone" className="underline underline-offset-4">
              iPhone (new in 1.1)
            </a>
          </li>
          <li>
            <a href="#troubleshooting" className="underline underline-offset-4">
              Troubleshooting
            </a>
          </li>
        </ul>
      </nav>

      <div className="mt-12 space-y-14">
        <section id="install" aria-labelledby="install-title" className={sectionClass}>
          <h2 id="install-title" className="text-2xl font-bold tracking-tight">
            1. Install ShotHop
          </h2>
          <Steps
            items={[
              `Download the installer (\`ShotHop_<version>_x64-setup.exe\`) from the [home page](/) or [GitHub Releases](${brand.repo.releasesUrl}). It installs for your user only and needs no admin rights. Prefer no installer? Use the portable zip.`,
              "Windows SmartScreen may warn that it doesn't recognise the app, because the installer isn't code-signed yet. Choose **More info > Run anyway**.",
              "ShotHop starts in the system tray (next to the clock) and opens its setup wizard.",
            ]}
          />
        </section>

        <section
          id="developer-options"
          aria-labelledby="developer-options-title"
          className={sectionClass}
        >
          <h2 id="developer-options-title" className="text-2xl font-bold tracking-tight">
            2. Turn on Developer options
          </h2>
          <p>
            ShotHop reads new screenshots through Android’s debugging bridge (adb), which is built
            into ShotHop. Your phone only allows it after you turn on Developer options, once.
          </p>
          {brands.map((b) => (
            <div key={b.id} id={b.id} className="scroll-mt-6 rounded-xl border p-5">
              <h3 className="font-semibold">
                {b.name} <span className="font-normal text-muted-foreground">({b.hint})</span>
              </h3>
              <p className="mt-2">
                <Rich text={b.developerOptions} />
              </p>
            </div>
          ))}
        </section>

        <section id="usb" aria-labelledby="usb-title" className={sectionClass}>
          <h2 id="usb-title" className="text-2xl font-bold tracking-tight">
            3a. Connect over USB
          </h2>
          <p>
            <Rich text="Works on Android 8 and later. In the wizard, choose **USB**, then:" />
          </p>
          {brands.map((b) => (
            <div key={b.id} className="rounded-xl border p-5">
              <h3 className="mb-2 font-semibold">{b.name}</h3>
              <Steps items={[...b.usb, allowStep]} />
            </div>
          ))}
          <p className="text-muted-foreground">
            The status card then shows your phone’s name and “USB”.
          </p>
        </section>

        <section id="wifi" aria-labelledby="wifi-title" className={sectionClass}>
          <h2 id="wifi-title" className="text-2xl font-bold tracking-tight">
            3b. Connect over Wi-Fi
          </h2>
          <p>
            Wi-Fi pairing works on Android 11 and later, with the phone and the PC on the same
            network. First turn on Wireless debugging:
          </p>
          {brands.map((b) => (
            <div key={b.id} className="rounded-xl border p-5">
              <h3 className="mb-2 font-semibold">{b.name}</h3>
              <Steps items={b.wifi} />
            </div>
          ))}
          <p>
            Then, in ShotHop, open <Rich text="**Pair over Wi-Fi**" /> and pick one of three ways:
          </p>
          <dl className="space-y-4">
            <div>
              <dt className="font-semibold">QR code (easiest)</dt>
              <dd className="text-muted-foreground">
                <Rich text="On the phone, tap **Wireless debugging > Pair device with QR code** and scan the code ShotHop shows." />
              </dd>
            </div>
            <div>
              <dt className="font-semibold">Pairing code</dt>
              <dd className="text-muted-foreground">
                <Rich text="On the phone, tap **Wireless debugging > Pair device with pairing code**, then type the IP address and port and the 6-digit code into ShotHop." />
              </dd>
            </div>
            <div>
              <dt className="font-semibold">Use cable once (Android 10 and older)</dt>
              <dd className="text-muted-foreground">
                Connect over USB first (step 3a). ShotHop switches the phone to Wi-Fi, and you can
                unplug the cable. The phone keeps listening for debugging connections on the network
                until you restart it, so restart it when you’re done.
              </dd>
            </div>
          </dl>
          <p className="text-muted-foreground">
            ShotHop remembers the phone and reconnects on its own next time. When you’re done, it
            reminds you to turn Wireless debugging off.
          </p>
        </section>

        <section id="screenshot" aria-labelledby="screenshot-title" className={sectionClass}>
          <h2 id="screenshot-title" className="text-2xl font-bold tracking-tight">
            4. Take a screenshot
          </h2>
          <p>
            <Rich text="Press **Power** and **Volume down** together, briefly. On Samsung you can also swipe the edge of your hand across the screen; on Huawei, knock twice with a knuckle (if those are on)." />
          </p>
          <p>
            <Rich text="A moment later ShotHop shows **Screenshot copied. Press Ctrl+V to paste.** Paste it into Excel, Word, Teams or anywhere else." />
          </p>
        </section>

        <section id="iphone" aria-labelledby="iphone-title" className={sectionClass}>
          <h2 id="iphone-title" className="text-2xl font-bold tracking-tight">
            iPhone{" "}
            <span className="ml-1 rounded-full bg-brand px-2 py-0.5 align-middle text-sm font-medium text-brand-foreground">
              New in 1.1
            </span>
          </h2>
          <p>
            From ShotHop 1.1 an iPhone can send screenshots too. Apple doesn’t let a PC read an
            iPhone’s photos the way Android allows, so a free Shortcut on the iPhone sends each
            screenshot to ShotHop over your Wi-Fi instead. The iPhone and the PC must be on the same
            network. Nothing goes through the internet.
          </p>
          <p>
            <Link
              href="/iphone-setup"
              className="font-medium text-brand underline underline-offset-4"
            >
              Open the step-by-step iPhone setup guide
            </Link>{" "}
            to build the shortcut once, with a picture for every step. In short:
          </p>
          <Steps items={iphoneSteps} />
          <p className="text-muted-foreground">
            The status card then shows “Last received” with the time and your iPhone’s name. The
            same steps on one page:{" "}
            <a href={iphoneGuideUrl} className="text-brand underline underline-offset-4">
              Send to ShotHop recipe
            </a>
            .
          </p>
        </section>

        <section
          id="troubleshooting"
          aria-labelledby="troubleshooting-title"
          className={sectionClass}
        >
          <h2 id="troubleshooting-title" className="text-2xl font-bold tracking-tight">
            Troubleshooting
          </h2>
          <dl className="space-y-4">
            <div>
              <dt className="font-semibold">ShotHop doesn’t find my phone</dt>
              <dd className="text-muted-foreground">
                Use a data cable (some cables only charge), try another USB port, unlock the phone
                and check USB debugging is still on. On Huawei, pick Transfer files.
              </dd>
            </div>
            <div>
              <dt className="font-semibold">Stuck on “Waiting for you to tap Allow”</dt>
              <dd className="text-muted-foreground">
                Unlock the phone and look for the Allow USB debugging prompt. If it never appears,
                unplug the cable, tap Revoke USB debugging authorizations in Developer options, and
                plug it in again.
              </dd>
            </div>
            <div>
              <dt className="font-semibold">
                Wi-Fi won’t connect on office, school or hotel Wi-Fi
              </dt>
              <dd className="text-muted-foreground">
                Those networks often block devices from talking to each other. Turn on your phone’s
                hotspot and connect the PC to it, or use USB.
              </dd>
            </div>
            <div>
              <dt className="font-semibold">My iPhone doesn’t send screenshots</dt>
              <dd className="text-muted-foreground">
                Check Receive from iPhone is on and both are on the same Wi-Fi; on office, school or
                hotel Wi-Fi, use your iPhone’s Personal Hotspot instead. Allow ShotHop on private
                networks in Windows Firewall, and turn on Shortcuts in the iPhone’s Settings &gt;
                Privacy &amp; Security &gt; Local Network. If the shortcut says to pair again, scan
                the pairing code in ShotHop’s iPhone panel once more.
              </dd>
            </div>
            <div>
              <dt className="font-semibold">HarmonyOS NEXT</dt>
              <dd className="text-muted-foreground">
                Phones on HarmonyOS NEXT don’t offer Android debugging, so ShotHop can’t connect to
                them. HarmonyOS 2, 3 and 4 work.
              </dd>
            </div>
            <div>
              <dt className="font-semibold">Connected, but screenshots aren’t copied</dt>
              <dd className="text-muted-foreground">
                Check copying isn’t paused. ShotHop copies screenshots taken after it connected,
                from Pictures/Screenshots, DCIM/Screenshots and Screenshots; add other folders in
                Settings &gt; Extra screenshot folders.
              </dd>
            </div>
          </dl>
          <p>
            Still stuck?{" "}
            <a href={brand.repo.issuesUrl} className="text-brand underline underline-offset-4">
              Open an issue on GitHub
            </a>{" "}
            and attach the file from ShotHop’s Settings &gt; Export logs.
          </p>
        </section>
      </div>
    </article>
  );
}
