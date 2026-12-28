// The components on the gallery page of debug builds (app/ui/src/gallery.rs).
import { test, expect } from '../support/fixtures.js';

test.beforeEach(async ({ app }) => {
  await app.goto('/#gallery');
});

test('a menu is worked with the keyboard', async ({ app }) => {
  const { page } = app;
  const pill = page.getByRole('button', { name: 'Period' });
  await pill.focus();
  await page.keyboard.press('ArrowDown');
  const entry = (name) => page.getByRole('menuitemradio', { name });
  // The current value has the focus.
  await expect(entry('Last 3 months')).toBeFocused();
  await expect(entry('Last 3 months')).toBeChecked();
  await page.keyboard.press('ArrowDown');
  await expect(entry('Last 6 months')).toBeFocused();
  await page.keyboard.press('ArrowDown');
  await expect(entry('All time')).toBeFocused();
  await page.keyboard.press('l');
  await expect(entry('Last 3 months')).toBeFocused();
  await page.keyboard.press('End');
  await page.keyboard.press('Enter');
  await expect(page.getByRole('menu')).toHaveCount(0);
  await expect(pill).toHaveText(/Last 6 months/);
  await expect(pill).toBeFocused();
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('Escape');
  await expect(page.getByRole('menu')).toHaveCount(0);
  await expect(pill).toBeFocused();
});

test('a long menu scrolls, stays in the window and closes on a click outside', async ({ app }) => {
  const { page } = app;
  await page.setViewportSize({ width: 700, height: 420 });
  await page.getByRole('button', { name: 'Category' }).click();
  const menu = page.getByRole('menu', { name: 'Category' });
  const box = await menu.boundingBox();
  expect(box.y).toBeGreaterThanOrEqual(0);
  expect(box.y + box.height).toBeLessThanOrEqual(420);
  await expect(page.getByRole('menuitemradio', { name: 'Category 0' })).toBeFocused();
  await page.keyboard.press('End');
  await expect(page.getByRole('menuitem', { name: 'Manage categories…' })).toBeInViewport();
  await page.mouse.click(5, 5);
  await expect(menu).toHaveCount(0);
});

test('a dialog keeps the focus and closes with Escape, its menu first', async ({ app }) => {
  const { page } = app;
  await page.getByRole('button', { name: 'Open dialog' }).click();
  const dialog = page.getByRole('dialog', { name: 'Rename profile' });
  await expect(dialog.getByLabel('Name')).toBeFocused();
  for (let i = 0; i < 9; i += 1) {
    await page.keyboard.press('Tab');
    expect(await dialog.evaluate((element) => element.contains(document.activeElement))).toBe(true);
  }
  await dialog.getByRole('button', { name: 'Category' }).click();
  await page.getByRole('menuitemradio', { name: 'Category 2', exact: true }).click();
  await expect(dialog.getByRole('button', { name: 'Category' })).toHaveText(/Category 2/);
  await dialog.getByRole('button', { name: 'Category' }).click();
  await page.keyboard.press('Escape');
  await expect(page.getByRole('menu')).toHaveCount(0);
  await expect(dialog).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(dialog).toBeHidden();
});

test('a toast is undone, an error stays until dismissed', async ({ app }) => {
  const { page } = app;
  await page.getByRole('button', { name: 'Save' }).click();
  await page.getByRole('button', { name: 'Undo' }).click();
  const notice = page.getByRole('region', { name: 'Notifications' }).getByRole('status');
  await expect(notice).toHaveText('Undone.');
  await page.getByRole('button', { name: 'Delete' }).click();
  const error = page.getByRole('alert');
  await expect(error).toHaveText('The file cannot be read.');
  await expect(notice).toHaveCount(0, { timeout: 8_000 });
  await error.getByRole('button', { name: 'Dismiss' }).click();
  await expect(error).toHaveCount(0);
});

test('typed dates and amounts become values, mistakes are named', async ({ app }) => {
  const { page } = app;
  const values = page.locator('output');
  await expect(values).toHaveText(/-1\.234,56/);
  await page.getByLabel('Date').fill('2026-08-03');
  await page.getByLabel('Amount').fill('12.5');
  await expect(values).toHaveText(/03\.08\.2026 \| 12,50/);
  await page.getByLabel('Date').fill('45.02.2026');
  await page.keyboard.press('Tab');
  await expect(page.getByLabel('Date')).toHaveAccessibleDescription('Not a valid date');
  await page.getByLabel('Date').fill('');
  await expect(page.getByText('Not a valid date')).toHaveCount(0);
});

test('a list of 10,000 rows renders only those in view', async ({ app }) => {
  const { page } = app;
  const list = page.getByRole('list', { name: 'Transactions' });
  await list.scrollIntoViewIfNeeded();
  await expect(list.getByText('Transaction 0', { exact: true })).toBeVisible();
  expect(await list.getByRole('listitem').count()).toBeLessThan(40);
  await list.evaluate((element) => { element.scrollTop = element.scrollHeight; });
  await expect(list.getByText('Transaction 9999')).toBeInViewport();
  await expect(list.getByText('Transaction 0', { exact: true })).toHaveCount(0);
});

test('an icon button shows its name as a tooltip', async ({ app }) => {
  const { page } = app;
  await page.getByRole('button', { name: 'Refresh prices' }).hover();
  await expect(page.locator('.tooltip.visible')).toHaveText('Refresh prices');
});
