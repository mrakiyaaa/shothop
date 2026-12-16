// The iPhone setup steps: the one source for the website's /iphone-setup guide and for the
// "Build it" part of docs/iphone-shortcut.md, which must match this file word for word.
//
// After changing anything here, regenerate the doc (src/content/iphone-setup.test.ts checks it):
//
//   UPDATE_IPHONE_DOC=1 pnpm --filter web test
//
// Text uses a little Markdown: **bold**, `code` and [links](https://...).

/** A list item: plain text, or text with a nested bullet list. */
export type SetupItem = string | { text: string; sub: readonly SetupItem[] };

export interface SetupSection {
  /** A small heading inside the step, for long steps. */
  heading?: string;
  /** A paragraph before the list. */
  intro?: string;
  /** Numbered (default) or bullets. Numbering continues across a step's numbered sections. */
  bullets?: boolean;
  items: readonly SetupItem[];
}

export interface SetupStep {
  /** Short title, shown as "Step N of 7" plus this. */
  title: string;
  /** One sentence: what this step does. */
  summary: string;
  sections: readonly SetupSection[];
  /** A closing line after the lists. */
  outro?: string;
  /** Text alternative for the phone illustration of this step. */
  screenAlt: string;
}

export const iphoneSetupSteps: readonly SetupStep[] = [
  {
    title: "Create the shortcut",
    summary:
      "Build the shortcut once on your iPhone (written for iOS 17 and 18). Action names are shown in **bold**; type them into the search box at the bottom of the Shortcuts editor to find them.",
    sections: [
      {
        items: [
          "Open **Shortcuts**, tap **+**, and name the shortcut **Send to ShotHop** (tap the name at the top > **Rename**). The name matters: ShotHop's instructions and Back Tap refer to it.",
        ],
      },
    ],
    screenAlt:
      "The Shortcuts app: the + button is tapped and a new shortcut is renamed Send to ShotHop.",
  },
  {
    title: "Add the actions",
    summary:
      "Add these actions in order. Together they take the image, read the pairing, pick the PC's address, send the image and say how it went.",
    sections: [
      {
        heading: "The image (from the Share sheet, or a new screenshot)",
        items: [
          "Add **If**. Set it to: **Shortcut Input** **does not have any value**.",
          "Inside the If, add **Take Screenshot**. (Optional, see Troubleshooting: add **Wait** 1 second before it.)",
          "After it, add **Set Variable**: name **Photo**, input **Screenshot**.",
          "In the **Otherwise** part, add **Set Variable**: name **Photo**, input **Shortcut Input**.",
          "(**End If** closes the block.)",
        ],
      },
      {
        heading: "The pairing (read it, or scan QR 2 the first time)",
        items: [
          "Add **Get File from Folder**. Folder: **Shortcuts**. File path: `ShotHop/config.json`. Turn **off** **Error If Not Found**.",
          "Add **If**: **File** **does not have any value**.",
          "Inside the If, add **Scan QR/Barcode**.",
          "Add **Get Dictionary from Input**, input **QR/Barcode**.",
          "Add **Get Dictionary Value**: get **Value** for key `v` in **Dictionary**.",
          "Add **If**: **Dictionary Value** **is not** `1`.",
          "Inside that If, add **Show Alert**: title `Not a ShotHop code`, message `Scan the pairing code (QR 2) in ShotHop's iPhone setup.` Turn off **Show Cancel Button**.",
          "Add **Stop This Shortcut**. (The inner **End If** follows.)",
          "After the inner End If, add **Text** and put the **QR/Barcode** variable in it (tap the text field, then pick **QR/Barcode** from the variable bar).",
          "Add **Set Name**: set the name of **Text** to `config.json`.",
          "Add **Save File**: save **Renamed Item** to **Shortcuts**. Turn **off** **Ask Where to Save**. Subpath: `ShotHop/config.json`. Turn **on** **Overwrite If File Exists**.",
          "Add **Set Variable**: name **Config**, input **Dictionary** (from action 9).",
          "In the **Otherwise** part of the outer If, add **Get Dictionary from Input**, input **File**.",
          "Add **Set Variable**: name **Config**, input **Dictionary** (the one from action 18).",
          "(**End If** closes the block.)",
        ],
      },
      {
        heading: "Pick the address",
        intro:
          "ShotHop's pairing data holds the PC's name (`h`, like `desktop-1.local`), its addresses on the network (`ip`) and the port (`p`). Shortcuts can't catch a failed connection (there's no \"try\" action, so **Get Contents of URL** stops the shortcut if an address can't be reached). So the shortcut picks one address before it sends: a saved address on the iPhone's current network if there is one, otherwise the PC's name.",
        items: [
          "Add **Get Current IP Address**: **Local**, **IPv4**.",
          "Add **Split Text**: split **Current IP Address** by **Custom** `.`.",
          "Add **Get Items from List**: get **Items in Range** from index `1` to `3` of **Split Text**.",
          "Add **Combine Text**: combine **Items in Range** with **Custom** `.`.",
          "Add **Text**: put **Combined Text** in it, followed by a dot. (It reads, for example, `192.168.1.`.) Then add **Set Variable**: name **Network**, input **Text**.",
          "Add **Get Dictionary Value**: get **Value** for key `ip` in **Config**.",
          "Add **Repeat with Each** item in **Dictionary Value**.",
          "Inside the repeat, add **If**: **Repeat Item** **begins with** **Network**.",
          "Inside that If, add **Set Variable**: name **Host**, input **Repeat Item**. (**End If**, then **End Repeat**.)",
          "After the repeat, add **If**: **Host** **does not have any value**.",
          "Inside it, add **Get Dictionary Value**: get **Value** for key `h` in **Config**, then **Set Variable**: name **Host**, input **Dictionary Value**. (**End If**.)",
        ],
      },
      {
        heading: "Send it",
        items: [
          "Add **Convert Image**: convert **Photo** to **PNG**. Turn **off** **Preserve Metadata** (show more options).",
          "Add **Get Dictionary Value**: key `p` in **Config**. Then **Set Variable**: name **Port**, input **Dictionary Value**.",
          "Add **Get Dictionary Value**: key `t` in **Config**. Then **Set Variable**: name **Token**, input **Dictionary Value**.",
          "Add **Get Device Details**: **Device Name**.",
          "Add **Text**: `http://` then the **Host** variable, `:`, the **Port** variable, then `/v1/screenshots`. It reads `http://Host:Port/v1/screenshots`.",
          {
            text: "Add **Get Contents of URL** with the URL **Text**. Tap **Show More**:",
            sub: [
              "Method: **POST**.",
              {
                text: "Headers: add three:",
                sub: [
                  "`Authorization` = `Bearer ` (with a space) then the **Token** variable",
                  "`Content-Type` = `image/png`",
                  "`X-ShotHop-Device` = **Device Name**",
                ],
              },
              "Request Body: **File**, and pick **Converted Image**.",
            ],
          },
        ],
      },
      {
        heading: "Say how it went",
        items: [
          "Add **Get Dictionary Value**: key `error` in **Contents of URL**. Then **Set Variable**: name **Problem**, input **Dictionary Value**.",
          "Add **If**: **Problem** **is** `pair_again`.",
          "Inside it, add **Delete Files**, input **File** from action 6 (the saved pairing). Turn **off** **Confirm Before Deleting**. If **File** has no value here (the pairing was scanned in this run), use **Get File from Folder** again first, exactly as in action 6, and delete its result.",
          "Add **Show Notification**: `ShotHop asks to pair again. Run Send to ShotHop again and scan the pairing code in ShotHop.`",
          "Add **Stop This Shortcut**. (**End If**.)",
          "Add **If**: **Problem** **has any value**.",
          "Inside it, add **Get Dictionary Value**: key `message` in **Contents of URL**, then **Show Notification**: `ShotHop: ` followed by **Dictionary Value**. Add **Stop This Shortcut**.",
          "In its **Otherwise** part, add **Show Notification**: `Sent to ShotHop`. Turn **off** **Play Sound** (show more). (**End If**.)",
        ],
      },
    ],
    outro: "Tap **Done**.",
    screenAlt:
      "The shortcut editor fills with actions: Take Screenshot when there's no input, Get File from Folder for config.json, Scan QR/Barcode and Save File when it's missing, Convert Image to PNG, Get Contents of URL as a POST with the Bearer token, and Show Notification Sent to ShotHop.",
  },
  {
    title: "Show it in the Share sheet",
    summary: "Let the shortcut take images from the Share sheet, for example from Photos.",
    sections: [
      {
        items: [
          "Tap the **(i)** (shortcut details) button at the bottom and turn on **Show in Share Sheet**. Close the details.",
          "At the top, the first action now reads **Receive Any input from Share Sheet**. Tap **Any**, deselect everything, and select only **Images**. Tap **If there's no input** and choose **Continue**.",
        ],
      },
    ],
    screenAlt:
      "The shortcut details with Show in Share Sheet turned on, then the first action set to Receive Images from Share Sheet, and Continue if there's no input.",
  },
  {
    title: "Run it once and pair",
    summary: "The first run scans ShotHop's pairing code (QR 2) and saves it on the iPhone.",
    sections: [
      {
        items: [
          'In ShotHop on the PC: **Settings > Receive from iPhone** on, then open **iPhone setup** (the "iPhone setup" link on the status card). QR 2 is on screen.',
          "On the iPhone, run **Send to ShotHop** from the Shortcuts app. Allow **Shortcuts to find devices on your local network** when asked (one time). It takes a screenshot, asks to scan: point it at QR 2.",
          "If Windows Firewall asks about ShotHop, choose **Private networks** and **Allow**.",
          'The PC shows "Screenshot copied". The iPhone shows "Sent to ShotHop".',
        ],
      },
    ],
    screenAlt:
      "A QR scanner reads ShotHop's pairing code, then the iPhone asks to let Shortcuts find devices on the local network, and Allow is tapped.",
  },
  {
    title: "Turn on Back Tap",
    summary: "Double-tapping the back of the iPhone will run the shortcut.",
    sections: [
      {
        items: [
          "On the iPhone, open **Settings > Accessibility > Touch > Back Tap > Double Tap** and choose **Send to ShotHop**.",
        ],
      },
    ],
    screenAlt:
      "The iPhone Settings path: Accessibility, Touch, Back Tap, Double Tap, and Send to ShotHop ticked.",
  },
  {
    title: "Test it",
    summary: "Take a screenshot with Back Tap and paste it on the PC.",
    sections: [
      {
        items: [
          'Double-tap the back of the iPhone. It shows "Sent to ShotHop".',
          'On the PC, ShotHop shows "Screenshot copied". Press **Ctrl+V** in Excel, Word, Teams or anywhere else.',
          "From Photos: open a screenshot, tap **Share**, choose **Send to ShotHop**.",
        ],
      },
    ],
    screenAlt:
      "A double tap on the back of the iPhone, the notification Sent to ShotHop, and Ctrl+V on the PC.",
  },
  {
    title: "Troubleshooting",
    summary: "If nothing arrives on the PC, check these.",
    sections: [
      {
        bullets: true,
        items: [
          "**Same Wi-Fi.** The iPhone and the PC must be on the same network, and **Receive from iPhone** must be on in ShotHop's Settings.",
          "**Windows Firewall.** If it asks about ShotHop, choose **Private networks** and **Allow**. If you said no, allow ShotHop on private networks in Windows Security > Firewall & network protection.",
          "**Office, hotel and guest Wi-Fi** often block devices from reaching each other. Use the iPhone's Personal Hotspot with the PC connected to it.",
          "**Local Network.** If the iPhone never asked, turn on **Shortcuts** in the iPhone's **Settings > Privacy & Security > Local Network**.",
          "**Pair again** after **Reset iPhone pairing** in ShotHop, or when the PC's address changed (the shortcut stops with \"Could not connect to the server\"): delete `Shortcuts/ShotHop/config.json` in the Files app if it's still there, run **Send to ShotHop** and scan QR 2 again.",
          '**The "running" banner in the screenshot.** When Back Tap starts the shortcut, iOS may show a small Shortcuts banner at the top; it can end up in the screenshot. If it does, add **Wait** `1` second right before **Take Screenshot** (step 2, action 2).',
        ],
      },
    ],
    screenAlt:
      "A checklist: same Wi-Fi, allow ShotHop in Windows Firewall, use the Personal Hotspot on office Wi-Fi, and scan QR 2 again after Reset iPhone pairing.",
  },
];

