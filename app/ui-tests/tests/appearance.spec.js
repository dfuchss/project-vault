// Theme, language and dismissed hints: switched live, remembered over a restart.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { test, expect } from '../support/fixtures.js';
import { repoRoot } from '../support/paths.js';
import { createVault } from '../support/ui.js';

const background = (page) => page.evaluate(() => getComputedStyle(document.documentElement).getPropertyValue('--background'));

test('the theme button goes through system, light and dark', async ({ app }) => {
  const { page } = app;
  const root = page.locator('html');
  await expect(root).not.toHaveAttribute('data-theme');
  const light = await background(page);
  await page.emulateMedia({ colorScheme: 'dark' });
  const dark = await background(page);
  expect(dark).not.toBe(light);

  await page.getByRole('button', { name: 'Theme: system' }).click();
  await expect(root).toHaveAttribute('data-theme', 'light');
  expect(await background(page)).toBe(light);
  await page.emulateMedia({ colorScheme: 'light' });
  await page.getByRole('button', { name: 'Theme: light' }).click();
  await expect(root).toHaveAttribute('data-theme', 'dark');
  expect(await background(page)).toBe(dark);

  await app.restart();
  await expect(root).toHaveAttribute('data-theme', 'dark');
  await page.getByRole('button', { name: 'Theme: dark' }).click();
  await expect(root).not.toHaveAttribute('data-theme');
});

test('both dark blocks of the style sheet hold the same values', () => {
  const css = readFileSync(join(repoRoot, 'app/ui/styles.css'), 'utf8');
  const block = (selector) => css.split(`${selector} {`)[1].split('}')[0].match(/[\w-]+:[^;]+;/g);
  expect(block(':root:not([data-theme])')).toEqual(block(':root[data-theme="dark"]'));
});

test('the language switches live and is remembered', async ({ app }) => {
  const { page } = app;
  await createVault(app);
  await page.getByRole('button', { name: 'Switch language: EN' }).click();
  await expect(page.getByRole('button', { name: 'Übersicht' })).toBeVisible();
  await expect(page.locator('html')).toHaveAttribute('lang', 'de');
  await app.restart();
  await expect(page.getByRole('button', { name: 'Übersicht' })).toBeVisible();
});

test('a dismissed hint stays away', async ({ app }) => {
  const { page } = app;
  await createVault(app);
  const hint = page.getByRole('complementary').filter({ hasText: 'No profiles yet' });
  await hint.getByRole('button', { name: 'Dismiss' }).click();
  await expect(hint).toHaveCount(0);
  await expect(page.getByText('No profiles.', { exact: true })).toBeVisible();
  await app.restart();
  await expect(page.getByText('No accounts yet')).toBeVisible();
  await expect(hint).toHaveCount(0);
});
