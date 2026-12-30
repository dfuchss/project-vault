// The overview: period, totals, spending, cash flow, recurring series and the forecast.
import { writeFileSync } from 'node:fs';
import { test, expect } from '../support/fixtures.js';
import { checkBothThemes, createVault } from '../support/ui.js';

/** "1.452,39 €" as cents. */
const cents = (text) => Number(text.replace(/[^\d-]/g, ''));

const pill = (page) => page.getByRole('button', { name: /^Period/ });
const panel = (page, title) => page.locator('section.card').filter({ has: page.getByRole('heading', { name: title }) });
const spending = (page) => panel(page, /^Spending by category/);
const cashFlow = (page) => panel(page, 'Monthly cash flow');
const recurring = (page) => panel(page, 'Recurring');
const forecast = (page) => panel(page, /^Forecast/);
const total = (page, name) => page.locator('.total').filter({ has: page.getByText(name, { exact: true }) });
const legend = (page) => spending(page).getByRole('listitem').getByRole('button');

async function choosePeriod(page, name) {
  await pill(page).click();
  await page.getByRole('menuitemradio', { name, exact: true }).click();
  await expect(pill(page)).toContainText(name);
}

/** The answer of a command, which must succeed. */
async function ask(app, cmd, args) {
  const answer = await app.bridge.call('main', cmd, args);
  expect(answer, cmd).not.toHaveProperty('error');
  return answer.ok;
}

/** A vault with one current account; every booking is [dd.mm.yyyy, euros, counterparty, purpose]. */
async function vaultWith(app, balance, bookings) {
  await createVault(app);
  const input = { name: 'Giro', bank: 'DKB', account_type: 'GIRO', iban: '', owner_ids: [] };
  const accountId = await ask(app, 'add_account', { input });
  const rows = bookings.map(([day, euros, who, what]) => [
    day, day, 'Gebucht', euros < 0 ? '' : who, euros < 0 ? who : '', what,
    euros < 0 ? 'Ausgang' : 'Eingang', '', `${euros},00`,
  ]);
  const lines = [
    ['Girokonto', ''],
    ['Kontostand vom 31.07.2026:', `${balance},00 €`],
    ['Buchungsdatum', 'Wertstellung', 'Status', 'Zahlungspflichtige*r', 'Zahlungsempfänger*in',
      'Verwendungszweck', 'Umsatztyp', 'IBAN', 'Betrag (€)'],
    ...rows,
  ];
  const path = app.path('umsaetze.csv');
  writeFileSync(path, lines.map((line) => line.map((cell) => `"${cell}"`).join(';')).join('\n'));
  const review = await ask(app, 'review_import', { accountId, paths: [path] });
  expect(review.failures).toEqual([]);
  await ask(app, 'commit_import', { reviewId: review.id });
  await app.restart();
}

test('the period changes totals and spending, but neither history nor forecast', async ({ app, demoVault }) => {
  const { page } = app;
  expect(demoVault).toBeTruthy();
  await expect(pill(page)).toContainText('July 2026');
  await expect(spending(page).getByRole('heading')).toHaveText('Spending by category · July 2026');
  const expense = await total(page, 'Expense').locator('.total-amount').textContent();
  const netWorth = await total(page, 'Net worth').locator('.total-amount').textContent();
  const history = await cashFlow(page).locator('table').textContent();
  const projected = await forecast(page).locator('table').textContent();

  for (const name of ['All time', 'Last 3 months', 'Last 6 months', 'Last 12 months', 'Year to date', '2025', 'February 2025']) {
    await choosePeriod(page, name);
    await expect(spending(page).getByRole('heading')).toHaveText(`Spending by category · ${name}`);
  }
  await expect(total(page, 'Expense').locator('.total-amount')).not.toHaveText(expense);
  await expect(total(page, 'Net worth').locator('.total-amount')).toHaveText(netWorth);
  expect(await cashFlow(page).locator('table').textContent()).toBe(history);
  expect(await forecast(page).locator('table').textContent()).toBe(projected);
  await expect(cashFlow(page)).toContainText('not affected by the period');
  await expect(forecast(page)).toContainText('not affected by the period');
});

