// Renders each screen of the app into docs/screens/ with Playwright and the
// Microsoft Edge that ships with Windows (no browser download).
//
// The UI runs on the Vite dev server with a fake Tauri core: every command
// answers from the scene below, and events are sent from the scene too.
//
//   pnpm --filter app screens
import { mkdir } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright-core";
import { createServer } from "vite";

const here = path.dirname(fileURLToPath(import.meta.url));
const appDir = path.resolve(here, "..");
const outDir = path.resolve(appDir, "..", "docs", "screens");

/** A made-up phone screenshot as an SVG data URL. */
function shot(hue, i) {
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="90" height="200" viewBox="0 0 90 200">
<rect width="90" height="200" fill="hsl(${hue} 30% 96%)"/>
<rect width="90" height="22" fill="hsl(${hue} 55% 45%)"/>
<rect x="8" y="32" width="74" height="40" rx="4" fill="hsl(${hue} 50% 80%)"/>
${[0, 1, 2, 3, 4, 5]
  .map(
    (r) =>
      `<rect x="8" y="${84 + r * 16}" width="${40 + ((r * 13 + i * 7) % 34)}" height="6" rx="3" fill="hsl(${hue} 10% 70%)"/>`,
  )
  .join("")}
</svg>`;
  return `data:image/svg+xml;base64,${Buffer.from(svg).toString("base64")}`;
}

const now = Date.UTC(2026, 11, 12, 9, 30, 0);
const samsung = {
  serial: "R5CT1234ABC",
  state: "device",
  transport: "usb",
  model: "SM S918B",
  product: "dm3qxxx",
};
const samsungWifi = { ...samsung, serial: "192.168.1.20:41235", transport: "wifi" };

function history(n) {
  return Array.from({ length: n }, (_, i) => ({
    id: n - i,
    file: `Screenshot_20261212-09${String(29 - i).padStart(2, "0")}00.png`,
    localPath: null,
    time: now - i * 60_000,
    device: "SM S918B",
    serial: samsung.serial,
    width: 1080,
    height: 2340,
    latencyMs: 520,
    thumbnail: shot((i * 47) % 360, i),
  }));
}

const settings = {
  settings: {
    keepCopies: true,
    saveFolder: null,
    sound: true,
    notifications: true,
    startWithWindows: true,
    imageScale: 75,
    customFolders: ["/sdcard/Download/Screenshots"],
    wifiReminder: true,
    setupDone: true,
    checkUpdates: true,
    iphoneReceiver: true,
    iphonePort: 47800,
  },
  defaultSaveFolder: "C:\\Users\\You\\Pictures\\ShotHop",
};

const wifiIdle = {
  mode: "usb",
  savedPhones: [],
  currentPhone: null,
  reconnecting: null,
  pairing: { state: "idle", message: "" },
};
const saved = {
  id: "R5CT1234ABC",
  model: "SM S918B",
  lastAddress: "192.168.1.20:41235",
  method: "qr_code",
};

const updateIdle = {
  state: "upToDate",
  currentVersion: "1.0.0",
  dismissed: false,
  skipped: false,
  autoCheck: true,
};
const updateInfo = {
  version: "1.1.0",
  notes: "Changes:\n- Faster copies over Wi-Fi\n- Fixes a crash when the phone is unplugged",
  critical: null,
};
const updateOffer = { ...updateIdle, state: "available", update: updateInfo };

const base = {
  adb_version: { adb: "1.0.41", platformTools: "37.0.3-16887417" },
  get_status: {
    state: "connected",
    devices: [samsung],
    active: samsung,
    message: "Connected to SM S918B over USB. Take a screenshot on your phone.",
  },
  get_pipeline_status: { paused: false, lastCopied: history(1)[0], lastError: null },
  get_wifi_status: wifiIdle,
  get_history: history(10),
  get_settings: settings,
  start_qr_pairing: {
    payload: "WIFI:T:ADB;S:shothop-a1b2c3d4e5;P:k3j4h5g6f7d8;;",
    svg: qrPlaceholder(),
  },
  cancel_pairing: wifiIdle,
  get_update_status: updateIdle,
  take_shell_requests: { action: null, error: null, wifiReminder: false },
  get_iphone_status: {
    state: "listening",
    port: 47800,
    requestedPort: 47800,
    message: "Waiting for your iPhone on port 47800.",
    lastReceived: null,
    lastContact: null,
  },
  get_iphone_pairing: {
    // A made-up token: the QR below is a placeholder, not this payload.
    payload:
      '{"v":1,"name":"DESKTOP-1","h":"desktop-1.local","ip":["192.168.1.20"],"p":47800,"t":"x"}',
    qrSvg: qrPlaceholder(),
    pcName: "DESKTOP-1",
    host: "desktop-1.local",
    addresses: ["192.168.1.20"],
    port: 47800,
  },
  qr_code_svg: qrPlaceholder(),
  open_iphone_guide: null,
};

/** A QR-like pattern (not a real code) for the pairing screenshot. */
function qrPlaceholder() {
  const cells = [];
  let seed = 7;
  for (let y = 0; y < 25; y++) {
    for (let x = 0; x < 25; x++) {
      const finder = (x < 7 && y < 7) || (x > 17 && y < 7) || (x < 7 && y > 17);
      seed = (seed * 1103515245 + 12345) % 2147483648;
      const on = finder
        ? [0, 6].includes(x % 18) ||
          [0, 6].includes(y % 18) ||
          (x % 18 >= 2 && x % 18 <= 4 && y % 18 >= 2 && y % 18 <= 4)
        : seed % 3 === 0;
      if (on) cells.push(`<rect x="${x}" y="${y}" width="1" height="1"/>`);
    }
  }
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="-2 -2 29 29"><rect x="-2" y="-2" width="29" height="29" fill="#fff"/><g fill="#000">${cells.join("")}</g></svg>`;
}

