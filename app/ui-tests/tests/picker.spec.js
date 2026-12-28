// The start screen: creating, opening and forgetting vaults, and what a restart remembers.
import { existsSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { test, expect } from '../support/fixtures.js';
import { createVault } from '../support/ui.js';

test('a created vault opens, opens again after a restart, and is listed once closed', async ({ app }) => {
  const { page } = app;
  await createVault(app);
  expect(existsSync(app.path('household.pvault'))).toBe(true);
  await expect(page.getByText('household.pvault')).toBeVisible();

  await app.restart();
  await expect(page.getByText('household.pvault')).toBeVisible();
  await page.getByRole('button', { name: 'Close vault' }).click();
  const recent = page.getByRole('list', { name: 'Recent' });
  await expect(recent.getByRole('listitem')).toHaveCount(1);

  await app.restart();
  await recent.getByRole('button', { name: /^household/ }).click();
  await expect(page.getByRole('navigation', { name: 'Navigation' })).toBeVisible();
});

test('a cancelled dialog changes nothing, a file that is no vault is refused', async ({ app }) => {
  const { page } = app;
  app.answerDialog(null);
  await page.getByRole('button', { name: 'Open…' }).click();
  await expect(page.getByRole('button', { name: 'Open…' })).toBeEnabled();
  await expect(page.getByRole('alert')).toBeEmpty();

  writeFileSync(app.path('notes.txt'), 'These are only some notes, long enough to be a file.');
  app.answerDialog(app.path('notes.txt'));
  await page.getByRole('button', { name: 'Open…' }).click();
  await expect(page.getByRole('alert')).toHaveText('notes.txt is not a vault.');
  await page.getByRole('button', { name: /Switch language/ }).click();
  await expect(page.getByRole('alert')).toHaveText('notes.txt ist kein Vault.');
});

test('a vault that is gone is marked and can be taken off the list', async ({ app }) => {
  const { page } = app;
  await createVault(app, 'old.pvault');
  await page.getByRole('button', { name: 'Close vault' }).click();
  rmSync(app.path('old.pvault'));
  await app.restart();
  const row = page.getByRole('listitem').filter({ hasText: 'old' });
  await expect(row).toContainText('missing');
  await expect(row.getByRole('button', { name: /^old/ })).toBeDisabled();
  await row.getByRole('button', { name: 'Remove old from the list' }).click();
  await expect(row).toHaveCount(0);
});

test.describe('after app version 0.5 or older', () => {
  test.use({
    settingsFiles: {
      'prefs.properties': '#Project Vault UI preferences\nlanguage=de\ntheme.mode=DARK\nhint.profiles.dismissed=true\n',
      'recent.txt': '{dir}/haushalt.pvault',
    },
  });

  test('the old settings are taken over and the old files stay', async ({ app }) => {
    const { page } = app;
    await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark');
    await expect(page.locator('html')).toHaveAttribute('lang', 'de');
    await expect(page.getByRole('listitem')).toContainText('haushalt');
    await page.getByRole('button', { name: /Sprache wechseln/ }).click();
    await expect(page.getByRole('button', { name: 'Create vault' })).toBeVisible();
    await expect.poll(() => existsSync(join(app.configDir, 'settings.json'))).toBe(true);
    expect(readFileSync(join(app.configDir, 'prefs.properties'), 'utf8')).toContain('language=de');
  });
});
