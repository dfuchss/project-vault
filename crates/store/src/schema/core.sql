CREATE TABLE vaultMeta (
    id INTEGER NOT NULL PRIMARY KEY,
    schemaVersion INTEGER NOT NULL,
    appVersion TEXT NOT NULL,
    baseCurrency TEXT NOT NULL DEFAULT 'EUR',
    createdAt INTEGER NOT NULL,
    modifiedAt INTEGER NOT NULL
);

CREATE TABLE profile (
    id TEXT NOT NULL PRIMARY KEY,
    name TEXT NOT NULL,
    color TEXT,
    createdAt INTEGER NOT NULL
);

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
    source TEXT NOT NULL,
    createdAt INTEGER NOT NULL
);

CREATE TABLE importBatch (
    id TEXT NOT NULL PRIMARY KEY,
    accountId TEXT NOT NULL,
    kind TEXT NOT NULL,
    sourceName TEXT NOT NULL,
    institution TEXT,
    statementNumber TEXT,
    periodStart INTEGER,
    periodEnd INTEGER,
    valuationDate INTEGER,
    endBalanceCents INTEGER,
    reconciled INTEGER NOT NULL,
    importedAt INTEGER NOT NULL,
    itemCount INTEGER NOT NULL,
    FOREIGN KEY (accountId) REFERENCES account(id) ON DELETE CASCADE
);

CREATE INDEX importBatch_account ON importBatch(accountId);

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
    categorySource TEXT,
    suggestedCategoryId TEXT,
    importBatchId TEXT,
    dedupHash TEXT NOT NULL,
    createdAt INTEGER NOT NULL,
    FOREIGN KEY (accountId) REFERENCES account(id) ON DELETE CASCADE
);

CREATE INDEX txn_account ON txn(accountId);

CREATE UNIQUE INDEX txn_dedup ON txn(accountId, dedupHash);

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
    quoteAt INTEGER,
    FOREIGN KEY (accountId) REFERENCES account(id) ON DELETE CASCADE
);

CREATE INDEX holding_account ON holding(accountId);
