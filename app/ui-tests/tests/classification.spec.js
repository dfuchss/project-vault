// The classification screen: rules, models, explanations, re-runs and categories.
import { test, expect } from '../support/fixtures.js';
import { checkBothThemes, createVault } from '../support/ui.js';

/** Opens the screen on the tab `name`. */
async function openTab(page, name) {
  await page.getByRole('navigation').getByRole('button', { name: 'Classification' }).click();
  await chooseTab(page, name);
}

async function chooseTab(page, name) {
  await page.getByRole('radio', { name, exact: true }).check({ force: true });
}

const ruleList = (page) => page.getByRole('list', { name: 'Rules' });

/** The row of the rule with this keyword, after searching for it. */
async function findRule(page, keyword) {
  await page.getByRole('searchbox').fill(keyword);
  const edit = page.getByRole('button', { name: `Edit ${keyword}`, exact: true });
  const row = ruleList(page).getByRole('listitem').filter({ has: edit });
  await expect(row).toHaveCount(1);
  return row;
}

async function pickCategory(page, scope, name) {
  await scope.getByRole('button', { name: /^Category/ }).click();
  await page.getByRole('menuitemradio', { name, exact: true }).click();
}

/** The household's file is open again after a restart. */
async function reopen(app, tab) {
  await app.restart();
  await openTab(app.page, tab);
}

test('rules are listed with their matches and narrowed down', async ({ app, demoVault }) => {
  expect(demoVault).toBeTruthy();
  const { page } = app;
  await openTab(page, 'Rules');
  const rewe = await findRule(page, 'REWE');
  await expect(rewe).toContainText('Lebensmittel');
  await expect(rewe).toContainText('Built-in');
  await expect(rewe).toContainText('Matches 36');
  // The learned rule, found by its source.
  await page.getByRole('searchbox').fill('learned');
  await expect(page.getByRole('heading', { name: /^Keyword rules \(1 of \d+\)$/ })).toBeVisible();
  await expect(ruleList(page)).toContainText('100');
  await page.getByRole('searchbox').fill('no such rule');
  await expect(page.getByText('No rules match the filter.')).toBeVisible();

  await page.getByRole('searchbox').fill('');
  await pickCategory(page, page.locator('.rule-filters'), 'Tanken');
  await expect(ruleList(page)).toContainText('ARAL');
  await expect(ruleList(page)).not.toContainText('REWE');
  // Nothing is fetched again for another tab and back.
  const calls = app.bridge.callsOf('rules_view').length;
  await chooseTab(page, 'Models');
  await chooseTab(page, 'Rules');
  await expect(ruleList(page)).toContainText('ARAL');
  expect(app.bridge.callsOf('rules_view')).toHaveLength(calls);
});

test('a rule is added, tested and deleted', async ({ app, demoVault }) => {
  expect(demoVault).toBeTruthy();
  const { page } = app;
  await openTab(page, 'Rules');
  await page.getByRole('button', { name: 'Add rule' }).click();
  const dialog = page.getByRole('dialog', { name: 'New rule' });
  const add = dialog.getByRole('button', { name: 'Add' });
  await expect(add).toBeDisabled();
  await dialog.getByLabel('Keyword').fill('H');
  await expect(dialog.getByText('At least two characters')).toBeVisible();
  await dialog.getByLabel('Keyword').fill('Hofladen');
  await pickCategory(page, dialog, 'Lebensmittel');
  await dialog.getByLabel('Priority').fill('x');
  await expect(dialog.getByText('Not a whole number')).toBeVisible();
  await expect(add).toBeDisabled();
  await dialog.getByLabel('Priority').fill('50');
  await dialog.getByLabel('Priority').press('Enter');
  await expect(dialog).toBeHidden();
  await expect(await findRule(page, 'Hofladen')).toContainText('Matches 3');

  const sample = page.getByLabel('Counterparty / purpose');
  await sample.fill('HOFLADEN bei REWE');
  await expect(page.getByText('Winning rule: "Hofladen" (Learned)')).toBeVisible();
  await sample.fill('Unbekannt');
  await expect(page.getByText(/^No rule matches/)).toBeVisible();

  await page.getByRole('button', { name: 'Delete Hofladen' }).click();
  const question = page.getByRole('dialog', { name: 'Delete this rule?' });
  await expect(question).toContainText('"Hofladen" → Lebensmittel will no longer classify anything.');
  await expect(question).not.toContainText('built-in keyword');
  await question.getByRole('button', { name: 'Delete' }).click();
  await expect(page.getByText('No rules match the filter.')).toBeVisible();
});

