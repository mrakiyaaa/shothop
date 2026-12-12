import { defineConfig } from "@playwright/test";

const PORT = 3100;

// Smoke tests against the production build (`next build && next start`).
// They drive the installed Google Chrome, so no browser download is needed.
export default defineConfig({
  testDir: "./e2e",
  fullyParallel: true,
  forbidOnly: !!process.env.CI,
  retries: 0,
  reporter: process.env.CI ? [["list"], ["github"]] : "list",
  timeout: 60_000,
  use: {
    baseURL: `http://127.0.0.1:${PORT}`,
    channel: "chrome",
    trace: "retain-on-failure",
  },
  projects: [
    { name: "light", use: { colorScheme: "light" } },
    { name: "dark", use: { colorScheme: "dark", viewport: { width: 390, height: 844 } } },
  ],
  webServer: {
    // E2E_SKIP_BUILD=1 reuses an existing build (CI builds in its own step first).
    command: `${process.env.E2E_SKIP_BUILD ? "" : "pnpm build && "}pnpm exec next start -H 127.0.0.1 -p ${PORT}`,
    url: `http://127.0.0.1:${PORT}`,
    reuseExistingServer: false,
    timeout: 600_000,
    env: { NEXT_TELEMETRY_DISABLED: "1" },
  },
});
