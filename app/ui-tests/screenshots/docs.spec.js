// The screenshots of the README and the documentation (docs/screenshots), taken from the demo vault
// by scripts/screenshots.sh: English, light theme, invented data only.
import { mkdirSync } from 'node:fs';
import { join } from 'node:path';
import { test, expect } from '../support/fixtures.js';
import { outputDir } from '../support/paths.js';

const DIR = join(outputDir, 'docs-screenshots');

/** Saves the window, or only `part` of it, without a hover state. */
async function capture(page, name, part = page) {
  mkdirSync(DIR, { recursive: true });
  await page.mouse.move(1, page.viewportSize().height - 1);
  // Hiding the caret would inject a style that the app's CSP refuses.
  await part.screenshot({ path: join(DIR, `${name}.png`), caret: 'initial' });
}

const open = (page, name) => page.getByRole('navigation').getByRole('button', { name }).first().click();

test('dashboard', async ({ app, demoVault }) => {
  expect(demoVault).toBeTruthy();
  await expect(app.page.getByRole('heading', { name: /^Forecast/ })).toBeVisible();
  await capture(app.page, 'dashboard');
});

test('forecast', async ({ app, demoVault }) => {
  expect(demoVault).toBeTruthy();
  const { page } = app;
  // With both salaries the balance climbs so steeply that the range around it is a hairline.
  const hidden = await app.bridge.call('main', 'set_series_hidden', { merchantKey: 'NORDWERK', hidden: true });
  expect(hidden).not.toHaveProperty('error');
  await app.restart();
  const card = page.locator('section.card').filter({ has: page.getByRole('heading', { name: /^Forecast/ }) });
  await expect(card).toContainText('2.140,00 €');
  await capture(page, 'forecast', card);
});

test('transactions', async ({ app, demoVault }) => {
  expect(demoVault).toBeTruthy();
  const { page } = app;
  await open(page, /Girokonto/);
  const rows = page.getByRole('grid', { name: 'Transactions' }).getByRole('row');
  await rows.filter({ hasText: 'Aral Tankstelle' }).first().click();
  await expect(page.getByRole('complementary', { name: 'Transaction' })).toContainText('Aral Tankstelle');
  await capture(page, 'transactions');
});

test('depot', async ({ app, demoVault }) => {
  expect(demoVault).toBeTruthy();
  const { page } = app;
  await open(page, /Depot/);
  await page.getByRole('button', { name: 'Refresh prices' }).click();
  await page.getByRole('dialog', { name: 'Enable live prices?' }).getByRole('button', { name: 'Enable' }).click();
  await expect(page.getByText('31.07.2026 (live)').first()).toBeVisible();
  const notifications = page.getByRole('region', { name: 'Notifications' });
  await notifications.getByRole('button').first().click();
  await expect(notifications.getByRole('button')).toHaveCount(0);
  await capture(page, 'depot');
});

test('classification', async ({ app, demoVault }) => {
  expect(demoVault).toBeTruthy();
  const { page } = app;
  await open(page, 'Classification');
  await page.getByRole('searchbox').fill('Lebensmittel');
  await expect(page.getByRole('heading', { name: /^Keyword rules \(\d+ of \d+\)$/ })).toBeVisible();
  await capture(page, 'classification');
});