function renderItems(items: readonly SetupItem[], indent: string, first: number | null): string[] {
  const lines: string[] = [];
  items.forEach((item, i) => {
    const marker = first === null ? "-" : `${first + i}.`;
    const text = typeof item === "string" ? item : item.text;
    lines.push(`${indent}${marker} ${text}`);
    if (typeof item !== "string") {
      lines.push(...renderItems(item.sub, indent + " ".repeat(marker.length + 1), null));
    }
  });
  return lines;
}

/** The steps as Markdown, exactly as they appear in docs/iphone-shortcut.md. */
export function iphoneSetupMarkdown(steps: readonly SetupStep[] = iphoneSetupSteps): string {
  const out: string[] = [];
  steps.forEach((step, i) => {
    out.push(`## Step ${i + 1}. ${step.title}`, "", step.summary, "");
    let number = 1;
    for (const section of step.sections) {
      if (section.heading) out.push(`### ${section.heading}`, "");
      if (section.intro) out.push(section.intro, "");
      out.push(...renderItems(section.items, "", section.bullets ? null : number), "");
      if (!section.bullets) number += section.items.length;
    }
    if (step.outro) out.push(step.outro, "");
  });
  return out.join("\n").trimEnd() + "\n";
}

/** Numbered sections' first numbers, for `<ol start>` on the website. */
export function sectionStarts(step: SetupStep): number[] {
  let number = 1;
  return step.sections.map((section) => {
    const start = number;
    if (!section.bullets) number += section.items.length;
    return start;
  });
}