test('a built-in rule is taken over by an edit, removed and restored', async ({ app, demoVault }) => {
  expect(demoVault).toBeTruthy();
  const { page } = app;
  await openTab(page, 'Rules');
  await (await findRule(page, 'EDEKA')).click();
  const dialog = page.getByRole('dialog', { name: 'Edit rule' });
  await expect(dialog).toContainText('Editing a built-in rule makes it yours');
  await dialog.getByLabel('Keyword').fill('EDEKA SOMMERFELD');
  await dialog.getByRole('button', { name: 'Save' }).click();
  await expect(await findRule(page, 'EDEKA SOMMERFELD')).toContainText('Learned');

  await findRule(page, 'LIDL');
  await page.getByRole('button', { name: 'Delete LIDL' }).click();
  const question = page.getByRole('dialog', { name: 'Delete this rule?' });
  await expect(question).toContainText('It stays removed');
  await question.getByRole('button', { name: 'Delete' }).click();
  await expect(page.getByRole('heading', { name: 'Removed built-in keywords (2)' })).toBeVisible();

  await reopen(app, 'Rules');
  await page.getByRole('button', { name: 'Restore LIDL' }).click();
  await expect(page.getByRole('heading', { name: 'Removed built-in keywords (1)' })).toBeVisible();
  await expect(await findRule(page, 'LIDL')).toContainText('Built-in');
});

test('the models are switched and tuned per vault', async ({ app, demoVault }) => {
  expect(demoVault).toBeTruthy();
  const { page } = app;
  await openTab(page, 'Models');
  const reset = page.getByRole('button', { name: 'Reset to defaults' });
  await expect(reset).toBeDisabled();
  const slider = page.getByRole('slider', { name: 'Minimum confidence' });
  await expect(slider).toHaveAttribute('aria-valuetext', '0,65');
  await slider.focus();
  await slider.press('ArrowRight');
  await expect(slider).toHaveAttribute('aria-valuetext', '0,66');
  const statistical = page.getByRole('switch', { name: /^Statistical/ });
  await statistical.uncheck({ force: true });
  await expect(slider).toBeDisabled();
  await app.bridge.settled();

  await reopen(app, 'Models');
  await expect(statistical).not.toBeChecked();
  await expect(slider).toHaveAttribute('aria-valuetext', '0,66');
  await reset.click();
  await expect(statistical).toBeChecked();
  await expect(slider).toHaveAttribute('aria-valuetext', '0,65');
  await expect(reset).toBeDisabled();
});

test('a build without the embedding model says so', async ({ app, demoVault }) => {
  expect(demoVault).toBeTruthy();
  const { page } = app;
  await openTab(page, 'Models');
  const embedding = page.getByRole('switch', { name: /^Semantic/ });
  await expect(page.getByText('Checking…')).toBeHidden({ timeout: 60_000 });
  // What the backend tells once it knows.
  await page.evaluate(() => window.__vaultEmit('embedder-status', { available: false }));
  await expect(page.getByText('Not provisioned')).toBeVisible();
  await expect(page.getByText(/^No embedding model is bundled/)).toBeVisible();
  await expect(embedding).toBeDisabled();
  await expect(embedding).not.toBeChecked();
  await page.getByRole('switch', { name: /^Statistical/ }).uncheck({ force: true });
  await expect(page.getByText(/^Both suggesters are off/)).toBeHidden();
  await page.evaluate(() => window.__vaultEmit('embedder-status', { available: true }));
  await embedding.uncheck({ force: true });
  await expect(page.getByText(/^Both suggesters are off/)).toBeVisible();
});

