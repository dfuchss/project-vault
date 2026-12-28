package org.fuchss.projectvault.data

import org.fuchss.projectvault.model.AccountType
import org.fuchss.projectvault.model.CategoryKind
import java.io.File
import java.time.LocalDate

/**
 * A vault with invented rows in every table and with fixed ids and timestamps. The Rust port expects
 * exactly these rows (`crates/store/tests/store/kotlin_vault.rs`).
 */
object SyntheticVault {
    private val JULY_31 = LocalDate.of(2026, 7, 31).toEpochDay()
    private val AUGUST_7 = LocalDate.of(2026, 8, 7).toEpochDay()
    private val AUGUST_9 = LocalDate.of(2026, 8, 9).toEpochDay()

    fun write(file: File) = VaultManager.create(file, baseCurrency = "EUR", now = 1_000L).use { vault ->
        accounts(vault)
        categories(vault)
        batches(vault)
        transactions(vault)
        holdings(vault)
        recurringAndSettings(vault)
    }

    private fun accounts(vault: Vault) = with(vault.database) {
        profileQueries.insertProfile("profile-b", "Bob", null, 1_002L)
        profileQueries.insertProfile("profile-a", "Älice", "#E45858", 1_001L)
        profileQueries.insertProfile("profile-c", "Bob", "#4C8BF5", 1_003L)
        accountQueries.insertAccount(
            "account-giro", "Gemeinschaftskonto", AccountType.GIRO, "EUR", "DKB", "DE00 0000", 12_345L, -1L, 1_010L,
        )
        accountQueries.insertAccount("account-depot", "Depot", AccountType.DEPOT, "EUR", "ING", null, 0L, null, 1_011L)
        accountQueries.insertAccount("account-tagesgeld", "Sparen", AccountType.TAGESGELD, "EUR", null, null, 0L, null, 1_012L)
        accountQueries.insertAccount("account-karte", "Karte", AccountType.KREDITKARTE, "USD", null, null, 0L, null, 1_013L)
        accountQueries.setLiveQuotes(1L, "account-depot")
        accountOwnerQueries.insertOwner("account-giro", "profile-a", 1.0 / 3)
        accountOwnerQueries.insertOwner("account-giro", "profile-b", 0.5)
        accountOwnerQueries.insertOwner("account-depot", "profile-a", 1.0)
    }

    private fun categories(vault: Vault) = with(vault.database) {
        categoryQueries.insertCategory("cat-other", null, "Sonstiges", CategoryKind.EXPENSE, null, "#9AA6AD", 1L)
        categoryQueries.insertCategory("cat-income", null, "Einkünfte", CategoryKind.INCOME, "coin", null, 1L)
        categoryQueries.insertCategory("cat-transfer", null, "Umbuchung", CategoryKind.TRANSFER, null, null, 1L)
        categoryQueries.insertCategory("cat-events", "cat-other", "Events", CategoryKind.EXPENSE, null, "#C2185B", 0L)
        categoryQueries.setCategoryEnabled(0L, "cat-events")
        categoryRuleQueries.insertRule("rule-1", "REWE", "cat-other", 0L, "SEED", 1_020L)
        categoryRuleQueries.insertRule("rule-2", "KINO", "cat-events", 100L, "USER", 1_021L)
        categoryRuleQueries.insertRule("rule-3", "ALDI", "cat-other", 0L, "SEED", 1_022L)
        ruleSuppressionQueries.insertSuppression("MÜLLER", "cat-gone", 1_023L)
    }

    private fun batches(vault: Vault) = with(vault.database.importBatchQueries) {
        insertBatch(
            "batch-giro", "account-giro", "TRANSACTIONS", "august.pdf", "DKB", "8/2026",
            JULY_31, AUGUST_7, null, 3_184_207L, 1L, 1_030L, 3L,
        )
        insertBatch("batch-depot", "account-depot", "DEPOT", "depot.csv", "ING", null, null, null, JULY_31, 126_000L, 1L, 1_031L, 2L)
        insertBatch("batch-live", "account-depot", "LIVE", "Börse", null, null, null, null, AUGUST_9, null, 0L, 1_032L, 1L)
    }

    private fun transactions(vault: Vault) = with(vault.database.txnQueries) {
        insertTxn(
            "txn-1", "account-giro", AUGUST_7, AUGUST_7 - 1, -3_145L, "EUR", "O'Brien \"Pub\"", "Zeile 1\nZeile 2; ß€😀",
            "Kartenzahlung", "cat-other", "MANUAL", null, "batch-giro", "hash-1", 1_040L,
        )
        insertTxn(
            "txn-3", "account-giro", AUGUST_9, null, 250_000L, "EUR", null, "",
            null, "cat-income", "SEED_RULE", null, "batch-giro", "hash-3", 1_042L,
        )
        insertTxn(
            "txn-2", "account-giro", AUGUST_9, null, 0L, "EUR", null, "-- no comment",
            null, null, null, "cat-events", null, "hash-2", 1_041L,
        )
        insertTxn(
            "txn-4", "account-karte", -1L, null, Long.MIN_VALUE, "USD", null, "Limit",
            null, "cat-other", "USER_RULE", null, null, "hash-1", 1_043L,
        )
    }

    private fun holdings(vault: Vault) = with(vault.database.holdingQueries) {
        insertHolding(
            "holding-1", "account-depot", "batch-depot", "DE0000000001", "000001", "ACME", "2.50000", "109,2466 EUR",
            63_000L, "EUR", JULY_31, null,
        )
        insertHolding("holding-2", "account-depot", "batch-depot", null, null, "ETF", "10", null, 63_000L, "EUR", JULY_31, null)
        insertHolding(
            "holding-3", "account-depot", "batch-live", "DE0000000001", null, "ACME", "2.50000", "260.00",
            65_000L, "EUR", AUGUST_9, 1_786_132_583_000L,
        )
        insertHolding("holding-4", "account-depot", null, null, null, "Alt", "1.0", null, 1L, "EUR", null, null)
    }

    private fun recurringAndSettings(vault: Vault) = with(vault.database) {
        recurringOverrideQueries.upsertOverride("SATURN", "Apple Care", 0L, 1_050L)
        recurringOverrideQueries.upsertOverride("KARTE", null, 1L, 1_051L)
        recurringManualQueries.insertManual("manual-1", "Versicherung", "cat-other", "YEARLY", -12_900L, AUGUST_9, 1_061L)
        recurringManualQueries.insertManual("manual-2", "Gym", null, "MONTHLY", -3_490L, AUGUST_7, 1_060L)
        recurringManualQueries.insertManual("manual-3", "Bonus", "cat-income", "QUARTERLY", 5_000L, JULY_31, 1_061L)
        vaultSettingQueries.upsertSetting("classification.embedding.threshold", "0.51")
        vaultSettingQueries.upsertSetting("empty", "")
    }
}
