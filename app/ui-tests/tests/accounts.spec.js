// The accounts: profiles and accounts in the sidebar, the import with its review and history, and
// the Depot with its live prices.
import { copyFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { test, expect } from '../support/fixtures.js';
import { repoRoot } from '../support/paths.js';
import { checkBothThemes, createVault } from '../support/ui.js';

const sidebar = (page) => page.getByRole('navigation', { name: 'Navigation' });
const card = (page, name) => sidebar(page).getByRole('listitem').getByRole('button', { name: new RegExp(`^${name}`) });
const toast = (page) => page.getByRole('region', { name: 'Notifications' });
const heading = (page, name) => page.getByRole('main').getByRole('heading', { level: 1, name });

/** Writes a DKB "Umsatzliste" of `rows` ([date, payee, purpose, amount]) and returns its path. */
function giroExport(app, name, rows, { iban = 'DE02120300000000202051', balance = '1.000,00' } = {}) {
  const lines = rows.map(([date, payee, purpose, amount]) => `"${date}";"${date}";"Gebucht";"";"${payee}";"${purpose}";"Ausgang";"";"${amount}"`);
  const text = [
    `"Girokonto";"${iban}"`,
    `"Kontostand vom 31.07.2026:";"${balance} €"`,
    '"Buchungsdatum";"Wertstellung";"Status";"Zahlungspflichtige*r";"Zahlungsempfänger*in";"Verwendungszweck";"Umsatztyp";"IBAN";"Betrag (€)"',
    ...lines,
  ].join('\n');
  writeFileSync(app.path(name), text);
  return app.path(name);
}

/** Copies the synthetic statement `name` from fixtures/pdf into the test's folder. */
function pdf(app, name) {
  copyFileSync(join(repoRoot, 'fixtures/pdf', name), app.path(name));
  return app.path(name);
}

async function addAccount(page, name, { bank, type } = {}) {
  await sidebar(page).getByRole('button', { name: 'Add account', exact: true }).click();
  const dialog = page.getByRole('dialog', { name: 'Add account' });
  await dialog.getByLabel('Name').fill(name);
  if (bank) await dialog.getByRole('radio', { name: bank }).check({ force: true });
  if (type) await dialog.getByRole('radio', { name: type }).check({ force: true });
  await dialog.getByRole('button', { name: 'Add', exact: true }).click();
  await expect(heading(page, name)).toBeVisible();
}

async function importFiles(app, paths) {
  app.answerDialog(paths);
  await app.page.getByRole('button', { name: 'Import statement…' }).first().click();
}

test('a new vault is filled from the hints: profile, account, import', async ({ app }) => {
  const { page } = app;
  await createVault(app);
  await sidebar(page).getByRole('button', { name: '+ Add profile' }).click();
  const profile = page.getByRole('dialog', { name: 'Add profile' });
  await expect(profile.getByLabel('Name')).toBeFocused();
  await expect(profile.getByRole('button', { name: 'Add', exact: true })).toBeDisabled();
  await profile.getByRole('radio', { name: 'Violet' }).check({ force: true });
  await profile.getByLabel('Name').fill('Carla');
  await page.keyboard.press('Enter');
  await expect(profile).toBeHidden();
  await sidebar(page).getByRole('button', { name: 'Carla' }).click();
  await expect(sidebar(page).getByText('No accounts for this profile')).toBeVisible();
  await sidebar(page).getByRole('button', { name: 'All', exact: true }).click();

  await sidebar(page).getByRole('button', { name: '+ Add account' }).click();
  const account = page.getByRole('dialog', { name: 'Add account' });
  await expect(account.getByText('Import: DKB Kontoauszug (PDF) or Umsatzliste (CSV)')).toBeVisible();
  await account.getByRole('radio', { name: 'ING' }).check({ force: true });
  await expect(account.getByRole('radio', { name: 'Girokonto' })).toHaveCount(0);
  await expect(account.getByRole('radio', { name: 'Depot' })).toBeChecked();
  await account.getByRole('radio', { name: 'DKB' }).check({ force: true });
  await expect(account.getByRole('radio', { name: 'Depot' })).toHaveCount(0);
  await account.getByLabel('Name').fill('Haushalt');
  await account.getByLabel('IBAN').fill('DE02120300000000202051');
  await account.getByRole('checkbox', { name: 'Carla' }).check();
  await checkBothThemes(page, 'accounts-add');
  await account.getByRole('button', { name: 'Add', exact: true }).click();

  await expect(heading(page, 'Haushalt')).toBeVisible();
  await expect(page.getByText('Girokonto · DKB · DE02 1203 0000 0000 2020 51')).toBeVisible();
  await expect(page.getByText('No transactions yet. Import a statement.')).toBeVisible();
  await expect(card(page, 'Haushalt')).toContainText('Carla');
  await checkBothThemes(page, 'accounts-empty');

  await importFiles(app, [giroExport(app, 'juli.csv', [['07.07.2026', 'REWE Markt', 'Kartenzahlung', '-27,84']])]);
  const review = page.getByRole('dialog', { name: 'Review import' });
  await review.getByRole('button', { name: 'Import', exact: true }).click();
  await expect(toast(page)).toContainText('Imported 1 item(s) from juli.csv; 1 categorized, 0 to review.');
  await expect(card(page, 'Haushalt')).toContainText('1.000,00 €');

  await app.restart();
  await expect(card(page, 'Haushalt')).toContainText('Carla');
  await expect(card(page, 'Haushalt')).toContainText('1.000,00 €');
});

test('profiles filter the accounts and are renamed and deleted', async ({ app, demoVault }) => {
  expect(demoVault).toBeTruthy();
  const { page } = app;
  await expect(card(page, 'Girokonto')).toContainText('4.318,07 €');
  await expect(card(page, 'Girokonto')).toContainText('without a category');
  const filter = sidebar(page).getByRole('group', { name: 'Profiles' });
  await card(page, 'Depot').click();
  await filter.getByRole('button', { name: 'Anna' }).click();
  await expect(filter.getByRole('button', { name: 'Anna' })).toHaveAttribute('aria-pressed', 'true');
  await expect(card(page, 'Depot')).toHaveCount(0);
  await expect(heading(page, 'Depot')).toHaveCount(0);
  await expect(card(page, 'Kreditkarte')).toBeVisible();

  await sidebar(page).getByRole('button', { name: 'Manage profiles' }).click();
  const dialog = page.getByRole('dialog', { name: 'Manage profiles' });
  await expect(dialog.getByRole('listitem').filter({ hasText: 'Ben' })).toContainText('Accounts: 3');
  await checkBothThemes(page, 'accounts-profiles');
  await dialog.getByRole('button', { name: 'Edit Ben' }).click();
  await dialog.getByLabel('Name').fill('Benjamin');
  await dialog.getByRole('radio', { name: 'Green' }).check({ force: true });
  await dialog.getByRole('button', { name: 'Save' }).click();
  await expect(filter.getByRole('button', { name: 'Benjamin', includeHidden: true })).toHaveCount(1);

  await dialog.getByRole('button', { name: 'Delete Anna' }).click();
  const question = page.getByRole('dialog', { name: 'Delete profile “Anna”?' });
  await expect(question).toContainText('It will be removed as an owner from 3 account(s); those accounts and their data stay.');
  await expect(question.getByRole('button', { name: 'Cancel' })).toBeFocused();
  await question.getByRole('button', { name: 'Delete' }).click();
  await expect(question).toBeHidden();
  await dialog.getByRole('button', { name: 'Done' }).click();
  // The filter for the deleted profile is gone, too.
  await expect(card(page, 'Depot')).toBeVisible();
  await expect(card(page, 'Kreditkarte')).not.toContainText('Anna');
  await app.restart();
  await expect(filter.getByRole('button')).toHaveText(['All', 'Benjamin']);
});

test('the owners of an account are edited in its header', async ({ app, demoVault }) => {
  expect(demoVault).toBeTruthy();
  const { page } = app;
  await card(page, 'Kreditkarte').click();
  await page.getByRole('main').getByRole('button', { name: /Edit owners/ }).click();
  const dialog = page.getByRole('dialog', { name: 'Owners of “Kreditkarte”' });
  await expect(dialog.getByRole('checkbox', { name: 'Anna' })).toBeChecked();
  await dialog.getByRole('checkbox', { name: 'Anna' }).uncheck();
  await dialog.getByRole('button', { name: 'Save' }).click();
  const assign = page.getByRole('main').getByRole('button', { name: '+ Assign owner' });
  await assign.click();
  await dialog.getByRole('checkbox', { name: 'Ben' }).check();
  await dialog.getByRole('button', { name: 'Save' }).click();
  await expect(card(page, 'Kreditkarte')).toContainText('Ben');
  await expect(page.getByRole('main').getByRole('button', { name: /Edit owners/ })).toContainText('Ben');
});

test('an import is reviewed with its duplicates, warnings and failures', async ({ app, demoVault }) => {
  expect(demoVault).toBeTruthy();
  const { page } = app;
  await card(page, 'Girokonto').click();
  const fresh = giroExport(app, 'august.csv', [
    ['01.07.2026', 'Hausverwaltung Lindenhof', 'Miete Wohnung 12', '-1.220,00'],
    ['05.08.2026', 'Laden am Eck', 'Kartenzahlung', '-12,50'],
  ], { iban: 'DE89370400440532013000' });
  writeFileSync(app.path('notes.csv'), 'a;b\n1;2');
  await importFiles(app, [fresh, app.path('notes.csv'), pdf(app, 'dkb-visa.pdf'), pdf(app, 'ing-depot.pdf')]);

  const review = page.getByRole('dialog', { name: 'Review import' });
  await expect(review).toContainText('2 transactions · 1 new, 1 already imported · 01.07.2026 to 05.08.2026');
  await expect(review).toContainText('IBAN does not match: account DE02120300000000202051 vs statement DE89370400440532013000');
  await expect(review).toContainText('Balance not verifiable from this export (no opening balance)');
  const failures = review.getByRole('alert').filter({ hasText: 'Left out' });
  await expect(failures.getByRole('listitem')).toHaveCount(3);
  await expect(failures).toContainText('Not a statement or export that this account can import.');
  await expect(failures).toContainText('This is a statement for a Kreditkarte');
  const rows = review.getByRole('list', { name: 'august.csv' });
  await expect(rows.getByRole('listitem').filter({ hasText: 'Hausverwaltung' })).toContainText('already imported');
  await expect(rows.getByRole('listitem').filter({ hasText: 'Laden' })).not.toContainText('already imported');
  await checkBothThemes(page, 'accounts-review');

  // Cancelled, nothing is stored.
  await review.getByRole('button', { name: 'Cancel' }).click();
  await expect(page.getByRole('button', { name: 'History (2)' })).toBeVisible();
  await importFiles(app, [fresh]);
  await review.getByRole('button', { name: 'Import', exact: true }).click();
  await expect(toast(page)).toContainText('Imported 1 item(s) from august.csv');
  await expect(page.getByRole('button', { name: 'History (3)' })).toBeVisible();

  // Once more there is nothing new.
  await importFiles(app, [fresh]);
  await expect(review).toContainText('Already imported: all 2 transactions are duplicates');
  await expect(review.getByRole('button', { name: 'Import', exact: true })).toBeDisabled();
});

test('files that cannot be imported at all say why', async ({ app, demoVault }) => {
  expect(demoVault).toBeTruthy();
  const { page } = app;
  await card(page, 'Kreditkarte').click();
  app.answerDialog(null);
  await page.getByRole('button', { name: 'Import statement…' }).click();
  await expect(page.getByRole('button', { name: 'Import statement…' })).toBeEnabled();
  await expect(page.getByRole('dialog')).toHaveCount(0);

  await importFiles(app, [app.path('missing.pdf')]);
  const review = page.getByRole('dialog', { name: 'Review import' });
  await expect(review.getByRole('alert')).toContainText('The file cannot be read');
  await expect(review.getByRole('button', { name: 'Import', exact: true })).toHaveCount(0);
  await review.getByRole('button', { name: 'Close' }).click();
  await expect(review).toBeHidden();
});

test('several statements are imported at once and one is taken back', async ({ app }) => {
  const { page } = app;
  await createVault(app);
  await addAccount(page, 'Alltag');
  const second = giroExport(app, 'september.csv', [['03.09.2026', 'Laden am Eck', 'Kartenzahlung', '-9,99']]);
  await importFiles(app, [pdf(app, 'dkb-giro.pdf'), second]);
  const review = page.getByRole('dialog', { name: 'Review import · 2 files' });
  await expect(review.getByRole('list')).toHaveCount(0);
  await review.getByText(/entries|entry/).first().click();
  await expect(review.getByRole('list', { name: 'dkb-giro.pdf' })).toBeVisible();
  await checkBothThemes(page, 'accounts-review-files');
  await review.getByRole('button', { name: 'Import all' }).click();
  await expect(toast(page)).toContainText('from 2 files');

  await page.getByRole('button', { name: 'History (2)' }).click();
  const history = page.getByRole('dialog', { name: 'Import history' });
  await expect(history.getByRole('listitem').filter({ hasText: 'september.csv' })).toContainText('not verifiable');
  await expect(history.getByRole('listitem').filter({ hasText: 'dkb-giro.pdf' })).toContainText(/reconcile/);
  await checkBothThemes(page, 'accounts-history');
  await history.getByRole('button', { name: 'Undo the import of september.csv' }).click();
  const question = page.getByRole('dialog', { name: 'Undo this import?' });
  await expect(question).toContainText('Remove "september.csv" and the 1 item(s) it added? This can\'t be undone.');
  await question.getByRole('button', { name: 'Remove' }).click();
  await expect(history.getByRole('listitem')).toHaveCount(1);
  await history.getByRole('button', { name: 'Done' }).click();
  await expect(page.getByRole('button', { name: 'History (1)' })).toBeVisible();
});

test('files dropped on the window are reviewed for the open account', async ({ app, demoVault }) => {
  expect(demoVault).toBeTruthy();
  const { page } = app;
  const emit = (event, payload) => page.evaluate(([name, data]) => window.__vaultEmit(name, data), [event, payload]);
  const file = giroExport(app, 'drop.csv', [['06.08.2026', 'Laden am Eck', 'Kartenzahlung', '-1,00']]);
  const position = { x: 1, y: 1 };
  // Without an open account there is nowhere to put them, now and later.
  await emit('tauri://drag-drop', { paths: [file], position });
  await card(page, 'Girokonto').click();
  await expect(heading(page, 'Girokonto')).toBeVisible();
  await emit('tauri://drag-enter', { paths: [file], position });
  const hint = page.getByText('Drop statements to import them into Girokonto');
  await expect(hint).toBeVisible();
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await emit('tauri://drag-leave', null);
  await expect(hint).toHaveCount(0);
  await emit('tauri://drag-enter', { paths: [file], position });
  await emit('tauri://drag-drop', { paths: [file], position });
  await expect(page.getByRole('dialog', { name: 'Review import' })).toContainText('drop.csv');
  await expect(hint).toHaveCount(0);
});

test('an account is deleted after a warning', async ({ app, demoVault }) => {
  expect(demoVault).toBeTruthy();
  const { page } = app;
  await card(page, 'Tagesgeld').click();
  await page.getByRole('button', { name: 'Delete account' }).click();
  const question = page.getByRole('dialog', { name: 'Delete account?' });
  await expect(question).toContainText('Delete "Tagesgeld" and all its transactions, holdings and import history? This can\'t be undone.');
  await page.keyboard.press('Escape');
  await expect(question).toBeHidden();
  await expect(heading(page, 'Tagesgeld')).toBeVisible();
  await page.getByRole('button', { name: 'Delete account' }).click();
  await question.getByRole('button', { name: 'Delete' }).click();
  await expect(card(page, 'Tagesgeld')).toHaveCount(0);
  await expect(sidebar(page).getByRole('button', { name: 'Overview' })).toHaveAttribute('aria-current', 'page');
  await app.bridge.settled();
  await expect(page.getByRole('alert')).toHaveCount(0);
  await app.restart();
  await expect(card(page, 'Girokonto')).toBeVisible();
  await expect(card(page, 'Tagesgeld')).toHaveCount(0);
});

test('a Depot shows its snapshots and live prices only after consent', async ({ app, demoVault }) => {
  expect(demoVault).toBeTruthy();
  const { page } = app;
  await card(page, 'Depot').click();
  const table = page.getByRole('region', { name: 'Holdings' });
  await expect(table.getByRole('row')).toHaveCount(4);
  await expect(table.getByRole('row').filter({ hasText: 'Welt Aktien ETF' })).toContainText('103,55 EUR');
  await expect(page.locator('.header-amount')).toHaveText('17.797,10 €');
  await checkBothThemes(page, 'accounts-depot');

  const picker = page.getByRole('button', { name: /^Snapshot/ });
  await expect(picker).toContainText('15.07.2026');
  await picker.click();
  await page.getByRole('menuitemradio', { name: '30.09.2025' }).click();
  await expect(picker).toContainText('30.09.2025');
  await expect(table.getByRole('row').filter({ hasText: 'Welt Aktien ETF' })).toContainText('91,20 EUR');

  await page.getByRole('button', { name: 'Refresh prices' }).click();
  const consent = page.getByRole('dialog', { name: 'Enable live prices?' });
  await expect(consent).toContainText('Börse Frankfurt');
  await checkBothThemes(page, 'accounts-consent');
  await consent.getByRole('button', { name: 'Cancel' }).click();
  expect(app.bridge.callsOf('refresh_quotes')).toHaveLength(0);
  await page.getByRole('button', { name: 'Refresh prices' }).click();
  await consent.getByRole('button', { name: 'Enable' }).click();
  await expect(toast(page)).toContainText('2 position(s) repriced, 1 kept from the statement');
  await expect(picker).toContainText('31.07.2026 (live)');
  await expect(table.getByText('from the statement')).toHaveCount(1);
  await expect(table.getByRole('row').filter({ hasText: 'Beispielanleihe' })).toContainText('from the statement');
  await expect(table.getByRole('row').filter({ hasText: 'Welt Aktien ETF' })).toContainText('31.07.2026 18:00');
  await checkBothThemes(page, 'accounts-depot-live');

  // Allowed once, the next refresh asks no more; it replaces the snapshot of the day.
  await page.getByRole('button', { name: 'Refresh prices' }).click();
  await expect.poll(() => app.bridge.callsOf('refresh_quotes').filter((call) => call.ok).length).toBe(2);
  await expect(consent).toBeHidden();
  await expect(page.getByRole('button', { name: 'History (6)' })).toBeVisible();
  await page.getByRole('button', { name: 'Turn off live prices' }).click();
  await expect(page.getByRole('button', { name: 'Turn off live prices' })).toHaveCount(0);
  await page.getByRole('button', { name: 'Refresh prices' }).click();
  await expect(consent).toBeVisible();
});

test('a refresh that changes nothing says why', async ({ app, demoVault }) => {
  expect(demoVault).toBeTruthy();
  const { page } = app;
  await card(page, 'Depot').click();
  await app.bridge.call('main', 'set_live_quotes', { accountId: app.bridge.callsOf('account_view').at(-1).args.accountId, enabled: true });
  const statement = [
    '"Depotübersicht 31.07.2026"',
    '"Depotnummer";"8012345678"',
    '"ISIN";"Wertpapiername";"Stück/Nominale";"Einheit";"Einstandskurs";"Währung";"Einstandswert";"Währung";"Kurs";"Währung";"Kursdatum";"Börse";"Kurswert";"Währung"',
    '"IE000DEMO001";"Welt Aktien ETF (thesaurierend)";"2,5";"Stück";"";"";"";"";"100,00";"EUR";"";"";"250,00";"EUR"',
    '"";"";"";"";"";"Depot-Gesamtwert";"";"";"";"";"";"";"250,00";"EUR"',
  ].join('\n');
  writeFileSync(app.path('heute.csv'), statement);
  await importFiles(app, [app.path('heute.csv')]);
  const review = page.getByRole('dialog', { name: 'Review import' });
  await expect(review).toContainText('1 holding · 31.07.2026');
  await expect(review.getByText('reconciles', { exact: true })).toBeVisible();
  await review.getByRole('button', { name: 'Import', exact: true }).click();
  await expect(page.locator('.header-amount')).toHaveText('250,00 €');
  await expect(page.getByRole('region', { name: 'Holdings' }).getByRole('row').filter({ hasText: 'ETF' })).toContainText('2,5');
  await page.getByRole('button', { name: 'Refresh prices' }).click();
  await expect(toast(page)).toContainText('A statement is already dated today; it is kept rather than overwritten.');

  // The same statement again would replace its snapshot, which the review says.
  await importFiles(app, [app.path('heute.csv')]);
  await expect(review).toContainText('A snapshot for 31.07.2026 already exists and will be replaced.');
});

test('the sidebar and the header cope with long names and a small window', async ({ app }) => {
  const { page } = app;
  await page.setViewportSize({ width: 900, height: 600 });
  await createVault(app);
  const long = 'Gemeinschaftskonto für die Wohnung in der Donaudampfschifffahrtsstraße';
  for (const name of [long, 'Zwei', 'Drei', 'Vier', 'Fünf', 'Sechs']) await addAccount(page, name);
  await expect(card(page, 'Sechs')).toBeInViewport();
  await card(page, 'Gemeinschaftskonto').click();
  await expect(heading(page, long)).toBeVisible();
  const overflow = await page.evaluate(() => [...document.querySelectorAll('.sidebar, .content')].filter((element) => element.scrollWidth > element.clientWidth).map((element) => element.className));
  expect(overflow).toEqual([]);
  await page.getByRole('button', { name: 'Switch language: EN' }).click();
  await expect(page.getByRole('button', { name: 'Auszug importieren…' }).first()).toBeVisible();
  await checkBothThemes(page, 'accounts-small');
});
