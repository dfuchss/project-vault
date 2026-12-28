// The About dialog: how to reach it, its texts, and that nothing happens in it without a click.
import { test, expect } from '../support/fixtures.js';
import { checkBothThemes, createVault } from '../support/ui.js';

const ENGLISH = { button: 'About Project Vault', check: 'Check now', close: 'Close' };
const GERMAN = { button: 'Über Project Vault', check: 'Jetzt prüfen', close: 'Schließen' };

const dialogOf = (page, texts) => page.getByRole('dialog', { name: texts.button });

async function openAbout(page, texts) {
  await page.getByRole('button', { name: texts.button }).click();
  const dialog = dialogOf(page, texts);
  await expect(dialog).toBeVisible();
  return dialog;
}

/** Everything the UI sent to a plugin: the updater is the only one it may call. */
const pluginCalls = (app) => app.bridge.calls.filter(({ cmd }) => cmd.startsWith('plugin:'));

test('it opens without a vault and says that the app checks only when asked', async ({ app }) => {
  const { page } = app;
  const button = page.getByRole('button', { name: ENGLISH.button });
  await button.focus();
  await page.keyboard.press('Enter');
  const dialog = dialogOf(page, ENGLISH);
  await expect(dialog).toContainText(/Version \d+\.\d+\.\d+/);
  await expect(dialog).toContainText('Your finances stay in your vault file on this device.');
  await expect(dialog).toContainText('Not checked yet.');
  await expect(dialog).toContainText('Project Vault never checks by itself.');
  await expect(dialog).toContainText('Project Vault is not in your app menu yet.');
  await expect(dialog.getByRole('button', { name: ENGLISH.check })).toBeVisible();
  // No switch for automatic checks.
  await expect(dialog.getByRole('checkbox')).toHaveCount(0);
  // Enter closes the dialog instead of asking GitHub.
  await expect(dialog.getByRole('button', { name: ENGLISH.close })).toBeFocused();
  await checkBothThemes(page, 'about');
  await page.keyboard.press('Enter');
  await expect(dialog).toBeHidden();
  await expect(button).toBeFocused();
});

test('it opens over an open vault, in German too', async ({ app }) => {
  const { page } = app;
  await createVault(app);
  await openAbout(page, ENGLISH);
  await page.keyboard.press('Escape');
  await expect(dialogOf(page, ENGLISH)).toBeHidden();

  await page.getByRole('button', { name: /Switch language/ }).click();
  const dialog = await openAbout(page, GERMAN);
  await expect(dialog).toContainText('Noch nicht geprüft.');
  await expect(dialog).toContainText('Project Vault sucht nie von selbst.');
  await expect(dialog).toContainText('Project Vault ist noch nicht in deinem Anwendungsmenü.');
  await expect(dialog.getByRole('button', { name: GERMAN.check })).toBeVisible();
  await expect(dialog).not.toContainText(/Check|Release notes|Not checked/, { useInnerText: true });
  await checkBothThemes(page, 'about-german');
  await dialog.getByRole('button', { name: GERMAN.close }).click();
  await expect(dialog).toBeHidden();
});

test('no update command and no page in the browser without a click', async ({ app }) => {
  const { page } = app;
  await createVault(app);
  const dialog = await openAbout(page, ENGLISH);
  await app.bridge.settled();
  expect(pluginCalls(app)).toEqual([]);
  expect(app.repositoryOpened).toBe(0);
  await dialog.getByRole('button', { name: 'Source code on GitHub' }).click();
  await expect.poll(() => app.repositoryOpened).toBe(1);
  expect(pluginCalls(app)).toEqual([]);
});

test('the notices for the bundled model are in the app', async ({ app }) => {
  const { page } = app;
  await page.setViewportSize({ width: 900, height: 600 });
  const dialog = await openAbout(page, ENGLISH);
  await dialog.locator('summary').click();
  const notices = dialog.getByRole('region', { name: 'Third-party notices' });
  await expect(notices).toContainText('ONNX Runtime');
  await expect(notices).toContainText('Copyright (c) intfloat (original model) and Xenova (ONNX conversion)');
  await expect(notices).toContainText('Permission is hereby granted, free of charge');
  await notices.scrollIntoViewIfNeeded();
  await checkBothThemes(page, 'about-notices');
});

test('the macOS menu bar opens it', async ({ app }) => {
  const { page } = app;
  await page.evaluate(() => window.__vaultEmit('show-about', null));
  await expect(dialogOf(page, ENGLISH)).toBeVisible();
});