test('an own range is checked, put in order and shown again', async ({ app, demoVault }) => {
  const { page } = app;
  expect(demoVault).toBeTruthy();
  const open = async () => {
    await pill(page).click();
    await page.getByRole('menuitemradio', { name: 'Custom range…' }).click();
  };
  await open();
  const dialog = page.getByRole('dialog', { name: 'Custom date range' });
  const [from, to, apply] = [dialog.getByLabel('From'), dialog.getByLabel('To'), dialog.getByRole('button', { name: 'Apply' })];
  await expect(from).toBeFocused();
  await expect(apply).toBeDisabled();
  await from.fill('15.06.2026');
  await expect(apply).toBeEnabled();
  // A mistyped day must not count as an open end.
  await to.fill('45.45.2026');
  await expect(apply).toBeDisabled();
  await page.keyboard.press('Tab');
  await expect(to).toHaveAccessibleDescription('Not a valid date');
  await to.fill('2026-05-01');
  await expect(dialog.getByRole('status')).toHaveText('01.05.2026 – 15.06.2026');
  await to.press('Enter');
  await expect(dialog).toBeHidden();
  await expect(pill(page)).toContainText('01.05.2026 – 15.06.2026');
  await expect(spending(page).getByRole('heading')).toContainText('01.05.2026 – 15.06.2026');

  await open();
  await expect(from).toHaveValue('01.05.2026');
  await expect(to).toHaveValue('15.06.2026');
  await from.fill('');
  await apply.click();
  await expect(pill(page)).toContainText('until 15.06.2026');
});

test('ring and legend add up, and every slice opens its transactions', async ({ app, demoVault }) => {
  const { page } = app;
  expect(demoVault).toBeTruthy();
  await choosePeriod(page, 'All time');
  const amounts = await legend(page).locator('.legend-amount').allTextContents();
  const whole = cents(await page.locator('.donut-center strong').textContent());
  expect(amounts.map(cents).reduce((sum, amount) => sum + amount, 0)).toBe(whole);
  expect(whole).toBe(cents(await total(page, 'Expense').locator('.total-amount').textContent()));
  await expect(legend(page).last()).toContainText(/Other \(\d+ categories\)/);
  await expect(page.locator('.donut-slice')).toHaveCount(amounts.length);

  for (const row of [legend(page).first(), legend(page).last(), legend(page).filter({ hasText: 'Uncategorized' })]) {
    if (await row.count() === 0) continue;
    const name = await row.locator('.ellipsis').textContent();
    const amount = await row.locator('.legend-amount').textContent();
    // With the keyboard: WebKit gives a clicked button no focus that could come back to it.
    await row.press('Enter');
    const dialog = page.getByRole('dialog', { name });
    await expect(dialog.locator('.spending-summary strong')).toHaveText(amount);
    await expect(dialog.getByText(/^All time · [\d.]+ transactions?$/)).toBeVisible();
    await expect(dialog.getByRole('listitem').first()).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(dialog).toBeHidden();
    await expect(row).toBeFocused();
  }

  // The first slice begins at the top of the ring and is the biggest.
  const name = await legend(page).first().locator('.ellipsis').textContent();
  const ring = await page.locator('.donut svg').boundingBox();
  await page.mouse.move(ring.x + ring.width * 0.6, ring.y + ring.height * 0.09);
  await expect(legend(page).first()).toHaveClass(/highlighted/);
  await page.mouse.down();
  await page.mouse.up();
  await expect(page.getByRole('dialog', { name })).toBeVisible();
});

test('uncategorised spending can be looked into', async ({ app, demoVault }) => {
  const { page } = app;
  expect(demoVault).toBeTruthy();
  await legend(page).filter({ hasText: 'Uncategorized' }).click();
  const dialog = page.getByRole('dialog', { name: 'Uncategorized' });
  await expect(dialog.getByRole('listitem')).toHaveCount(5);
  await expect(dialog.getByRole('listitem').filter({ hasText: 'Trattoria Da Vito' })).toContainText(/22\.07\.2026 · Kartenzahlung\d+,\d\d\s€/);
  await dialog.getByRole('button', { name: 'Done' }).click();
  await expect(dialog).toBeHidden();
});

