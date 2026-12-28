CREATE TABLE account (
    id TEXT NOT NULL PRIMARY KEY,
    name TEXT NOT NULL,
    type TEXT NOT NULL,
    currency TEXT NOT NULL DEFAULT 'EUR',
    institution TEXT,
    iban TEXT,
    openingBalanceCents INTEGER NOT NULL DEFAULT 0,
    openingDate INTEGER,
    createdAt INTEGER NOT NULL,
    -- Opt-in for live securities prices (DEPOT accounts). Off by default: enabling it is the only
    -- thing that ever lets this app talk to the network. Stored in the vault so the choice travels
    -- with the file rather than living in per-machine UI prefs.
    liveQuotes INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE accountOwner (
    accountId TEXT NOT NULL,
    profileId TEXT NOT NULL,
    share REAL NOT NULL DEFAULT 1.0,
    PRIMARY KEY (accountId, profileId),
    FOREIGN KEY (accountId) REFERENCES account(id) ON DELETE CASCADE,
    FOREIGN KEY (profileId) REFERENCES profile(id) ON DELETE CASCADE
);
CREATE TABLE category (
    id TEXT NOT NULL PRIMARY KEY,
    parentId TEXT,
    name TEXT NOT NULL,
    kind TEXT NOT NULL,
    icon TEXT,
    color TEXT,
    isSystem INTEGER NOT NULL DEFAULT 0,
    enabled INTEGER NOT NULL DEFAULT 1,
    FOREIGN KEY (parentId) REFERENCES category(id) ON DELETE SET NULL
);
CREATE TABLE categoryRule (
    id TEXT NOT NULL PRIMARY KEY,
    keyword TEXT NOT NULL,
    categoryId TEXT NOT NULL,
    priority INTEGER NOT NULL,
    source TEXT NOT NULL,            -- SEED | USER
    createdAt INTEGER NOT NULL
);
CREATE TABLE holding (
    id TEXT NOT NULL PRIMARY KEY,
    accountId TEXT NOT NULL,
    importBatchId TEXT,
    isin TEXT,
    wkn TEXT,
    name TEXT NOT NULL,
    quantity TEXT NOT NULL,
    priceText TEXT,
    marketValueCents INTEGER NOT NULL,
    currency TEXT NOT NULL DEFAULT 'EUR',
    valuationDate INTEGER,
    quoteAt INTEGER,                 -- epoch millis of the live quote behind this row; NULL = statement value
    FOREIGN KEY (accountId) REFERENCES account(id) ON DELETE CASCADE
);
CREATE TABLE importBatch (
    id TEXT NOT NULL PRIMARY KEY,
    accountId TEXT NOT NULL,
    kind TEXT NOT NULL,              -- TRANSACTIONS | DEPOT
    sourceName TEXT NOT NULL,        -- original file name
    institution TEXT,
    statementNumber TEXT,
    periodStart INTEGER,
    periodEnd INTEGER,
    valuationDate INTEGER,           -- depot snapshot date
    endBalanceCents INTEGER,         -- closing balance / total value
    reconciled INTEGER NOT NULL,     -- 1 if the integrity check passed
    importedAt INTEGER NOT NULL,
    itemCount INTEGER NOT NULL,
    FOREIGN KEY (accountId) REFERENCES account(id) ON DELETE CASCADE
);
CREATE TABLE profile (
    id TEXT NOT NULL PRIMARY KEY,
    name TEXT NOT NULL,
    color TEXT,
    createdAt INTEGER NOT NULL
);
CREATE TABLE recurringManual (
    id          TEXT NOT NULL PRIMARY KEY,
    label       TEXT NOT NULL,
    categoryId  TEXT,
    cadence     TEXT NOT NULL,
    amountCents INTEGER NOT NULL,
    nextDate    INTEGER NOT NULL,
    createdAt   INTEGER NOT NULL
);
CREATE TABLE recurringOverride (
    merchantKey TEXT NOT NULL PRIMARY KEY,
    label       TEXT,
    hidden      INTEGER NOT NULL DEFAULT 0,
    createdAt   INTEGER NOT NULL
);
CREATE TABLE ruleSuppression (
    keyword    TEXT NOT NULL,
    categoryId TEXT NOT NULL,
    createdAt  INTEGER NOT NULL,
    PRIMARY KEY (keyword, categoryId)
);
CREATE TABLE txn (
    id TEXT NOT NULL PRIMARY KEY,
    accountId TEXT NOT NULL,
    bookingDate INTEGER NOT NULL,
    valueDate INTEGER,
    amountCents INTEGER NOT NULL,
    currency TEXT NOT NULL DEFAULT 'EUR',
    counterparty TEXT,
    purpose TEXT NOT NULL,
    bookingType TEXT,
    categoryId TEXT,
    categorySource TEXT,            -- MANUAL | USER_RULE | SEED_RULE (how the committed category was set)
    suggestedCategoryId TEXT,       -- a Tier-2 embedding proposal awaiting the user's confirmation
    importBatchId TEXT,
    dedupHash TEXT NOT NULL,
    createdAt INTEGER NOT NULL,
    FOREIGN KEY (accountId) REFERENCES account(id) ON DELETE CASCADE
);
CREATE TABLE vaultMeta (
    id INTEGER NOT NULL PRIMARY KEY,
    schemaVersion INTEGER NOT NULL,
    appVersion TEXT NOT NULL,
    baseCurrency TEXT NOT NULL DEFAULT 'EUR',
    createdAt INTEGER NOT NULL,
    modifiedAt INTEGER NOT NULL
);
CREATE TABLE vaultSetting (
    key   TEXT NOT NULL PRIMARY KEY,
    value TEXT NOT NULL
);
CREATE INDEX holding_account ON holding(accountId);
CREATE INDEX importBatch_account ON importBatch(accountId);
CREATE INDEX txn_account ON txn(accountId);
CREATE UNIQUE INDEX txn_dedup ON txn(accountId, dedupHash);
INSERT INTO account(id, name, type, currency, institution, iban, openingBalanceCents, openingDate, createdAt, liveQuotes) VALUES ('account-giro', 'Gemeinschaftskonto', 'GIRO', 'EUR', 'DKB', 'DE00 0000', 12345, -1, 1010, 0);
INSERT INTO account(id, name, type, currency, institution, iban, openingBalanceCents, openingDate, createdAt, liveQuotes) VALUES ('account-depot', 'Depot', 'DEPOT', 'EUR', 'ING', NULL, 0, NULL, 1011, 1);
INSERT INTO account(id, name, type, currency, institution, iban, openingBalanceCents, openingDate, createdAt, liveQuotes) VALUES ('account-tagesgeld', 'Sparen', 'TAGESGELD', 'EUR', NULL, NULL, 0, NULL, 1012, 0);
INSERT INTO account(id, name, type, currency, institution, iban, openingBalanceCents, openingDate, createdAt, liveQuotes) VALUES ('account-karte', 'Karte', 'KREDITKARTE', 'USD', NULL, NULL, 0, NULL, 1013, 0);
INSERT INTO accountOwner(accountId, profileId, share) VALUES ('account-giro', 'profile-a', 3.333333333333333148e-01);
INSERT INTO accountOwner(accountId, profileId, share) VALUES ('account-giro', 'profile-b', 0.5);
INSERT INTO accountOwner(accountId, profileId, share) VALUES ('account-depot', 'profile-a', 1.0);
INSERT INTO category(id, parentId, name, kind, icon, color, isSystem, enabled) VALUES ('cat-other', NULL, 'Sonstiges', 'EXPENSE', NULL, '#9AA6AD', 1, 1);
INSERT INTO category(id, parentId, name, kind, icon, color, isSystem, enabled) VALUES ('cat-income', NULL, 'Einkünfte', 'INCOME', 'coin', NULL, 1, 1);
INSERT INTO category(id, parentId, name, kind, icon, color, isSystem, enabled) VALUES ('cat-transfer', NULL, 'Umbuchung', 'TRANSFER', NULL, NULL, 1, 1);
INSERT INTO category(id, parentId, name, kind, icon, color, isSystem, enabled) VALUES ('cat-events', 'cat-other', 'Events', 'EXPENSE', NULL, '#C2185B', 0, 0);
INSERT INTO categoryRule(id, keyword, categoryId, priority, source, createdAt) VALUES ('rule-1', 'REWE', 'cat-other', 0, 'SEED', 1020);
INSERT INTO categoryRule(id, keyword, categoryId, priority, source, createdAt) VALUES ('rule-2', 'KINO', 'cat-events', 100, 'USER', 1021);
INSERT INTO categoryRule(id, keyword, categoryId, priority, source, createdAt) VALUES ('rule-3', 'ALDI', 'cat-other', 0, 'SEED', 1022);
INSERT INTO holding(id, accountId, importBatchId, isin, wkn, name, quantity, priceText, marketValueCents, currency, valuationDate, quoteAt) VALUES ('holding-1', 'account-depot', 'batch-depot', 'DE0000000001', '000001', 'ACME', '2.50000', '109,2466 EUR', 63000, 'EUR', 20665, NULL);
INSERT INTO holding(id, accountId, importBatchId, isin, wkn, name, quantity, priceText, marketValueCents, currency, valuationDate, quoteAt) VALUES ('holding-2', 'account-depot', 'batch-depot', NULL, NULL, 'ETF', '10', NULL, 63000, 'EUR', 20665, NULL);
INSERT INTO holding(id, accountId, importBatchId, isin, wkn, name, quantity, priceText, marketValueCents, currency, valuationDate, quoteAt) VALUES ('holding-3', 'account-depot', 'batch-live', 'DE0000000001', NULL, 'ACME', '2.50000', '260.00', 65000, 'EUR', 20674, 1786132583000);
INSERT INTO holding(id, accountId, importBatchId, isin, wkn, name, quantity, priceText, marketValueCents, currency, valuationDate, quoteAt) VALUES ('holding-4', 'account-depot', NULL, NULL, NULL, 'Alt', '1.0', NULL, 1, 'EUR', NULL, NULL);
INSERT INTO importBatch(id, accountId, kind, sourceName, institution, statementNumber, periodStart, periodEnd, valuationDate, endBalanceCents, reconciled, importedAt, itemCount) VALUES ('batch-giro', 'account-giro', 'TRANSACTIONS', 'august.pdf', 'DKB', '8/2026', 20665, 20672, NULL, 3184207, 1, 1030, 3);
INSERT INTO importBatch(id, accountId, kind, sourceName, institution, statementNumber, periodStart, periodEnd, valuationDate, endBalanceCents, reconciled, importedAt, itemCount) VALUES ('batch-depot', 'account-depot', 'DEPOT', 'depot.csv', 'ING', NULL, NULL, NULL, 20665, 126000, 1, 1031, 2);
INSERT INTO importBatch(id, accountId, kind, sourceName, institution, statementNumber, periodStart, periodEnd, valuationDate, endBalanceCents, reconciled, importedAt, itemCount) VALUES ('batch-live', 'account-depot', 'LIVE', 'Börse', NULL, NULL, NULL, NULL, 20674, NULL, 0, 1032, 1);
INSERT INTO profile(id, name, color, createdAt) VALUES ('profile-b', 'Bob', NULL, 1002);
INSERT INTO profile(id, name, color, createdAt) VALUES ('profile-a', 'Älice', '#E45858', 1001);
INSERT INTO profile(id, name, color, createdAt) VALUES ('profile-c', 'Bob', '#4C8BF5', 1003);
INSERT INTO recurringManual(id, label, categoryId, cadence, amountCents, nextDate, createdAt) VALUES ('manual-1', 'Versicherung', 'cat-other', 'YEARLY', -12900, 20674, 1061);
INSERT INTO recurringManual(id, label, categoryId, cadence, amountCents, nextDate, createdAt) VALUES ('manual-2', 'Gym', NULL, 'MONTHLY', -3490, 20672, 1060);
INSERT INTO recurringManual(id, label, categoryId, cadence, amountCents, nextDate, createdAt) VALUES ('manual-3', 'Bonus', 'cat-income', 'QUARTERLY', 5000, 20665, 1061);
INSERT INTO recurringOverride(merchantKey, label, hidden, createdAt) VALUES ('SATURN', 'Apple Care', 0, 1050);
INSERT INTO recurringOverride(merchantKey, label, hidden, createdAt) VALUES ('KARTE', NULL, 1, 1051);
INSERT INTO ruleSuppression(keyword, categoryId, createdAt) VALUES ('MÜLLER', 'cat-gone', 1023);
INSERT INTO txn(id, accountId, bookingDate, valueDate, amountCents, currency, counterparty, purpose, bookingType, categoryId, categorySource, suggestedCategoryId, importBatchId, dedupHash, createdAt) VALUES ('txn-1', 'account-giro', 20672, 20671, -3145, 'EUR', 'O''Brien "Pub"', 'Zeile 1
Zeile 2; ß€😀', 'Kartenzahlung', 'cat-other', 'MANUAL', NULL, 'batch-giro', 'hash-1', 1040);
INSERT INTO txn(id, accountId, bookingDate, valueDate, amountCents, currency, counterparty, purpose, bookingType, categoryId, categorySource, suggestedCategoryId, importBatchId, dedupHash, createdAt) VALUES ('txn-3', 'account-giro', 20674, NULL, 250000, 'EUR', NULL, '', NULL, 'cat-income', 'SEED_RULE', NULL, 'batch-giro', 'hash-3', 1042);
INSERT INTO txn(id, accountId, bookingDate, valueDate, amountCents, currency, counterparty, purpose, bookingType, categoryId, categorySource, suggestedCategoryId, importBatchId, dedupHash, createdAt) VALUES ('txn-2', 'account-giro', 20674, NULL, 0, 'EUR', NULL, '-- no comment', NULL, NULL, NULL, 'cat-events', NULL, 'hash-2', 1041);
INSERT INTO txn(id, accountId, bookingDate, valueDate, amountCents, currency, counterparty, purpose, bookingType, categoryId, categorySource, suggestedCategoryId, importBatchId, dedupHash, createdAt) VALUES ('txn-4', 'account-karte', -1, NULL, -9223372036854775808, 'USD', NULL, 'Limit', NULL, 'cat-other', 'USER_RULE', NULL, NULL, 'hash-1', 1043);
INSERT INTO vaultMeta(id, schemaVersion, appVersion, baseCurrency, createdAt, modifiedAt) VALUES (1, 1, '0.1.0', 'EUR', 1000, 1000);
INSERT INTO vaultSetting(key, value) VALUES ('classification.embedding.threshold', '0.51');
INSERT INTO vaultSetting(key, value) VALUES ('empty', '');
