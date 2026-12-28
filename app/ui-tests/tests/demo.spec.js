// The demo vault the other tests and the screenshots use, and the commands on it.
import { test, expect } from '../support/fixtures.js';

/** The answer of a command, which must succeed. */
async function ask(app, cmd, args) {
  const answer = await app.bridge.call('main', cmd, args);
  expect(answer, cmd).not.toHaveProperty('error');
  return answer.ok;
}

test('the demo vault has what the screens show', async ({ app, demoVault }) => {
  expect(demoVault).toContain('demo.pvault');
  const overview = await ask(app, 'overview');
  expect(overview.profiles.map((profile) => profile.name)).toEqual(['Anna', 'Ben']);
  expect(overview.accounts.map((account) => account.name)).toEqual(['Depot', 'Girokonto', 'Kreditkarte', 'Tagesgeld']);

  const inbox = await ask(app, 'review_inbox');
  expect(inbox.length).toBeGreaterThan(3);
  expect(inbox.filter((row) => row.suggested_category_id).length).toBeGreaterThan(0);
  expect(inbox.filter((row) => !row.suggested_category_id).length).toBeGreaterThan(0);

  const dashboard = await ask(app, 'dashboard');
  const series = Object.fromEntries(dashboard.recurring.map((entry) => [entry.label, entry]));
  expect(series['Hausverwaltung Lindenhof'].amount_change).toMatchObject({ previous_cents: -115000, current_cents: -122000 });
  expect(series['FitHaus Auental'].is_active).toBe(false);
  expect(series['Hausratversicherung'].origin).toHaveProperty('Manual');
  expect(series['Nordwerk Software GmbH'].is_active).toBe(true);

  const depot = await ask(app, 'account_view', { accountId: overview.accounts[0].id });
  expect(depot.depot.snapshots).toHaveLength(5);

  const rules = await ask(app, 'rules_view');
  expect(rules.rules.some((rule) => rule.keyword.toUpperCase() === 'SONNENKORN')).toBe(true);
});

test('live prices come from the stub, and only for an account that allows them', async ({ app, demoVault }) => {
  expect(demoVault).toBeTruthy();
  const [depot] = (await ask(app, 'overview')).accounts;
  expect(await ask(app, 'refresh_quotes', { accountId: depot.id })).toBe('Unavailable');
  await ask(app, 'set_live_quotes', { accountId: depot.id, enabled: true });
  const refreshed = await ask(app, 'refresh_quotes', { accountId: depot.id });
  expect(refreshed.Refreshed).toMatchObject({ repriced: 2, carried: 1 });
});

test('a long command reports its progress to the window', async ({ app, demoVault }) => {
  expect(demoVault).toBeTruthy();
  const { accounts } = await ask(app, 'overview');
  const giro = accounts.find((account) => account.name === 'Girokonto');
  const events = [];
  app.bridge.onEvent(({ event, payload }) => events.push([event, payload]));
  const review = await ask(app, 'review_import', { accountId: giro.id, paths: [app.path('missing.csv')] });
  expect(review.failures).toHaveLength(1);
  await expect.poll(() => events).toContainEqual(['progress', { stage: 'ReadingFiles', done: 0, total: 1 }]);
});
