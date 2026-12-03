// Drives the built site in site/dist. Set BASE_URL to test a deployed site instead.
import { defineConfig, devices } from "@playwright/test";

const remote = process.env.BASE_URL;
const port = 4173;

export default defineConfig({
  testDir: "tests",
  timeout: 30_000,
  retries: remote ? 2 : 0,
  reporter: [["list"]],
  use: { baseURL: remote ?? `http://127.0.0.1:${port}`, trace: "off" },
  projects: [
    { name: "desktop", use: { ...devices["Desktop Chrome"], viewport: { width: 1440, height: 900 } } },
    { name: "tablet", use: { ...devices["Desktop Chrome"], viewport: { width: 768, height: 1024 } } },
    { name: "phone", use: { ...devices["Desktop Chrome"], viewport: { width: 375, height: 812 }, hasTouch: true } },
  ],
  webServer: remote
    ? undefined
    : {
        command: `python3 -m http.server ${port} --bind 127.0.0.1 --directory dist`,
        port,
        reuseExistingServer: true,
        stdout: "ignore",
        stderr: "ignore",
      },
});