test('a month of the cash flow is read, reached with the keyboard and chosen', async ({ app, demoVault }) => {
  const { page } = app;
  expect(demoVault).toBeTruthy();
  const chart = cashFlow(page).getByRole('group', { name: 'Cash flow by month' });
  const months = chart.getByRole('button');
  await expect(months).toHaveCount(12);
  const july = chart.getByRole('button', { name: /^July 2026/ });
  await expect(july).toHaveAttribute('aria-pressed', 'true');

  const tooltip = cashFlow(page).locator('.chart-tooltip');
  await months.nth(3).hover();
  await expect(tooltip).toContainText('November 2025');
  await expect(tooltip).toContainText(/Income.*Expense.*Net/);
  await page.mouse.move(5, 5);
  await expect(tooltip).toHaveCount(0);

  await july.focus();
  await page.keyboard.press('ArrowLeft');
  const june = chart.getByRole('button', { name: /^June 2026/ });
  await expect(june).toBeFocused();
  await expect(tooltip).toContainText('June 2026');
  await page.keyboard.press('Enter');
  await expect(pill(page)).toContainText('June 2026');
  await expect(june).toHaveAttribute('aria-pressed', 'true');
  await expect(june).toBeFocused();
  await months.first().click();
  await expect(pill(page)).toContainText('August 2025');
  await choosePeriod(page, 'All time');
  await expect(chart.locator('[aria-pressed=true]')).toHaveCount(0);

  await cashFlow(page).getByText('Show as table').click();
  await expect(cashFlow(page).getByRole('row')).toHaveCount(13);
  await expect(cashFlow(page).getByRole('row', { name: /^July 2026/ })).toBeVisible();
});

test('the forecast shows what each month is made of', async ({ app, demoVault }) => {
  const { page } = app;
  expect(demoVault).toBeTruthy();
  const amounts = forecast(page).locator('.figures strong');
  await expect(amounts).toHaveCount(5);
  const figures = (await amounts.allTextContents()).map(cents);
  const [fixedIncome, fixedCosts, irregularIncome, variableSpending, typicalChange] = figures;
  expect(fixedIncome - fixedCosts + irregularIncome - variableSpending).toBe(typicalChange);
  await expect(forecast(page)).toContainText('80 % range');

  await forecast(page).getByText('Show as table').click();
  const rows = forecast(page).locator('tbody tr');
  // What is left of July and the six months after it.
  await expect(rows).toHaveCount(7);
  await expect(rows.first()).toContainText('July 2026');
  let balance = cents(await total(page, 'Net worth').locator('.total-amount').textContent());
  for (const row of await rows.all()) {
    const [income, costs, irregular, lowest, expected, highest] = (await row.locator('td').allTextContents()).map(cents);
    balance += income - costs + irregular;
    expect(expected).toBe(balance);
    expect(lowest).toBeLessThanOrEqual(expected);
    expect(highest).toBeGreaterThanOrEqual(expected);
  }
  // The table fits its card, also in the narrowest one beside another and in German.
  await page.getByRole('button', { name: /Switch language/ }).click();
  for (const width of [900, 1480]) {
    await resize(page, { width, height: 860 });
    const overflow = await page.locator('.chart-table[open]').evaluate((table) => table.scrollWidth - table.clientWidth);
    expect(overflow, `${width} px`).toBeLessThanOrEqual(0);
  }
});

test('a detected series is renamed, hidden, shown again and reset', async ({ app, demoVault }) => {
  const { page } = app;
  expect(demoVault).toBeTruthy();
  const row = (name) => recurring(page).getByRole('button', { name });
  await expect(row(/^Hausverwaltung Lindenhof/)).toContainText('-1.150,00 € → -1.220,00 € since January 2026');
  // An ended one comes last, behind those that still cost something.
  await expect(row(/^FitHaus Auental/)).toHaveCount(0);
  await recurring(page).getByRole('button', { name: /^Show all/ }).click();
  await expect(row(/^FitHaus Auental/)).toContainText('ended · last seen February 2026');
  await expect(recurring(page)).toContainText(/series (has|have) ended \(dimmed\) and (is|are) left out of the forecast\./);

  await row(/^Hausverwaltung Lindenhof/).press('Enter');
  const dialog = page.getByRole('dialog', { name: 'Recurring series' });
  await expect(dialog).toContainText('Detected as "Hausverwaltung Lindenhof" · Monthly · -1.220,00 €');
  await expect(dialog.getByRole('button', { name: 'Reset' })).toHaveCount(0);
  await dialog.getByLabel('Name').fill('Miete');
  await dialog.getByLabel('Name').press('Enter');
  await expect(dialog).toBeHidden();
  await expect(row(/^Miete/)).toBeFocused();

  await app.restart();
  await row(/^Miete/).click();
  await dialog.getByRole('button', { name: 'Hide from recurring' }).click();
  await expect(row(/^Miete/)).toHaveCount(0);
  await recurring(page).getByRole('button', { name: '1 hidden' }).click();
  const hidden = page.getByRole('dialog', { name: 'Hidden recurring series' });
  await hidden.getByRole('button', { name: 'Unhide Miete' }).click();
  await expect(hidden).toContainText('Nothing hidden.');
  await hidden.getByRole('button', { name: 'Done' }).click();
  await row(/^Miete/).click();
  await dialog.getByRole('button', { name: 'Reset' }).click();
  await expect(row(/^Hausverwaltung Lindenhof/)).toBeVisible();
  await expect(recurring(page).getByRole('button', { name: /hidden/ })).toHaveCount(0);

  await recurring(page).getByRole('button', { name: /^Show all/ }).click();
  await row(/^FitHaus Auental/).click();
  await expect(dialog).toContainText('No occurrence since February 2026');
});

