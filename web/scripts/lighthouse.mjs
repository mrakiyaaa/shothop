// Runs Lighthouse (headless Chrome) on the production build: Home, Setup guide and iPhone setup,
// with mobile and desktop settings. Fails if any of the four scores is below 95.
//
//   pnpm --filter web build && pnpm --filter web lighthouse [--min 95] [--dark]
//
// --dark runs Chrome with the dark colour scheme, to check contrast in dark mode.
//
// Starts `next start` on port 3200 itself and stops it (by its own process id) at the end.
// Reports go to web/.lighthouse/ (gitignored).
import { spawn, spawnSync } from "node:child_process";
import { mkdirSync, writeFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import * as chromeLauncher from "chrome-launcher";
import lighthouse from "lighthouse";
import desktopConfig from "lighthouse/core/config/desktop-config.js";

const webDir = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const PORT = 3200;
const BASE = `http://127.0.0.1:${PORT}`;
const PAGES = ["/", "/setup", "/iphone-setup"];
const CATEGORIES = ["performance", "accessibility", "best-practices", "seo"];
const args = process.argv.slice(2);
const minIndex = args.indexOf("--min");
const MIN = minIndex >= 0 ? Number(args[minIndex + 1]) : 95;
const DARK = args.includes("--dark");
const outDir = path.join(webDir, ".lighthouse");

function startServer() {
  const nextBin = path.join(webDir, "node_modules", "next", "dist", "bin", "next");
  const child = spawn(process.execPath, [nextBin, "start", "-H", "127.0.0.1", "-p", String(PORT)], {
    cwd: webDir,
    env: { ...process.env, NEXT_TELEMETRY_DISABLED: "1" },
    stdio: ["ignore", "pipe", "pipe"],
  });
  child.stderr.on("data", (d) => process.stderr.write(d));
  return child;
}

function stopServer(child) {
  if (child.exitCode !== null) return;
  if (process.platform === "win32") {
    spawnSync("taskkill", ["/PID", String(child.pid), "/T", "/F"], { stdio: "ignore" });
  } else {
    child.kill("SIGTERM");
  }
}

async function waitForServer(timeoutMs = 60_000) {
  const start = Date.now();
  while (Date.now() - start < timeoutMs) {
    try {
      const res = await fetch(BASE);
      if (res.ok) return;
    } catch {
      // not up yet
    }
    await new Promise((r) => setTimeout(r, 500));
  }
  throw new Error(`next start did not answer on ${BASE} within ${timeoutMs / 1000} s`);
}

const server = startServer();
let chrome;
let failed = false;
try {
  await waitForServer();
  mkdirSync(outDir, { recursive: true });
  const chromeFlags = ["--headless=new", "--no-first-run"];
  // preferredColorScheme: 0 = dark, 1 = light.
  if (DARK) chromeFlags.push("--blink-settings=preferredColorScheme=0");
  chrome = await chromeLauncher.launch({ chromeFlags });
  const rows = [];
  for (const formFactor of ["mobile", "desktop"]) {
    for (const page of PAGES) {
      const result = await lighthouse(
        `${BASE}${page}`,
        { port: chrome.port, output: "html", logLevel: "error", onlyCategories: CATEGORIES },
        formFactor === "desktop" ? desktopConfig : undefined,
      );
      if (!result) throw new Error(`Lighthouse returned nothing for ${page}`);
      const name = `${DARK ? "dark-" : ""}${formFactor}${page === "/" ? "-home" : page.replace(/\//g, "-")}`;
      writeFileSync(path.join(outDir, `${name}.html`), result.report);
      const scores = Object.fromEntries(
        CATEGORIES.map((c) => [c, Math.round((result.lhr.categories[c]?.score ?? 0) * 100)]),
      );
      rows.push({ page, formFactor, scheme: DARK ? "dark" : "light", ...scores });
      for (const c of CATEGORIES) {
        if (scores[c] < MIN) {
          failed = true;
          const audits = Object.values(result.lhr.audits)
            .filter((a) => a.score !== null && a.score < 1 && a.scoreDisplayMode !== "informative")
            .filter((a) =>
              result.lhr.categories[c].auditRefs.some((r) => r.id === a.id && r.weight > 0),
            )
            .map((a) => `    - ${a.id}: ${a.title} (${a.displayValue ?? a.score})`);
          console.error(`${formFactor} ${page} ${c} ${scores[c]} < ${MIN}\n${audits.join("\n")}`);
        }
      }
    }
  }
  console.table(rows);
  writeFileSync(
    path.join(outDir, `scores${DARK ? "-dark" : ""}.json`),
    JSON.stringify(rows, null, 2),
  );
  console.log(failed ? `FAIL: a score is below ${MIN}` : `PASS: every score is ${MIN} or more`);
} catch (err) {
  failed = true;
  console.error(err);
} finally {
  if (chrome) await chrome.kill();
  stopServer(server);
}
process.exit(failed ? 1 : 0);
