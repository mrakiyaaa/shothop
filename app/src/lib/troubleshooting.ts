// Troubleshooting topics shown in the help panel. Text between ** and ** is bold.
import { iphoneSetupUrl } from "@/config/iphone";
import type { ConnectState } from "@/lib/wizard";

export type TroubleTopic =
  "not_found" | "unauthorized" | "wifi_blocked" | "harmonyos_next" | "not_copied" | "iphone";

export interface TroubleItem {
  id: TroubleTopic;
  title: string;
  steps: string[];
  /** Shows an "Open the setup guide" button (the iPhone setup guide). */
  iphoneGuide?: boolean;
}

export const TROUBLESHOOTING: readonly TroubleItem[] = [
  {
    id: "not_found",
    title: "ShotHop doesn't find my phone",
    steps: [
      "Use a **data cable**. Many cables that came with chargers only charge. Try another cable or another USB port on the PC (not a hub).",
      "Unlock the phone and check **USB debugging** is on in **Developer options**. If Developer options is missing, tap **Build number** 7 times in **Settings > About phone**.",
      "Huawei: when you plug in, pick **Transfer files** in the **Use USB to** prompt, and turn on **Allow ADB debugging in charge only mode** in Developer options.",
      "Turn **USB debugging** off and on again, then unplug and plug the phone back in.",
      "Still nothing? Quit ShotHop from the tray and start it again. Some phones need their maker's USB driver on Windows (Samsung: **Samsung USB Driver for Mobile Phones**).",
    ],
  },
  {
    id: "unauthorized",
    title: 'Stuck on "Waiting for you to tap Allow"',
    steps: [
      "Unlock the phone and look for **Allow USB debugging?**. Tick **Always allow from this computer** and tap **Allow**. The prompt can hide behind the notification shade.",
      "No prompt? Unplug the phone, open **Developer options**, tap **Revoke USB debugging authorizations**, then plug it back in.",
      "Huawei: the prompt only appears in **Transfer files** mode. Pull down the notification shade and tap the USB notification to change the mode.",
      "Tapped **Deny** by mistake? Unplug and plug the phone back in to get the prompt again.",
    ],
  },
  {
    id: "wifi_blocked",
    title: "Wi-Fi won't connect (office, school or hotel Wi-Fi)",
    steps: [
      "Many office, school, hotel and guest networks stop devices on the same Wi-Fi from talking to each other, which blocks ShotHop.",
      "Use your phone's **hotspot** instead: turn on **Mobile hotspot** on the phone, connect this PC to it, then pair again. ShotHop's traffic stays between the phone and the PC and doesn't use mobile data.",
      "Or use a **USB cable**: it works on any network.",
      "On a home network, make sure Windows calls it a **Private** network (Settings > Network & internet > Wi-Fi > your network), and allow ShotHop and adb if Windows Firewall asks.",
      "Phone and PC must be on the same Wi-Fi (not one on the 5 GHz guest network and one on the main network).",
    ],
  },
  {
    id: "harmonyos_next",
    title: "HarmonyOS NEXT isn't supported",
    steps: [
      "Huawei phones with **HarmonyOS NEXT** (HarmonyOS 5 and later, without Android apps) don't use Android's debugging tools, so ShotHop can't connect to them.",
      "**HarmonyOS 2, 3 and 4** and **EMUI** work. Check yours in **Settings > About phone**.",
    ],
  },
  {
    id: "not_copied",
    title: "The phone is connected but screenshots aren't copied",
    steps: [
      "Check that copying isn't **paused** in the main window or the tray menu.",
      "ShotHop copies screenshots taken **after** it connected, not older ones.",
      "ShotHop watches **Pictures/Screenshots**, **DCIM/Screenshots** and **Screenshots**. If your phone saves them elsewhere, add the folder in **Settings > Extra screenshot folders**.",
      "Keep the phone unlocked for a moment after taking the screenshot, so it finishes saving.",
    ],
  },
  {
    id: "iphone",
    title: "My iPhone doesn't send screenshots",
    steps: [
      "The iPhone and this PC must be on the **same Wi-Fi** network. Turn off **Mobile data** for a moment if the shortcut says it can't connect.",
      "Office, school, hotel and guest networks often stop devices from talking to each other. Turn on the iPhone's **Personal Hotspot**, connect this PC to it, and try again (the screenshots stay between the phone and the PC).",
      "The first time ShotHop listens, **Windows Firewall** asks about it. Allow it on **private networks**, and make sure Windows calls your Wi-Fi a **Private** network. On a company laptop this may need an administrator.",
      "On the iPhone, allow the **Local Network** prompt for Shortcuts, or turn it on in **Settings > Privacy & Security > Local Network > Shortcuts**.",
      "Check **Receive from iPhone** is on in Settings, and copying isn't **paused**.",
      "If the shortcut says to pair again, open **iPhone setup** in ShotHop and scan the pairing code once more.",
      `Check each part of the shortcut with the step-by-step guide at **${iphoneSetupUrl.replace("https://", "")}**.`,
    ],
    iphoneGuide: true,
  },
];

/** The topic that fits a connect problem in the setup wizard. */
export function topicFor(connect: ConnectState): TroubleTopic | undefined {
  switch (connect) {
    case "needs_authorization":
      return "unauthorized";
    case "reconnecting":
      return "wifi_blocked";
    case "waiting":
    case "error":
      return "not_found";
    default:
      return undefined;
  }
}
