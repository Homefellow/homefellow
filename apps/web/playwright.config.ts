import { defineConfig } from '@playwright/test'
export default defineConfig({
  testDir: 'tests',
  timeout: 45000,
  workers: 2,
  use: {
    actionTimeout: 8000,
    baseURL: process.env.PREVIEW || 'http://127.0.0.1:8929',
    trace: 'retain-on-failure',
    screenshot: 'only-on-failure',
    timezoneId: 'America/Chicago',
    locale: 'en-US',
  },
  webServer: process.env.PREVIEW
    ? undefined
    : { command: 'PORT=8929 node scripts/serve.mjs', port: 8929 },
  projects: [
    { name: 'chromium', use: { browserName: 'chromium' } },
    { name: 'webkit', use: { browserName: 'webkit' } },
  ],
})
