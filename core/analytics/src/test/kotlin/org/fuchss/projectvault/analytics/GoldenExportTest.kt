package org.fuchss.projectvault.analytics

import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import org.junit.Assume.assumeTrue
import java.io.File
import java.time.LocalDate
import java.time.YearMonth
import kotlin.test.Test

/**
 * Writes the results of this module as the reference the Rust port (`crates/analytics`) is tested
 * against. Synthetic data only. Run:
 * `WRITE_GOLDEN=true ./gradlew :core:analytics:test --tests '*GoldenExportTest*'`.
 */
class GoldenExportTest {

    @Test
    fun `write the golden file`() {
        assumeTrue("set WRITE_GOLDEN=true to regenerate", System.getenv("WRITE_GOLDEN") == "true")
        val sections = linkedMapOf(
            "merchantKeys" to MERCHANTS.map { obj("text" to str(it), "key" to str(Recurring.merchantKey(it))) },
            "characterKeys" to characterKeys(),
            "dataSets" to SyntheticTransactions.dataSets().map(::dataSet),
        )
        // One case per line keeps the diffs readable.
        val json = sections.entries.joinToString(",\n", "{\n", "\n}\n") { (name, cases) ->
            cases.joinToString(",\n", "\"$name\": [\n", "\n]")
        }
        File("../../fixtures/golden/analytics.json").apply { parentFile.mkdirs() }.writeText(json)
    }

    /** The keys of all single characters that are not their own key: every upper-case form and every whitespace. */
    private fun characterKeys(): List<JsonElement> =
        (0..Character.MAX_CODE_POINT)
            .filterNot { it in 0xD800..0xDFFF }
            .map { String(Character.toChars(it)) }
            .filter { Recurring.merchantKey(it) != it }
            .chunked(40)
            .map { characters -> JsonObject(characters.associateWith { str(Recurring.merchantKey(it)) }) }

    private fun dataSet(txns: List<AnalyticsTxn>): JsonObject {
        val dataEnd = txns.maxOfOrNull { it.date } ?: LocalDate.of(2026, 1, 1)
        val detections = listOf(
            null to 3, null to 2, null to 5,
            dataEnd.plusYears(1) to 3, dataEnd.minusDays(45) to 3, dataEnd.minusMonths(14) to 3,
        )
        return obj(
            "transactions" to JsonArray(txns.map(::transaction)),
            "incomeExpense" to incomeExpense(Analytics.incomeExpense(txns)),
            "spendingByCategory" to JsonArray(
                Analytics.spendingByCategory(txns).map { obj("categoryId" to str(it.categoryId), "amountCents" to num(it.amountCents)) },
            ),
            "monthlyCashflow" to JsonArray(Analytics.monthlyCashflow(txns).map { flow(it.year, it.month, it.incomeCents, it.expenseCents) }),
            "detections" to JsonArray(detections.map { (asOf, minOccurrences) -> detection(txns, dataEnd, asOf, minOccurrences) }),
        )
    }

    private fun detection(txns: List<AnalyticsTxn>, dataEnd: LocalDate, asOf: LocalDate?, minOccurrences: Int): JsonObject {
        val series = Recurring.detect(txns, minOccurrences, asOf)
        val starts = listOf(dataEnd.withDayOfMonth(1).plusMonths(1) to 6, dataEnd.plusMonths(8) to 14, dataEnd.minusMonths(5) to 3)
        return obj(
            "asOf" to str(asOf?.toString()),
            "minOccurrences" to num(minOccurrences),
            "series" to JsonArray(series.map(::series)),
            "monthlyFixed" to incomeExpense(Recurring.monthlyFixed(series)),
            "variableSpending" to JsonArray(
                listOf(12, 5, 1).map { window ->
                    val spending = Recurring.variableMonthlySpending(txns, series, window)
                    obj(
                        "windowMonths" to num(window),
                        "meanCents" to num(spending.meanCents),
                        "stdDevCents" to num(spending.stdDevCents),
                        "sampleMonths" to num(spending.sampleMonths),
                    )
                },
            ),
            "forecasts" to JsonArray(
                starts.map { (from, months) ->
                    val flows = Recurring.forecast(series, from, months).map { flow(it.year, it.month, it.incomeCents, it.expenseCents) }
                    obj("from" to str(from.toString()), "months" to num(months), "flows" to JsonArray(flows))
                },
            ),
        )
    }

