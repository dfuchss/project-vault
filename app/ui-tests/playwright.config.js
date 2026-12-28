import { defineConfig, devices } from '@playwright/test';

const viewport = { width: 1280, height: 860 };

export default defineConfig({
  testDir: 'tests',
  outputDir: 'output/results',
  // Every test starts an app of its own.
  workers: 2,
  fullyParallel: true,
  timeout: 60_000,
  expect: { timeout: 10_000 },
  reporter: [['list'], ['html', { outputFolder: 'output/report', open: 'never' }]],
  use: {
    // A click that cannot happen (covered, disabled) fails with its reason, not the test timeout.
    actionTimeout: 10_000,
    // No transitions: a check right after a theme switch would see colours half-way.
    reducedMotion: 'reduce',
    // No DOM snapshots: they copy the large wasm into the trace.
    trace: { mode: 'retain-on-failure', snapshots: false, screenshots: true, sources: true },
    screenshot: 'only-on-failure',
    colorScheme: 'light',
    timezoneId: 'Europe/Berlin',
  },
  projects: [{ name: 'webkit', use: { ...devices['Desktop Safari'], viewport } }],
});