test('an own series is added from a counterparty, changed, deleted and brought back', async ({ app, demoVault }) => {
  const { page } = app;
  expect(demoVault).toBeTruthy();
  const row = (name) => recurring(page).getByRole('button', { name });
  await recurring(page).getByRole('button', { name: '+ Add' }).click();
  const picker = page.getByRole('dialog', { name: 'Add recurring · pick a transaction' });
  await picker.getByRole('searchbox').fill('no such name');
  await expect(picker).toContainText('No matching transactions');
  await picker.getByRole('searchbox').fill('radschlag');
  await picker.getByRole('button', { name: /^Werkstatt Radschlag/ }).click();

  const form = page.getByRole('dialog', { name: 'Add recurring series' });
  await expect(form.getByLabel('Name')).toBeFocused();
  await expect(form).toContainText('-47,80 €');
  await expect(form.getByLabel('Next date')).toHaveValue('19.08.2026');
  await form.getByRole('button', { name: /^Repeats/ }).click();
  await page.getByRole('menuitemradio', { name: 'Yearly' }).click();
  await expect(form.getByLabel('Next date')).toHaveValue('19.07.2027');
  // Only what fits an expense.
  await form.getByRole('button', { name: /^Category/ }).click();
  await expect(page.getByRole('menuitemradio', { name: 'Gehalt' })).toHaveCount(0);
  await page.getByRole('menuitemradio', { name: 'Mobilität' }).click();
  await form.getByLabel('Name').fill(' ');
  await expect(form.getByRole('button', { name: 'Save' })).toBeDisabled();
  await form.getByLabel('Name').fill('Fahrrad-Check');
  await form.getByRole('button', { name: 'Save' }).click();
  await expect(form).toBeHidden();

  const own = row(/^Fahrrad-Check/);
  const more = recurring(page).getByRole('button', { name: /^Show all/ });
  if (await own.count() === 0) await more.click();
  await expect(own).toContainText(/Yearly.*manual.*Mobilität.*next 19\.07\.2027/);
  await own.click();
  const edit = page.getByRole('dialog', { name: 'Edit recurring series' });
  await edit.getByLabel('Next date').fill('01.09.2026');
  await edit.getByRole('button', { name: 'Save' }).click();
  await expect(own).toContainText('next 01.09.2026');

  await own.click();
  await edit.getByRole('button', { name: 'Delete' }).click();
  await expect(own).toHaveCount(0);
  await page.getByRole('button', { name: 'Undo' }).click();
  await expect(own).toContainText('next 01.09.2026');
  await app.restart();
  await more.click();
  await expect(own).toBeVisible();
});

test('the forecast names the expected balance and its range for every month', async ({ app, demoVault }) => {
  const { page } = app;
  expect(demoVault).toBeTruthy();
  const chart = forecast(page).getByRole('group', { name: 'Projected balance by month' });
  const points = chart.getByRole('img');
  // Today, the end of July and the six months after it.
  await expect(points).toHaveCount(8);
  const netWorth = await total(page, 'Net worth').locator('.total-amount').textContent();
  await expect(points.first()).toHaveAccessibleName(`Today: Net worth ${netWorth}`);
  await points.nth(1).hover();
  const tooltip = forecast(page).locator('.chart-tooltip');
  await expect(tooltip).toContainText(/July 2026.*Expected.*Highest.*Lowest/);
  await points.last().focus();
  await expect(tooltip).toContainText('January 2027');
  await page.keyboard.press('Home');
  await expect(tooltip).toContainText('Today');
  await expect(forecast(page)).toContainText(/≈ .* by the end of January 2027 · \+.* from now/);
  await expect(forecast(page).getByText('possible cash shortfall')).toHaveCount(0);
  await forecast(page).getByText('Show as table').click();
  await expect(forecast(page).getByRole('row')).toHaveCount(8);
});

