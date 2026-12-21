import { defineConfig } from "@playwright/test";
export default defineConfig({
  testDir: "tests",
  workers: 1,
  timeout: 75000,
  use: {
    launchOptions: { executablePath: process.env.GS_CHROMIUM },
    viewport: { width: 1360, height: 880 },
  },
});
