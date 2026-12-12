// What to do on the phone, per brand and connection, for the setup wizard.
// Text between ** and ** is shown in bold. Pictures are placeholders until
// real phone screenshots replace them (see src/assets/wizard/README.md).
import allowUsbDebugging from "@/assets/wizard/allow-usb-debugging.svg";
import huaweiBuildNumber from "@/assets/wizard/huawei-build-number.svg";
import huaweiUsbDebugging from "@/assets/wizard/huawei-usb-debugging.svg";
import huaweiUsbMode from "@/assets/wizard/huawei-usb-mode.svg";
import huaweiWirelessDebugging from "@/assets/wizard/huawei-wireless-debugging.svg";
import otherBuildNumber from "@/assets/wizard/other-build-number.svg";
import otherUsbDebugging from "@/assets/wizard/other-usb-debugging.svg";
import otherWirelessDebugging from "@/assets/wizard/other-wireless-debugging.svg";
import samsungBuildNumber from "@/assets/wizard/samsung-build-number.svg";
import samsungUsbDebugging from "@/assets/wizard/samsung-usb-debugging.svg";
import samsungWirelessDebugging from "@/assets/wizard/samsung-wireless-debugging.svg";
import takeScreenshot from "@/assets/wizard/take-screenshot.svg";
import type { WizardBrand, WizardMethod } from "@/lib/wizard";

export interface GuideStep {
  text: string;
  /** A picture of the phone screen for this step. */
  image?: { src: string; alt: string };
}

export interface BrandInfo {
  id: WizardBrand;
  name: string;
  hint: string;
}

export const BRANDS: readonly BrandInfo[] = [
  { id: "samsung", name: "Samsung", hint: "Galaxy phones with One UI" },
  { id: "huawei", name: "Huawei", hint: "EMUI, or HarmonyOS 2, 3 or 4" },
  { id: "other", name: "Another Android phone", hint: "Pixel, Xiaomi, OnePlus, Motorola..." },
];

export function brandName(brand: WizardBrand | null): string {
  return BRANDS.find((b) => b.id === brand)?.name ?? "Android phone";
}

const developerOptions: Record<WizardBrand, GuideStep> = {
  samsung: {
    text: 'Open **Settings > About phone > Software information** and tap **Build number** 7 times. Enter your PIN if asked. You\'ll see "Developer mode has been turned on".',
    image: {
      src: samsungBuildNumber,
      alt: "Samsung Software information screen with Build number",
    },
  },
  huawei: {
    text: "Open **Settings > About phone** and tap **Build number** 7 times (on some models it's **Software version**). Enter your PIN if asked.",
    image: { src: huaweiBuildNumber, alt: "Huawei About phone screen with Build number" },
  },
  other: {
    text: "Open **Settings > About phone** and tap **Build number** 7 times. Enter your PIN if asked. On some phones it's under **Software information** or **Version**.",
    image: { src: otherBuildNumber, alt: "Android About phone screen with Build number" },
  },
};

const usbSteps: Record<WizardBrand, GuideStep[]> = {
  samsung: [
    {
      text: "Go back to **Settings**, open **Developer options** (at the bottom) and turn on **USB debugging**.",
      image: { src: samsungUsbDebugging, alt: "Samsung Developer options with USB debugging on" },
    },
  ],
  huawei: [
    {
      text: "Open **Settings > System & updates > Developer options**. Turn on **USB debugging** and **Allow ADB debugging in charge only mode**.",
      image: { src: huaweiUsbDebugging, alt: "Huawei Developer options with USB debugging on" },
    },
    {
      text: "When you plug in the cable, pick **Transfer files** in the **Use USB to** prompt on the phone.",
      image: { src: huaweiUsbMode, alt: "Huawei Use USB to prompt with Transfer files picked" },
    },
  ],
  other: [
    {
      text: 'Open **Settings > System > Developer options** (or search Settings for "Developer") and turn on **USB debugging**.',
      image: { src: otherUsbDebugging, alt: "Android Developer options with USB debugging on" },
    },
  ],
};

/** Plugging in and tapping Allow. */
export const allowStep: GuideStep = {
  text: "Plug the phone into this PC with a data cable and unlock it. When it asks **Allow USB debugging?**, tick **Always allow from this computer** and tap **Allow**.",
  image: { src: allowUsbDebugging, alt: "The Allow USB debugging prompt on the phone" },
};

const wifiSteps: Record<WizardBrand, GuideStep[]> = {
  samsung: [
    {
      text: "Connect the phone to the same Wi-Fi as this PC. Then open **Settings > Developer options** and turn on **Wireless debugging** (Android 11 or later).",
      image: {
        src: samsungWirelessDebugging,
        alt: "Samsung Developer options with Wireless debugging",
      },
    },
  ],
  huawei: [
    {
      text: "Connect the phone to the same Wi-Fi as this PC. Open **Settings > System & updates > Developer options** and turn on **Wireless debugging** if your phone has it.",
      image: {
        src: huaweiWirelessDebugging,
        alt: "Huawei Developer options with Wireless debugging",
      },
    },
    {
      text: "No **Wireless debugging**? Turn on **USB debugging** instead; on the next screen use **Use cable once** to switch to Wi-Fi with a cable.",
    },
  ],
  other: [
    {
      text: "Connect the phone to the same Wi-Fi as this PC. Open **Settings > System > Developer options** and turn on **Wireless debugging** (Android 11 or later).",
      image: { src: otherWirelessDebugging, alt: "Android Wireless debugging screen" },
    },
    {
      text: "Android 10 or older? Turn on **USB debugging** instead and use **Use cable once** on the next screen.",
    },
  ],
};

/** The steps to do on the phone before connecting. */
export function phoneSteps(brand: WizardBrand, method: WizardMethod): GuideStep[] {
  const steps = method === "usb" ? [...usbSteps[brand], allowStep] : wifiSteps[brand];
  return [developerOptions[brand], ...steps];
}

/** How to take a screenshot, per brand. */
export function screenshotHint(brand: WizardBrand | null): GuideStep {
  const extra =
    brand === "samsung"
      ? " You can also swipe the edge of your hand across the screen, if palm swipe is on."
      : brand === "huawei"
        ? " You can also knock twice on the screen with a knuckle, if that's on."
        : "";
  return {
    text: `Press **Power** and **Volume down** together, briefly.${extra}`,
    image: { src: takeScreenshot, alt: "Pressing Power and Volume down together" },
  };
}

/** Splits `**bold**` markup into plain and bold parts. */
export function emphasisParts(text: string): { text: string; bold: boolean }[] {
  return text
    .split("**")
    .map((part, i) => ({ text: part, bold: i % 2 === 1 }))
    .filter((p) => p.text.length > 0);
}
