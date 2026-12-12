// Regenerates every app icon from the one source, src-tauri/icons/icon.svg.
// `tauri icon` also makes Android and iOS icons, which ShotHop doesn't ship,
// so it writes into a temp folder and only the desktop icons are copied.
//
//   pnpm --filter app icons
import { execFileSync } from "node:child_process";
import { copyFileSync, mkdtempSync, readdirSync, rmSync, statSync } from "node:fs";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

const appDir = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const iconsDir = path.join(appDir, "src-tauri", "icons");
const out = mkdtempSync(path.join(tmpdir(), "shothop-icons-"));
try {
  const tauri = createRequire(import.meta.url).resolve("@tauri-apps/cli/tauri.js");
  execFileSync(process.execPath, [tauri, "icon", path.join(iconsDir, "icon.svg"), "-o", out], {
    cwd: appDir,
    stdio: "inherit",
  });
  for (const name of readdirSync(out)) {
    if (statSync(path.join(out, name)).isFile()) {
      copyFileSync(path.join(out, name), path.join(iconsDir, name));
    }
  }
} finally {
  rmSync(out, { recursive: true, force: true });
}