const scenes = [
  { name: "main-connected", replies: {} },
  { name: "main-connected-dark", scheme: "dark", replies: {} },
  {
    name: "main-waiting",
    replies: {
      get_status: {
        state: "waiting",
        devices: [],
        active: null,
        message: "Plug in your phone with a USB cable and turn on USB debugging.",
      },
      get_pipeline_status: { paused: false, lastCopied: null, lastError: null },
      get_history: [],
    },
  },
  {
    name: "main-needs-allow",
    replies: {
      get_status: {
        state: "needs_authorization",
        devices: [{ ...samsung, state: "unauthorized", model: null }],
        active: { ...samsung, state: "unauthorized", model: null },
        message: "Unlock your phone and tap Allow on the USB debugging prompt.",
      },
      get_history: [],
      get_pipeline_status: { paused: false, lastCopied: null, lastError: null },
    },
  },
  {
    name: "main-wifi-paused",
    replies: {
      get_status: {
        state: "connected",
        devices: [samsungWifi],
        active: samsungWifi,
        message: "Connected to SM S918B over Wi-Fi.",
      },
      get_pipeline_status: { paused: true, lastCopied: history(1)[0], lastError: null },
      get_wifi_status: { ...wifiIdle, mode: "wifi", savedPhones: [saved], currentPhone: saved.id },
    },
  },
  {
    name: "main-reconnecting",
    replies: {
      get_status: {
        state: "reconnecting",
        devices: [],
        active: null,
        message: "Reconnecting to SM S918B over Wi-Fi...",
      },
      get_wifi_status: {
        ...wifiIdle,
        mode: "wifi",
        savedPhones: [saved],
        currentPhone: saved.id,
        reconnecting: { name: "SM S918B", attempt: 3 },
      },
    },
  },
  {
    name: "main-error",
    replies: {
      get_status: {
        state: "error",
        devices: [],
        active: null,
        message: "ShotHop can't reach adb (adb did not finish within 15 s). Trying again...",
      },
      get_pipeline_status: {
        paused: false,
        lastCopied: null,
        lastError: "Couldn't check the phone for new screenshots: the phone isn't answering",
      },
      get_history: [],
    },
  },
  { name: "main-150-percent", scale: 1.5, replies: {} },
  { name: "main-keyboard-focus", focusTabs: 6, replies: {} },
  { name: "settings", action: "settings", replies: {} },
  { name: "settings-dark", action: "settings", scheme: "dark", replies: {} },
  { name: "pair-qr", action: "pair", replies: {} },
  { name: "main-update-available", replies: { get_update_status: updateOffer } },
  {
    name: "main-update-whats-new",
    clicks: ["What's new"],
    replies: { get_update_status: updateOffer },
  },
  {
    name: "main-update-downloading",
    replies: { get_update_status: { ...updateOffer, state: "downloading", percent: 42 } },
  },
  {
    name: "main-update-ready",
    replies: { get_update_status: { ...updateOffer, state: "ready" } },
  },
  {
    name: "main-update-failed",
    replies: {
      get_update_status: {
        ...updateOffer,
        state: "failed",
        message: "The download stopped. Check your internet connection and try again.",
      },
    },
  },
  {
    name: "main-update-critical",
    replies: {
      get_update_status: {
        ...updateOffer,
        update: {
          ...updateInfo,
          critical: "Fixes screenshots not being copied after Windows wakes from sleep.",
        },
      },
    },
  },
  {
    name: "settings-update-available",
    action: "settings",
    replies: { get_update_status: { ...updateOffer, dismissed: true } },
  },
  { name: "main-wifi-reminder", events: [["wifi-reminder", null]], replies: {} },
  { name: "help", clicks: ["Help", { text: "Stuck on" }], replies: {} },
  { name: "iphone-setup", clicks: ["iPhone setup"], replies: {} },
  { name: "iphone-setup-dark", scheme: "dark", clicks: ["iPhone setup"], replies: {} },
  {
    name: "main-iphone-received",
    replies: {
      get_iphone_status: {
        state: "listening",
        port: 47800,
        requestedPort: 47800,
        message: "Waiting for your iPhone on port 47800.",
        lastReceived: { time: Date.UTC(2026, 11, 14, 9, 42, 5), phone: "iPhone 14 Pro" },
        lastContact: Date.UTC(2026, 11, 14, 9, 42, 5),
      },
    },
  },
  { name: "wizard-welcome", ...wizard([]) },
  { name: "wizard-welcome-dark", scheme: "dark", ...wizard([]) },
  { name: "wizard-phone-samsung-usb", ...wizard(["Get started", /^USB cable/, /^Samsung/]) },
  { name: "wizard-phone-huawei-wifi", ...wizard(["Get started", /^Wi-Fi/, /^Huawei/]) },
  { name: "wizard-iphone", ...wizard(["Get started", /^iPhone/]) },
  {
    name: "wizard-connect-allow",
    ...wizard(["Get started", /^USB cable/, /^Samsung/, "Next"], {
      get_status: {
        state: "needs_authorization",
        devices: [{ ...samsung, state: "unauthorized" }],
        active: { ...samsung, state: "unauthorized" },
        message: "Unlock your phone and tap Allow.",
      },
    }),
  },
  {
    name: "wizard-test-copied",
    ...wizard(["Get started", /^USB cable/, /^Samsung/, "Next", "Next"]),
    events: [
      [
        "pipeline-status",
        { paused: false, lastCopied: { ...history(1)[0], id: 99 }, lastError: null },
      ],
    ],
  },
];

