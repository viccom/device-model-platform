import { existsSync } from 'node:fs'
import { defineConfig } from '@playwright/test'

const localChromium = '/home/ncpe/.local/bin/chromium'
const executablePath = process.env.CHROME_PATH ?? (existsSync(localChromium) ? localChromium : undefined)

export default defineConfig({
  testDir: 'e2e',
  timeout: 30_000,
  workers: 1,
  use: {
    baseURL: 'http://127.0.0.1:5275',
    trace: 'retain-on-failure',
    launchOptions: executablePath ? { executablePath } : undefined,
  },
  webServer: {
    command: 'pnpm exec vite --host 127.0.0.1 --port 5275 --strictPort',
    url: 'http://127.0.0.1:5275',
    reuseExistingServer: !process.env.CI,
    timeout: 40_000,
  },
})
