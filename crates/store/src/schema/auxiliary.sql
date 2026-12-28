-- Tables that vaults of older app versions lack; run on every open.
CREATE TABLE IF NOT EXISTS recurringOverride (
    merchantKey TEXT NOT NULL PRIMARY KEY,
    label       TEXT,
    hidden      INTEGER NOT NULL DEFAULT 0,
    createdAt   INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS recurringManual (
    id          TEXT NOT NULL PRIMARY KEY,
    label       TEXT NOT NULL,
    categoryId  TEXT,
    cadence     TEXT NOT NULL,
    amountCents INTEGER NOT NULL,
    nextDate    INTEGER NOT NULL,
    createdAt   INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS vaultSetting (
    key   TEXT NOT NULL PRIMARY KEY,
    value TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS ruleSuppression (
    keyword    TEXT NOT NULL,
    categoryId TEXT NOT NULL,
    createdAt  INTEGER NOT NULL,
    PRIMARY KEY (keyword, categoryId)
);