test('a transaction is explained', async ({ app, demoVault }) => {
  expect(demoVault).toBeTruthy();
  const { page } = app;
  test.setTimeout(180_000);
  await openTab(page, 'Explain');
  await expect(page.getByText(/^Pick a transaction to see/)).toBeVisible();
  await page.getByRole('searchbox').fill('rewe');
  await page.getByRole('button', { name: /^REWE Markt Auental/ }).first().click();
  const result = page.locator('.explain-outcome');
  await expect(result).toContainText('Lebensmittel', { timeout: 120_000 });
  await expect(result).toContainText('Committed by a rule (built-in rule)');
  await expect(page.getByText('“REWE” wins and sets the category.')).toBeVisible();
  await expect(page.getByText(/^A rule already committed a category/)).toBeVisible();
  await expect(page.locator('.explain-table.rules tbody tr').first()).toContainText('wins');

  // The savings account decides by its type.
  await page.getByRole('searchbox').fill('uebertrag');
  await page.getByRole('button', { name: /400,00.*Tagesgeld/ }).first().click();
  await expect(page.getByText(/^This is a Tagesgeld account/)).toBeVisible({ timeout: 60_000 });
});

test('free text is explained with the sign of its amount', async ({ app, demoVault }) => {
  expect(demoVault).toBeTruthy();
  const { page } = app;
  test.setTimeout(180_000);
  await openTab(page, 'Explain');
  await chooseTab(page, 'Free text');
  await page.getByLabel('Counterparty / purpose').fill('AMAZON Gutschrift');
  const rules = page.locator('.explain-table.rules');
  await expect(rules.getByRole('row', { name: /AMAZON/ })).toContainText('wins', { timeout: 120_000 });
  await page.getByLabel('Amount (€)').fill('25,00');
  await expect(rules.getByRole('row', { name: /AMAZON/ })).toContainText('wrong sign', { timeout: 60_000 });

  await page.getByLabel('Amount (€)').fill('-25,00');
  await page.getByLabel('Counterparty / purpose').fill('Kaufpark Lebensmittel Auental Qwertz');
  await expect(page.getByText(/^No rule's keyword occurs/)).toBeVisible({ timeout: 60_000 });
  const words = page.locator('details', { hasText: '3 · Tier 2' });
  await words.locator('summary').click();
  await expect(words.getByRole('row', { name: /lebensmittel/i }).first()).toBeVisible();
  await expect(words.getByText(/the model has never seen \(\d+\): .*qwertz/i)).toBeVisible();
  // The details stay open for the next text.
  await page.getByLabel('Counterparty / purpose').fill('Lebensmittel Auental');
  await expect(page.locator('.explain-asked')).toContainText('Lebensmittel Auental', { timeout: 60_000 });
  await expect(words.getByText('Token evidence')).toBeVisible();

  await page.getByLabel('Counterparty / purpose').fill('');
  await expect(page.getByText(/^Type a counterparty or purpose, and set/)).toBeVisible();
});

test('the rules are applied again', async ({ app, demoVault }) => {
  expect(demoVault).toBeTruthy();
  const { page } = app;
  test.setTimeout(180_000);
  await openTab(page, 'Rules');
  await findRule(page, 'REWE');
  await page.getByRole('button', { name: 'Delete REWE' }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Delete' }).click();
  await expect(page.getByText('No rules match the filter.')).toBeVisible();

  await chooseTab(page, 'Actions');
  const scope = (title) => page.locator('.scope', { hasText: title });
  const reach = scope('Uncategorized only').locator('.scope-reach');
  await expect(reach).toHaveText(/^affects \d+ transaction/);
  const before = Number((await reach.textContent()).match(/\d+/)[0]);
  await scope('Re-apply rules').getByRole('button', { name: /^Run/ }).click();
  const question = page.getByRole('dialog', { name: 'Re-run classification?' });
  await expect(question).toContainText("This can't be undone automatically.");
  await question.getByRole('button', { name: 'Cancel' }).click();
  expect(app.bridge.callsOf('rerun_classification')).toHaveLength(0);
  await scope('Re-apply rules').getByRole('button', { name: /^Run/ }).click();
  await question.getByRole('button', { name: 'Run' }).click();
  await expect(page.locator('.run-result')).toContainText(/Categories reset: \d+/, { timeout: 120_000 });
  // The 36 purchases there have no rule any more.
  await expect(reach).toHaveText(new RegExp(`^affects ${before + 36} transaction`));
  // The result is still there after a look at another screen.
  await page.getByRole('navigation').getByRole('button', { name: 'Overview' }).click();
  await openTab(page, 'Actions');
  await expect(page.locator('.run-result')).toBeVisible();
});

test('categories are added, changed, disabled and deleted', async ({ app, demoVault }) => {
  expect(demoVault).toBeTruthy();
  const { page } = app;
  await openTab(page, 'Categories');
  await page.getByRole('button', { name: 'New category' }).click();
  const added = page.getByRole('dialog', { name: 'New category' });
  await expect(added.getByRole('button', { name: 'Add' })).toBeDisabled();
  await added.getByLabel('Name').fill('Haustier');
  await added.getByLabel('Keywords (optional)').fill('Futterhaus, Tierarzt, x');
  await added.getByRole('radio', { name: 'Violet' }).check({ force: true });
  await added.getByRole('button', { name: 'Add' }).click();
  const row = page.locator('.managed-category', { hasText: 'Haustier' });
  await expect(row).toContainText('0 transactions');

  await page.getByRole('button', { name: 'Edit Haustier' }).click();
  const edited = page.getByRole('dialog', { name: 'Edit category' });
  await expect(edited.getByLabel('Keywords')).toHaveValue('Futterhaus, Tierarzt');
  await expect(edited.getByRole('radio', { name: 'Violet' })).toBeChecked();
  await edited.getByLabel('Name').fill('Haustiere');
  await edited.getByLabel('Name').press('Enter');
  await expect(page.getByRole('button', { name: 'Edit Haustiere' })).toBeVisible();
  // Its keywords are rules like any other.
  await chooseTab(page, 'Rules');
  await expect(await findRule(page, 'Tierarzt')).toContainText('Haustiere');

  await reopen(app, 'Categories');
  await page.getByRole('button', { name: 'Delete Haustiere' }).click();
  const question = page.getByRole('dialog', { name: 'Delete category “Haustiere”?' });
  await expect(question).toContainText('its learned rules are removed');
  await question.getByRole('button', { name: 'Delete' }).click();
  await expect(row).toHaveCount(0);
});

test('disabling a category in use asks first', async ({ app, demoVault }) => {
  expect(demoVault).toBeTruthy();
  const { page } = app;
  await openTab(page, 'Categories');
  const row = page.locator('.managed-category', { hasText: 'Tanken' });
  await row.getByRole('button', { name: /^Disable/ }).click();
  const question = page.getByRole('dialog', { name: 'Disable “Tanken”?' });
  await expect(question).toContainText('will be reassigned to Sonstiges');
  await question.getByRole('button', { name: 'Disable' }).click();
  await expect(row).toContainText('Disabled');
  await expect(row).toContainText('0 transactions');
  await row.getByRole('button', { name: /^Enable/ }).click();
  await expect(row).not.toContainText('Disabled');
  // The protected ones offer nothing.
  await expect(page.locator('.managed-category', { hasText: 'Sonstiges' }).getByRole('button')).toHaveCount(0);
});

test('an empty vault', async ({ app }) => {
  const { page } = app;
  await createVault(app);
  await openTab(page, 'Rules');
  await expect(await findRule(page, 'REWE')).toContainText('Matches 0');
  await chooseTab(page, 'Explain');
  await expect(page.getByText(/^No transactions yet/)).toBeVisible();
  await chooseTab(page, 'Actions');
  await expect(page.getByText(/^No accounts yet —/)).toBeVisible();
});

test('20,000 transactions', async ({ app, largeVault }) => {
  expect(largeVault).toBeTruthy();
  const { page } = app;
  await openTab(page, 'Rules');
  // The rules are there before the matches are counted.
  await expect(ruleList(page).getByRole('listitem').first()).toBeVisible();
  await expect(await findRule(page, 'REWE')).toContainText(/Matches 1\.\d{3}/, { timeout: 60_000 });
  await chooseTab(page, 'Explain');
  await page.getByRole('searchbox').fill('giro 14999');
  await expect(page.locator('.pick-row')).toHaveCount(1, { timeout: 60_000 });
});

test('the screens look right in both themes', async ({ app, demoVault }) => {
  expect(demoVault).toBeTruthy();
  const { page } = app;
  test.setTimeout(240_000);
  await openTab(page, 'Rules');
  await findRule(page, 'NETTO');
  await page.getByRole('button', { name: 'Delete NETTO', exact: true }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Delete' }).click();
  await page.getByRole('searchbox').fill('');
  await page.getByLabel('Counterparty / purpose').fill('REWE SAGT DANKE 12345');
  await expect(page.getByText(/^Winning rule/)).toBeVisible();
  await expect(ruleList(page).locator('.rule-matches').first()).toHaveText(/^Matches \d/);
  await checkBothThemes(page, 'classification-rules');
  await findRule(page, 'EDEKA');
  await page.getByRole('button', { name: 'Edit EDEKA' }).click();
  await checkBothThemes(page, 'classification-rule-dialog');
  await page.keyboard.press('Escape');

  await chooseTab(page, 'Models');
  await expect(page.getByText('Checking…')).toBeHidden({ timeout: 60_000 });
  await checkBothThemes(page, 'classification-models');
  await chooseTab(page, 'Actions');
  await expect(page.locator('.scope-reach').first()).toHaveText(/^affects/);
  await checkBothThemes(page, 'classification-actions');
  await chooseTab(page, 'Categories');
  await expect(page.locator('.managed-category').first()).toBeVisible();
  await checkBothThemes(page, 'classification-categories');
  await page.getByRole('button', { name: 'New category' }).click();
  await checkBothThemes(page, 'classification-category-dialog');
  await page.keyboard.press('Escape');

  await chooseTab(page, 'Explain');
  await page.getByRole('searchbox').fill('auental');
  await page.getByRole('button', { name: /^REWE Markt Auental/ }).first().click();
  await expect(page.locator('.explain-outcome')).toBeVisible({ timeout: 120_000 });
  await checkBothThemes(page, 'classification-explain');
  // From the last one: an opened step no longer matches, which moves the ones behind it up.
  for (const summary of (await page.locator('.explain-step:not([open]) summary').all()).reverse()) await summary.click();
  await page.locator('.explain-answer').evaluate((answer) => answer.scrollTo(0, 600));
  await checkBothThemes(page, 'classification-explain-details');

  // The smallest window, in German.
  await page.setViewportSize({ width: 900, height: 600 });
  await page.getByRole('button', { name: /^Switch language/ }).click();
  await checkBothThemes(page, 'classification-explain-small');
  for (const [tab, name] of [['Regeln', 'rules'], ['Modelle', 'models'], ['Kategorien', 'categories']]) {
    await chooseTab(page, tab);
    await expect(page.locator('.classification').getByText('Lade…')).toHaveCount(0);
    await checkBothThemes(page, `classification-${name}-small`);
  }
});
