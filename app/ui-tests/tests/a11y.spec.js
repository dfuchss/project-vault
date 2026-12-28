// Accessibility smoke test with axe-core in both themes. Its screenshots show every view.
import { test, expect } from '../support/fixtures.js';
import { checkBothThemes, createVault } from '../support/ui.js';

test('the picker and the frame', async ({ app }) => {
  const { page } = app;
  await checkBothThemes(page, 'picker');
  await createVault(app);
  await checkBothThemes(page, 'frame');
  await page.getByRole('button', { name: 'Close vault' }).click();
  await expect(page.getByRole('listitem')).toHaveCount(1);
  await checkBothThemes(page, 'picker-recent');
});

test('the components', async ({ app }) => {
  const { page } = app;
  await app.goto('/#gallery');
  await page.getByRole('button', { name: 'Delete' }).click();
  await checkBothThemes(page, 'components');
  await page.getByRole('button', { name: 'Category' }).click();
  await checkBothThemes(page, 'menu');
  await page.keyboard.press('Escape');
  await page.getByRole('button', { name: 'Open dialog' }).click();
  await checkBothThemes(page, 'dialog');
});