/** A scene in the first-run wizard, after clicking `clicks`. */
function wizard(clicks, replies = {}) {
  return {
    waitFor: "setup-wizard",
    clicks,
    replies: {
      get_settings: { ...settings, settings: { ...settings.settings, setupDone: false } },
      ...replies,
    },
  };
}

/** Runs in the page before the app: a fake `window.__TAURI_INTERNALS__`. */
function installFakeCore(replies) {
  const callbacks = new Map();
  const listeners = new Map();
  let next = 1;
  window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener: () => {} };
  window.__TAURI_INTERNALS__ = {
    transformCallback(cb) {
      const id = next++;
      callbacks.set(id, cb);
      return id;
    },
    unregisterCallback(id) {
      callbacks.delete(id);
    },
    async invoke(cmd, args) {
      if (cmd === "plugin:event|listen") {
        listeners.set(args.event, args.handler);
        return args.handler;
      }
      if (cmd === "plugin:event|unlisten") return null;
      if (cmd in replies) return structuredClone(replies[cmd]);
      // The app shows a failed call as text, so also report it to the console,
      // which fails the render.
      console.error(`the screenshot scene has no answer for ${cmd}`);
      throw `the screenshot scene has no answer for ${cmd}`;
    },
    convertFileSrc: (p) => p,
  };
  window.__emit = (event, payload) => {
    const id = listeners.get(event);
    const cb = id && callbacks.get(id);
    if (cb) cb({ event, id, payload });
    return Boolean(cb);
  };
}

const server = await createServer({
  root: appDir,
  configFile: path.join(appDir, "vite.config.ts"),
  server: { port: 4174, strictPort: false },
  logLevel: "warn",
});
await server.listen();
const url = server.resolvedUrls?.local[0] ?? "http://localhost:4174/";

const browser = await chromium.launch({ channel: "msedge", headless: true });
await mkdir(outDir, { recursive: true });
try {
  for (const scene of scenes) {
    const context = await browser.newContext({
      viewport: { width: 400, height: 560 },
      deviceScaleFactor: scene.scale ?? 1,
      colorScheme: scene.scheme ?? "light",
    });
    const page = await context.newPage();
    const problems = [];
    page.on("console", (m) => {
      // Failed requests are checked below, where the URL is known.
      if (m.type() === "error" && !m.text().startsWith("Failed to load resource")) {
        problems.push(m.text());
      }
    });
    page.on("response", (r) => {
      // The dev server has no favicon; the app doesn't use one.
      if (r.status() >= 400 && !r.url().endsWith("/favicon.ico")) {
        problems.push(`${r.status()} ${r.url()}`);
      }
    });
    page.on("pageerror", (e) => problems.push(e.message));
    await page.addInitScript(installFakeCore, { ...base, ...scene.replies });
    await page.goto(url);
    await page.getByTestId(scene.waitFor ?? "status-card").waitFor();
    await page.waitForTimeout(300);
    if (scene.action) {
      await page.evaluate((a) => window.__emit("shell-action", a), scene.action);
      await page.waitForTimeout(500);
    }
    for (const click of scene.clicks ?? []) {
      const target =
        typeof click === "object" && "text" in click
          ? page.getByText(click.text)
          : page.getByRole("button", { name: click });
      await target.first().click();
      await page.waitForTimeout(150);
    }
    for (const [event, payload] of scene.events ?? []) {
      await page.evaluate(([e, p]) => window.__emit(e, p), [event, payload]);
      await page.waitForTimeout(300);
    }
    for (let i = 0; i < (scene.focusTabs ?? 0); i++) await page.keyboard.press("Tab");
    await page.screenshot({
      path: path.join(outDir, `${scene.name}.png`),
      fullPage: !scene.action || scene.action === "settings",
    });
    if (problems.length) throw new Error(`${scene.name}: ${problems.join("; ")}`);
    console.log(`docs/screens/${scene.name}.png`);
    await context.close();
  }
} finally {
  await browser.close();
  await server.close();
}
