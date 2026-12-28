// Page helpers the tests share. Keep selectors here when more than one test needs them.
import AxeBuilder from '@axe-core/playwright';
import { mkdirSync } from 'node:fs';
import { join } from 'node:path';
import { expect } from '@playwright/test';
import { outputDir } from './paths.js';

/** Creates the vault `name` through the picker and waits for the frame around the screens. */
export async function createVault(app, name = 'household.pvault') {
  app.answerDialog(app.path(name));
  await app.page.getByRole('button', { name: 'Create vault' }).click();
  await expect(app.page.getByRole('navigation', { name: 'Navigation' })).toBeVisible();
}

/** Serious and critical accessibility violations, as `rule: target` lines. */
async function violations(page) {
  const results = await new AxeBuilder({ page }).withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa']).analyze();
  return results.violations
    .filter((violation) => ['serious', 'critical'].includes(violation.impact))
    .flatMap((violation) => violation.nodes.map((node) => `${violation.id}: ${node.target.join(' ')}`));
}

/** Checks the page with axe in both themes, and saves a screenshot of each. */
export async function checkBothThemes(page, view) {
  const dir = join(outputDir, 'screenshots');
  mkdirSync(dir, { recursive: true });
  for (const colorScheme of ['light', 'dark']) {
    await page.emulateMedia({ colorScheme });
    // Hiding the caret would inject a style that the app's CSP refuses.
    await page.screenshot({ path: join(dir, `${view}-${colorScheme}.png`), caret: 'initial' });
    expect(await violations(page), `${view} (${colorScheme})`).toEqual([]);
  }
  await page.emulateMedia({ colorScheme: 'light' });
}