test('a month without income uses the last salary, and a shortfall is announced', async ({ app }) => {
  const { page } = app;
  const months = ['01', '02', '03', '04', '05', '06'];
  await vaultWith(app, 300, [
    ...months.map((month) => [`28.${month}.2026`, 1000, 'Beispiel GmbH', 'Lohn/Gehalt']),
    ...[...months, '07'].map((month) => [`02.${month}.2026`, -1400, 'Hausverwaltung', 'Miete']),
  ]);
  const income = total(page, 'Income');
  await expect(income).toContainText('≈ EST');
  await expect(income).toContainText('≈ 1.000,00 €');
  await expect(income).toContainText('Last salary, none booked yet');
  await expect(total(page, 'Net')).toContainText('≈ -400,00 €');
  await expect(total(page, 'Expense')).not.toContainText('≈');
  await expect(forecast(page)).toContainText('possible cash shortfall');
  await checkBothThemes(page, 'dashboard-expected');
  await forecast(page).scrollIntoViewIfNeeded();
  await checkBothThemes(page, 'dashboard-shortfall');
  await choosePeriod(page, 'June 2026');
  await expect(income).not.toContainText('≈');
});

test('a vault without accounts or transactions says what to do', async ({ app }) => {
  const { page } = app;
  await createVault(app);
  await expect(page.getByText('Add an account to get started.')).toBeVisible();
  const input = { name: 'Giro', bank: 'DKB', account_type: 'GIRO', iban: '', owner_ids: [] };
  await ask(app, 'add_account', { input });
  await app.restart();
  await expect(spending(page)).toContainText('No spending yet.');
  await expect(cashFlow(page)).toContainText('No transactions yet. Import a statement.');
  await expect(recurring(page)).toContainText('No recurring transactions detected yet');
  await expect(forecast(page)).toContainText('Not enough recurring data to forecast yet.');
  await expect(pill(page)).toHaveCount(0);
  await checkBothThemes(page, 'dashboard-empty');
});

/** Resizes the window and waits until every chart is drawn at exactly the width it has. */
async function resize(page, size) {
  await page.setViewportSize(size);
  await expect.poll(() => page.evaluate(() => {
    const content = document.querySelector('.content');
    const charts = [...document.querySelectorAll('.chart')];
    const off = charts.map((chart) => (chart.querySelector('svg')?.getBoundingClientRect().width ?? 0) - chart.clientWidth);
    return { charts: charts.length, off: off.filter((pixels) => Math.abs(pixels) >= 1), overflow: content.scrollWidth - content.clientWidth };
  })).toEqual({ charts: 2, off: [], overflow: 0 });
}

test('it is accessible and looks right in both themes', async ({ app, demoVault }) => {
  const { page } = app;
  expect(demoVault).toBeTruthy();
  await resize(page, { width: 1280, height: 1900 });
  await cashFlow(page).getByRole('button', { name: /^March 2026/ }).hover();
  await checkBothThemes(page, 'dashboard');
  await resize(page, { width: 1720, height: 1300 });
  await checkBothThemes(page, 'dashboard-wide');
  await resize(page, { width: 900, height: 600 });
  await checkBothThemes(page, 'dashboard-small');
  await resize(page, { width: 1280, height: 860 });
  await legend(page).first().click();
  await expect(page.getByRole('dialog').getByRole('listitem').first()).toBeVisible();
  await checkBothThemes(page, 'dashboard-details');
  await page.keyboard.press('Escape');
  await recurring(page).getByRole('button', { name: '+ Add' }).click();
  await expect(page.getByRole('dialog').getByRole('listitem').first()).toBeVisible();
  await checkBothThemes(page, 'dashboard-pick');
  await page.getByRole('dialog').getByRole('listitem').first().getByRole('button').click();
  await checkBothThemes(page, 'dashboard-series');
});

test('it speaks German', async ({ app, demoVault }) => {
  const { page } = app;
  expect(demoVault).toBeTruthy();
  await page.getByRole('button', { name: /Switch language/ }).click();
  await expect(page.getByRole('heading', { name: 'Ausgaben nach Kategorie · Juli 2026' })).toBeVisible();
  await expect(page.getByRole('group', { name: 'Cashflow nach Monaten' }).getByRole('button', { name: /^März 2026: Einnahmen/ })).toHaveCount(1);
  await resize(page, { width: 1280, height: 1900 });
  await checkBothThemes(page, 'dashboard-german');
});

test('20,000 bookings are no problem', async ({ app, largeVault }) => {
  const { page } = app;
  expect(largeVault).toBeTruthy();
  await choosePeriod(page, 'All time');
  await legend(page).first().click();
  const dialog = page.getByRole('dialog');
  await expect(dialog.getByRole('listitem').first()).toBeVisible();
  expect(await dialog.getByRole('listitem').count()).toBeLessThan(40);
});
