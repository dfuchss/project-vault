// The transaction list, its inspector and the review inbox (app/ui/src/screens/transactions).
import { readFileSync } from 'node:fs';
import { test, expect } from '../support/fixtures.js';
import { checkBothThemes } from '../support/ui.js';

const list = (page) => page.getByRole('grid', { name: 'Transactions' });
const rows = (page) => list(page).getByRole('row');
const inspector = (page) => page.getByRole('complementary', { name: 'Transaction' });
const toasts = (page) => page.getByRole('region', { name: 'Notifications' });

async function openReview(page) {
  await page.getByRole('navigation').getByRole('button', { name: /^Review/ }).click();
  await expect(rows(page).first()).toBeVisible();
}

async function openAccount(page, name = 'Girokonto') {
  await page.getByRole('navigation').getByRole('button', { name: new RegExp(name) }).first().click();
  await expect(rows(page).first()).toBeVisible();
}

/** The open row's id, by its place in the list. */
const activeRow = (page) => list(page).locator('.virtual-row.active');

/** The number in "Transactions (…)". */
const heading = (page) => page.getByRole('heading', { name: /^Transactions \(/ });

async function inbox(app) {
  return (await app.bridge.call('main', 'review_inbox', {})).ok;
}

async function pickCategory(page, name) {
  await page.getByRole('combobox', { name: /Category|Set/ }).fill(name);
  await page.keyboard.press('Enter');
}

test('the inbox is filed with the keyboard', async ({ app, demoVault }) => {
  expect(demoVault).toBeTruthy();
  const { page } = app;
  await openReview(page);
  const before = await inbox(app);
  await expect(heading(page)).toHaveText(`Transactions (${before.length})`);

  await list(page).focus();
  await page.keyboard.press('ArrowDown');
  await expect(activeRow(page)).toHaveAttribute('aria-rowindex', '1');
  await expect(list(page)).toHaveAttribute('aria-activedescendant', await rows(page).first().getAttribute('id'));
  const second = await rows(page).nth(1).innerText();

  await page.keyboard.press('Enter');
  await expect(page.getByRole('combobox')).toBeFocused();
  // Only what fits the sign of the amount: a debit is no income.
  await expect(page.getByRole('option', { name: 'Gehalt' })).toHaveCount(0);
  await expect(page.getByRole('option', { name: 'Shopping' })).toHaveCount(1);
  await pickCategory(page, 'freiz');
  const dialog = page.getByRole('dialog', { name: 'Apply to matching transactions?' });
  await expect(dialog).toBeVisible();
  await dialog.getByRole('button', { name: 'Only this one' }).click();
  await expect(dialog).toBeHidden();

  // The next one moves up and is open; the keyboard is still in the list.
  await expect(heading(page)).toHaveText(`Transactions (${before.length - 1})`);
  await expect(activeRow(page)).toHaveAttribute('aria-rowindex', '1');
  expect(await activeRow(page).innerText()).toBe(second);
  await expect(list(page)).toBeFocused();
  await expect(page.getByRole('navigation').getByRole('button', { name: `Review (${before.length - 1})` })).toBeVisible();

  // Escape in the picker leaves everything as it is.
  await page.keyboard.press('Enter');
  await page.keyboard.press('Escape');
  await expect(list(page)).toBeFocused();
  await expect(heading(page)).toHaveText(`Transactions (${before.length - 1})`);
  await page.keyboard.press('Escape');
  await expect(activeRow(page)).toHaveCount(0);
});

test('suggestions are accepted and dismissed', async ({ app, demoVault }) => {
  expect(demoVault).toBeTruthy();
  const { page } = app;
  await openReview(page);
  const before = await inbox(app);
  const suggested = before.filter((row) => row.suggested_category_id);
  await page.getByRole('button', { name: 'To review' }).click();
  await expect(heading(page)).toHaveText(`Transactions (${suggested.length} of ${before.length})`);

  await rows(page).first().getByRole('button', { name: 'Dismiss suggestion' }).click();
  await expect.poll(async () => (await inbox(app)).filter((row) => row.suggested_category_id).length).toBe(suggested.length - 1);
  expect(await inbox(app)).toHaveLength(before.length);

  const next = (await inbox(app)).find((row) => row.suggested_category_id);
  if (!next) {
    // The filter goes away with the last suggestion, and the list is not left empty.
    await expect(page.getByRole('button', { name: 'To review' })).toHaveCount(0);
    await expect(page.getByRole('button', { name: 'Uncategorized' })).toHaveAttribute('aria-pressed', 'true');
    return;
  }
  await rows(page).first().getByRole('button', { name: 'Accept suggestion' }).click();
  const dialog = page.getByRole('dialog', { name: 'Apply to matching transactions?' });
  await expect.poll(async () => (await dialog.isVisible()) || (await inbox(app)).length < before.length).toBe(true);
  if (await dialog.isVisible()) await page.keyboard.press('Escape');
  // Closing the question means "only this one".
  await expect.poll(async () => (await inbox(app)).map((row) => row.id)).not.toContain(next.id);
});

test('a correction is applied to all matches, with a keyword of the user', async ({ app, demoVault }) => {
  expect(demoVault).toBeTruthy();
  const { page } = app;
  await openReview(page);
  const waiting = (await inbox(app)).filter((row) => row.counterparty === 'Glasfaser Nord');
  expect(waiting.length).toBeGreaterThan(1);
  await rows(page).filter({ hasText: 'Glasfaser' }).first().click();
  await expect(inspector(page)).toContainText('Internet Rechnung');
  await inspector(page).getByRole('button', { name: 'Category' }).click();
  await pickCategory(page, 'telefon');

  const dialog = page.getByRole('dialog');
  const keyword = dialog.getByLabel('Keyword');
  await expect(keyword).toBeFocused();
  await expect(dialog.getByRole('button', { name: `Apply to all (${waiting.length})` })).toBeEnabled();
  await keyword.fill('nirgendwo');
  await expect(dialog.getByRole('button', { name: 'Remember rule' })).toBeEnabled();
  await expect(dialog).toContainText('No other transaction contains it.');
  await keyword.fill('x');
  await expect(dialog).toContainText('Enter at least two characters.');
  await expect(dialog.getByRole('button', { name: 'Remember rule' })).toBeDisabled();
  await keyword.fill('Glasfaser Nord');
  await expect(dialog.getByRole('button', { name: /^Apply to all/ })).toBeEnabled();
  await checkBothThemes(page, 'correction');
  await dialog.getByRole('button', { name: `Apply to all (${waiting.length})` }).click();
  await expect(rows(page).filter({ hasText: 'Glasfaser' })).toHaveCount(0);

  await app.restart();
  await openAccount(page);
  await page.getByRole('searchbox').fill('glasfaser');
  await expect(heading(page)).toHaveText(new RegExp(`\\(${waiting.length} of `));
  await expect(rows(page).filter({ hasText: 'Telefon & Internet' })).toHaveCount(await rows(page).count());
  await rows(page).first().click();
  await expect(inspector(page)).toContainText('set by you');
  await rows(page).nth(1).click();
  await expect(inspector(page)).toContainText('by your rule');
});

test('several rows get a category at once, and undo restores the suggestions', async ({ app, demoVault }) => {
  expect(demoVault).toBeTruthy();
  const { page } = app;
  await openReview(page);
  const before = await inbox(app);
  const firstRow = await rows(page).first().boundingBox();
  const box = (place) => rows(page).nth(place).locator('.txn-pick');
  await box(0).click();
  // Picking moves no row.
  expect(await rows(page).first().boundingBox()).toEqual(firstRow);
  await box(3).click({ modifiers: ['Shift'] });
  await expect(page.getByText('4 selected', { exact: true })).toBeVisible();
  await expect(list(page).getByRole('row', { selected: true })).toHaveCount(4);
  await page.getByRole('checkbox', { name: 'Select all matching' }).click();
  await expect(page.getByText(`${before.length} selected`, { exact: true })).toBeVisible();
  await checkBothThemes(page, 'transactions-bulk');

  // Credits and debits together leave only the transfers.
  expect(before.some((row) => row.amount_cents > 0)).toBe(true);
  await page.getByRole('button', { name: /Category…/ }).click();
  await expect(page.getByText(/Mixed credits and debits/)).toBeVisible();
  await expect(page.getByRole('option')).toHaveCount(2);
  await page.keyboard.press('Escape');
  await page.getByRole('button', { name: 'Clear', exact: true }).click();
  await expect(heading(page)).toBeVisible();

  await box(0).click();
  await box(2).click({ modifiers: ['Shift'] });
  await list(page).focus();
  await page.keyboard.press('Enter');
  await pickCategory(page, 'umbuchung');
  await expect(toasts(page)).toContainText('3 transaction(s) set to "Umbuchung & Sparen"');
  await expect(heading(page)).toHaveText(`Transactions (${before.length - 3})`);
  await toasts(page).getByRole('button', { name: 'Undo' }).click();
  await expect(heading(page)).toHaveText(`Transactions (${before.length})`);
  expect(await inbox(app)).toEqual(before);
});

test('an emptied inbox stays open, and undo fills it again', async ({ app, demoVault }) => {
  expect(demoVault).toBeTruthy();
  const { page } = app;
  await openReview(page);
  await page.getByRole('checkbox', { name: 'Select all matching' }).click();
  await page.getByRole('button', { name: /Category…/ }).click();
  await pickCategory(page, 'umbuchung');
  await expect(list(page)).toHaveCount(0);
  await expect(page.getByText('every transaction has a category')).toBeVisible();
  const inbox = page.getByRole('navigation').getByRole('button', { name: /^Review/ });
  await expect(inbox).toHaveText('Review');
  await expect(inbox).toHaveAttribute('aria-current', 'page');
  await toasts(page).getByRole('button', { name: 'Undo' }).click();
  await expect(inbox).toHaveText(/Review \(\d+\)/);
  await expect(list(page)).toBeVisible();

  await page.getByRole('checkbox', { name: 'Select all matching' }).click();
  await page.getByRole('button', { name: /Category…/ }).click();
  await pickCategory(page, 'umbuchung');
  await expect(list(page)).toHaveCount(0);
  await checkBothThemes(page, 'review-empty');
  // Once left, it is gone from the sidebar.
  await page.getByRole('button', { name: 'Overview' }).click();
  await expect(inbox).toHaveCount(0);
});

test('an account is searched, filtered and sorted', async ({ app, demoVault }) => {
  expect(demoVault).toBeTruthy();
  const { page } = app;
  await openAccount(page);
  const amounts = async () => (await list(page).locator('.txn-amount').allInnerTexts())
    .map((text) => Number(text.replace(/[^\d,-]/g, '').replace(',', '.')));

  await page.getByRole('searchbox').fill('REWE');
  await expect(rows(page).first()).toContainText('REWE');
  await expect(heading(page)).toHaveText(/\(36 of \d+\)/);
  await page.getByRole('button', { name: 'Sort' }).click();
  await page.getByRole('menuitemradio', { name: 'Amount ↑' }).click();
  await expect.poll(async () => {
    const shown = await amounts();
    return shown.every((amount, index) => index === 0 || shown[index - 1] <= amount);
  }).toBe(true);

  await page.getByRole('button', { name: 'Amount & date' }).click();
  await page.getByLabel('Amount from').fill('60');
  await page.getByLabel('Amount to').fill('70,00');
  await expect.poll(async () => (await amounts()).every((amount) => amount <= -60 && amount >= -70)).toBe(true);
  await page.getByLabel('Date from').fill('99.99.2026');
  await page.keyboard.press('Tab');
  await expect(page.getByLabel('Date from')).toHaveAccessibleDescription('Not a valid date');
  await page.getByLabel('Date from').fill('01.01.2030');
  await expect(page.getByText('No transactions match the filter.')).toBeVisible();
  await page.getByRole('button', { name: 'Clear filters' }).click();
  await expect(heading(page)).toHaveText(/^Transactions \(\d+\)$/);

  await page.getByRole('button', { name: 'Filter Category' }).click();
  await page.getByRole('menuitemradio', { name: 'Gehalt' }).click();
  await expect(heading(page)).toHaveText(/\(36 of/);
  await page.getByRole('button', { name: 'All', exact: true }).last().click();
  await page.getByRole('button', { name: 'Period' }).click();
  await page.getByRole('menuitemradio', { name: 'March 2026' }).click();
  await expect(rows(page).first()).toContainText('.03.2026');
  await expect(heading(page)).toHaveText(/ of /);
});

test('opening a row changes neither the list nor its width', async ({ app, demoVault }) => {
  expect(demoVault).toBeTruthy();
  const { page } = app;
  await openAccount(page);
  for (const [width, overlaid] of [[1280, false], [900, true]]) {
    await page.setViewportSize({ width, height: 700 });
    await expect(inspector(page).getByRole('heading', { name: 'Transaction' })).toHaveCount(0);
    const before = await rows(page).nth(2).boundingBox();
    await rows(page).nth(2).click({ position: { x: 150, y: 20 } });
    await expect(inspector(page).getByRole('button', { name: 'Close' })).toBeVisible();
    await expect(inspector(page)).toContainText(/Umsatzliste_Girokonto_2026\.csv/);
    await expect(inspector(page)).toContainText('not verifiable');
    expect(await rows(page).nth(2).boundingBox()).toEqual(before);
    const panel = await inspector(page).boundingBox();
    expect(panel.x < before.x + before.width).toBe(overlaid);
    await checkBothThemes(page, overlaid ? 'account-narrow' : 'account');
    await inspector(page).getByRole('button', { name: 'Close' }).click();
  }
});

test('the shown rows are exported as shown', async ({ app, demoVault }) => {
  expect(demoVault).toBeTruthy();
  const { page } = app;
  await openAccount(page);
  await page.getByRole('searchbox').fill('Spotify');
  await expect(heading(page)).toHaveText(/\(18 of/);
  app.answerDialog(null);
  await page.getByRole('button', { name: 'Export CSV' }).click();
  await expect.poll(() => app.bridge.callsOf('export_transactions').length).toBe(0);
  app.answerDialog(app.path('export.csv'));
  await page.getByRole('button', { name: 'Export CSV' }).click();
  await expect(toasts(page)).toContainText('Exported 18 transaction(s) to export.csv.');
  const lines = readFileSync(app.path('export.csv'), 'utf8').trim().split('\r\n');
  expect(lines).toHaveLength(19);
  expect(lines[0]).toContain('Booking date');
  expect(lines[1]).toContain('Spotify');
  app.answerDialog(app.path('missing/export.csv'));
  await page.getByRole('button', { name: 'Export CSV' }).click();
  await expect(page.getByRole('alert')).toContainText('The file could not be written');
});

test('an account categorizes what is open, and the category manager opens from the picker', async ({ app, demoVault }) => {
  expect(demoVault).toBeTruthy();
  const { page } = app;
  await openAccount(page);
  await page.getByRole('button', { name: /^Categorize \d+$/ }).click();
  await expect(toasts(page)).toContainText(/Applied \d+ rule match/);
  await rows(page).first().click();
  await inspector(page).getByRole('button', { name: 'Category' }).click();
  await page.keyboard.press('ArrowUp');
  await page.keyboard.press('ArrowUp');
  await page.getByRole('option', { name: 'Manage categories…' }).click();
  await expect(page.getByRole('dialog', { name: 'Manage categories' })).toBeVisible();
});

test('the inbox in both languages and themes', async ({ app, demoVault }) => {
  expect(demoVault).toBeTruthy();
  const { page } = app;
  await openReview(page);
  await checkBothThemes(page, 'review');
  await rows(page).filter({ hasText: '?' }).first().click();
  await expect(inspector(page)).toContainText('Suggested');
  await checkBothThemes(page, 'review-open');
  await inspector(page).getByRole('button', { name: 'Category' }).click();
  await checkBothThemes(page, 'category-picker');
  await page.keyboard.press('Escape');
  await inspector(page).getByRole('button', { name: 'Close' }).click();
  await page.getByText('All transactions').click();
  await expect(heading(page)).toHaveText(/\((2|3)\d\d\)/);
  await page.setViewportSize({ width: 900, height: 600 });
  await page.getByRole('button', { name: 'Switch language: EN' }).click();
  await expect(page.getByRole('heading', { name: 'Prüfen' })).toBeVisible();
  await page.getByRole('button', { name: 'Betrag & Datum' }).click();
  await checkBothThemes(page, 'review-narrow-de');
});

test('20,000 rows are searched and picked without delay', async ({ app, largeVault }) => {
  expect(largeVault).toBeTruthy();
  const { page } = app;
  await openAccount(page);
  await expect(heading(page)).toHaveText(/\(15\d\d\d\)/);
  expect(await rows(page).count()).toBeLessThan(40);
  await list(page).focus();
  await page.keyboard.press('End');
  await expect(activeRow(page)).toBeInViewport();
  const started = Date.now();
  await page.getByRole('searchbox').fill('Kiosk');
  await expect(heading(page)).toHaveText(/ of /);
  const took = Date.now() - started;
  test.info().annotations.push({ type: 'search', description: `${took} ms` });
  expect(took).toBeLessThan(1000);
  await list(page).focus();
  await page.keyboard.press('ControlOrMeta+a');
  await expect(page.getByText(/^\d+ selected$/)).toBeVisible();
});
