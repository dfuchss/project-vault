package org.fuchss.projectvault.data

import org.fuchss.projectvault.model.AccountType
import org.fuchss.projectvault.model.CategoryKind
import org.junit.Assume.assumeTrue
import java.io.File
import java.time.LocalDate
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull

/**
 * Exchanges real vault files with the Rust port through the folder `VAULT_EXCHANGE_DIR`; the other
 * half is `crates/store/tests/store/exchange.rs`, which also says how to run both.
 */
class VaultExchangeTest {

    private fun exchangeFile(name: String): File {
        val folder = System.getenv("VAULT_EXCHANGE_DIR")
        assumeTrue("set VAULT_EXCHANGE_DIR to exchange vaults", folder != null)
        return File(folder, name)
    }

    @Test
    fun `write a vault for Rust`() = SyntheticVault.write(exchangeFile("kotlin.pvault"))

    @Test
    fun `read the vault written by Rust`() {
        VaultManager.open(exchangeFile("rust.pvault")).use { vault ->
            val repo = VaultRepository(vault)
            val meta = vault.database.vaultMetaQueries.selectMeta().executeAsOne()
            assertEquals(listOf("1", "EUR"), listOf(meta.schemaVersion.toString(), meta.baseCurrency))
            assertEquals(listOf("Alice" to "#E45858", "Bob" to null), repo.profiles().map { it.name to it.color })
            readAccounts(vault, repo)
            readCategories(repo)
            readTransactions(repo)
            readDepot(repo)
            readRecurringAndSettings(repo)
            // The Kotlin app can also go on writing to it.
            repo.addProfile("Carol")
            assertEquals(3, repo.profiles().size)
        }
    }

    private fun readAccounts(vault: Vault, repo: VaultRepository) {
        val (depot, giro) = repo.accounts()
        assertEquals(listOf("Depot", "ING", null, "EUR"), listOf(depot.name, depot.institution, depot.iban, depot.currency))
        assertEquals(listOf(AccountType.DEPOT, AccountType.GIRO), listOf(depot.type, giro.type))
        assertEquals(listOf(1L, 0L), listOf(depot.liveQuotes, giro.liveQuotes))
        assertEquals(listOf("DE00 0000", 0L, null), listOf(giro.iban, giro.openingBalanceCents, giro.openingDate))
        assertEquals(listOf("Alice", "Bob"), repo.profilesForAccount(giro.id).map { it.name })
        val owners = vault.database.accountOwnerQueries.selectOwnersForAccount(giro.id).executeAsList()
        assertEquals(listOf(0.5, 0.5), owners.map { it.share })
    }

    private fun readCategories(repo: VaultRepository) {
        val (events, other) = repo.categories()
        assertEquals(listOf("Events", CategoryKind.EXPENSE, "#C2185B", 0L, 0L), events.run { listOf(name, kind, color, isSystem, enabled) })
        assertEquals(listOf("Sonstiges", CategoryKind.EXPENSE, null, 1L, 1L), other.run { listOf(name, kind, color, isSystem, enabled) })
        assertEquals(
            listOf(listOf("KINO", events.id, 100L, "USER"), listOf("REWE", "cat-other", 0L, "SEED")),
            repo.categoryRules().map { listOf(it.keyword, it.categoryId, it.priority, it.source) },
        )
        assertEquals(setOf("MÜLLER" to "cat-other"), repo.suppressedRules())
    }

    private fun readTransactions(repo: VaultRepository) {
        val giro = repo.accounts().single { it.type == AccountType.GIRO }
        val batch = repo.batches(giro.id).single()
        assertEquals(listOf("TRANSACTIONS", "august.pdf", "DKB", "8/2026"), batch.run { listOf(kind, sourceName, institution, statementNumber) })
        assertEquals(
            listOf(LocalDate.of(2026, 7, 31).toEpochDay(), LocalDate.of(2026, 8, 7).toEpochDay(), null, 3_184_207L, 1L, 2L),
            batch.run { listOf(periodStart, periodEnd, valuationDate, endBalanceCents, reconciled, itemCount) },
        )
        val (salary, pub) = repo.transactions(giro.id)
        assertEquals(listOf(LocalDate.of(2026, 8, 7).toEpochDay(), null, 250_000L, null, ""), salary.run { listOf(bookingDate, valueDate, amountCents, counterparty, purpose) })
        assertEquals(listOf(null, null, "cat-other"), salary.run { listOf(categoryId, categorySource, suggestedCategoryId) })
        assertEquals(listOf(LocalDate.of(2026, 8, 6).toEpochDay(), LocalDate.of(2026, 8, 5).toEpochDay(), -3_145L), pub.run { listOf(bookingDate, valueDate, amountCents) })
        assertEquals(listOf("O'Brien", "Zeile 1\nZeile 2; ß€😀", "Kartenzahlung", "EUR"), pub.run { listOf(counterparty, purpose, bookingType, currency) })
        assertEquals(listOf("cat-other", "MANUAL", null, batch.id), pub.run { listOf(categoryId, categorySource, suggestedCategoryId, importBatchId) })
        assertEquals(setOf("hash-1", "hash-2"), repo.existingDedupHashes(giro.id))
    }

    private fun readDepot(repo: VaultRepository) {
        val depot = repo.accounts().single { it.type == AccountType.DEPOT }
        val statementDay = LocalDate.of(2026, 7, 31).toEpochDay()
        val liveDay = LocalDate.of(2026, 8, 9).toEpochDay()
        assertEquals(listOf("LIVE", "DEPOT"), repo.batches(depot.id).map { it.kind })
        assertEquals(listOf(statementDay), repo.statementValuationDates(depot.id))
        assertEquals(setOf(liveDay), repo.liveValuationDates(depot.id))
        val statement = repo.holdingsForValuationDate(depot.id, statementDay).single()
        assertEquals(listOf("DE0000000001", "000001", "ACME", "2.50000", "25,20 EUR"), statement.run { listOf(isin, wkn, name, quantity, priceText) })
        assertEquals(listOf(6_300L, "EUR"), statement.run { listOf(marketValueCents, currency) })
        assertNull(statement.quoteAt)
        assertEquals(1_786_132_583_000L, repo.latestHoldings(depot.id).single().quoteAt)
        assertNotNull(repo.batch(statement.importBatchId))
    }

    private fun readRecurringAndSettings(repo: VaultRepository) {
        assertEquals(RecurringOverride("SATURN", "Apple Care", false), repo.recurringOverrides()["SATURN"])
        assertEquals(RecurringOverride("KARTE", null, true), repo.recurringOverrides()["KARTE"])
        val manual = repo.manualRecurring().single()
        assertEquals(ManualRecurring(manual.id, "Gym", null, "MONTHLY", -3_490L, LocalDate.of(2026, 9, 1)), manual)
        assertEquals(mapOf("threshold" to "0.51"), repo.settings())
    }
}