    private fun transaction(txn: AnalyticsTxn) = obj(
        "amountCents" to num(txn.amountCents),
        "date" to str(txn.date.toString()),
        "categoryId" to str(txn.categoryId),
        "kind" to str(txn.kind?.name),
        "counterparty" to str(txn.counterparty),
    )

    private fun series(series: RecurringSeries) = obj(
        "merchantKey" to str(series.merchantKey),
        "label" to str(series.label),
        "categoryId" to str(series.categoryId),
        "cadence" to str(series.cadence.name),
        "typicalAmountCents" to num(series.typicalAmountCents),
        "lastDate" to str(series.lastDate.toString()),
        "nextExpectedDate" to str(series.nextExpectedDate.toString()),
        "occurrences" to num(series.occurrences),
        "isActive" to JsonPrimitive(series.isActive),
        "amountChange" to (
            series.amountChange?.let {
                obj("previousCents" to num(it.previousCents), "currentCents" to num(it.currentCents), "since" to str(it.since.toString()))
            } ?: JsonNull
            ),
        "levelsCents" to JsonArray(series.levelsCents.map(::num)),
        "forgettableAfter" to str(series.forgettableAfter.toString()),
    )

    /** `["2026-08", income, expense]`. */
    private fun flow(year: Int, month: Int, incomeCents: Long, expenseCents: Long) =
        JsonArray(listOf(str(YearMonth.of(year, month).toString()), num(incomeCents), num(expenseCents)))

    private fun incomeExpense(totals: IncomeExpense) =
        obj("incomeCents" to num(totals.incomeCents), "expenseCents" to num(totals.expenseCents))

    private fun obj(vararg fields: Pair<String, JsonElement>) = JsonObject(linkedMapOf(*fields))
    private fun str(text: String?): JsonPrimitive = JsonPrimitive(text)
    private fun num(number: Number): JsonPrimitive = JsonPrimitive(number)

    private companion object {
        val MERCHANTS = listOf(
            "Spotify/Stockholm/../SE", "REWE.Markt/DE", "REWE Markt", "rewe markt", "Müller Straße 5", "Mu\u0308ller GmbH",
            "Bäckerei Öztürk", "Öl", "Größe", "ÄÖÜ", "äöü ß", "ß", "straße", "H&M", "H & M", "h+m 1234", "C&A Mode", "dm", "DM-Drogerie", "1&1",
            "1&1 Telecom", "a", "ab", "abc", "ABC", " abc ", "ab cd ef", "ab cd efg", "12 345", "E.ON", "e.on energie", "O2", "o₂", "PAYPAL *STEAM",
            "PayPal (Europe) S.à r.l.", "VISA 1234 5678", "Kaufhaus_Muster", "x_y_z", "İstanbul", "ıı", "İi", "ŉ ǰ", "ﬁ ﬂ", "ﬁnanz", "ΌΣΟΣ", "όσος ς",
            "ᾳ ῼ ΐ", "Привет", "москва 24", "北京", "東京 abc", "😀", "😀 ab 😀", "é", "éclair", "e\u0301", "ⅳ ⓐ", "ǆ ǅ Ǆ", "ა ბ", "ꭰ ꮿ",
            "ƛ ɤ", "\uD803\uDD70", "\uD801\uDC28", "ª º", "\u00A0ab\u00A0", "\u0085ab\u0085", "\u001Cab\u001F", "\u2003äb\u2003", "\u200Bab\u200B",
            "\uFEFFab", "a\tb", "a\nb", "abc\u00A0def", "abc\u0000def", "", " ", "\t\n", "---", "-- ab --", "ab-cd", "١٢٣", "１２３ａｂｃ", "²³¹", "abcſ", "ſs", "K k",
            "Kreditkartenabrechnung Visa", "Muster GmbH Lohn/Gehalt", "LASTSCHRIFT DE00", "SEPA-Überweisung", "ÜBERWEISUNG an ab", "manual:abc",
        )
    }
}
