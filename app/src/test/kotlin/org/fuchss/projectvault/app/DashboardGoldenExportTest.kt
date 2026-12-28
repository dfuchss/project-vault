package org.fuchss.projectvault.app

import java.io.File
import java.time.LocalDate
import java.time.YearMonth
import java.util.Random
import kotlin.test.Test
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import org.fuchss.projectvault.analytics.AnalyticsTxn
import org.fuchss.projectvault.analytics.Cadence
import org.fuchss.projectvault.analytics.CategoryTotal
import org.fuchss.projectvault.analytics.RecurringSeries
import org.fuchss.projectvault.data.ManualRecurring
import org.fuchss.projectvault.model.CategoryKind
import org.junit.Assume.assumeTrue

/**
 * Writes the results of the dashboard's non-UI logic as the reference the Rust port
 * (`crates/analytics`) is tested against. Synthetic data only. Run:
 * `WRITE_GOLDEN=true ./gradlew :app:test --tests '*DashboardGoldenExportTest*'`.
 */
class DashboardGoldenExportTest {

    @Test
    fun `write the golden file`() {
        assumeTrue("set WRITE_GOLDEN=true to regenerate", System.getenv("WRITE_GOLDEN") == "true")
        val sections = linkedMapOf(
            "periods" to TODAYS.flatMap { today -> periods().map { period(it, LocalDate.parse(today)) } },
            "donuts" to listOf(0, 1, 2, 3, 7, 8, 9, 20).flatMap { size -> listOf(2, 5, 8).map { donut(size, it) } },
            "spendingRows" to listOf(listOf("cat-a"), listOf("cat-b", null), listOf(null), emptyList()).map(::rows),
            "worthListing" to Cadence.entries.flatMap(::worthListing),
            "medians" to MEDIANS.map { obj("values" to JsonArray(it.map(::num)), "median" to num(medianL(it))) },
            "manualSeries" to MANUAL_DATES.flatMap { date -> CADENCES.map { manualSeries(it, LocalDate.parse(date)) } },
        )
        // One case per line keeps the diffs readable.
        val json = sections.entries.joinToString(",\n", "{\n", "\n}\n") { (name, cases) ->
            cases.joinToString(",\n", "\"$name\": [\n", "\n]")
        }
        File("../fixtures/golden/dashboard.json").apply { parentFile.mkdirs() }.writeText(json)
    }

    private fun periods(): List<DashboardPeriod> {
        val rolling = PeriodKind.entries.filterNot { it in listOf(PeriodKind.YEAR, PeriodKind.MONTH, PeriodKind.CUSTOM) }
        val from = LocalDate.of(2025, 11, 30)
        val to = LocalDate.of(2026, 2, 1)
        return rolling.map(DashboardPeriod::of) +
            listOf(2024, 2026).map(DashboardPeriod::ofYear) +
            listOf(YearMonth.of(2024, 2), YearMonth.of(2025, 2), YearMonth.of(2025, 12)).map(DashboardPeriod::ofMonth) +
            listOf(from to to, to to from, from to from, null to to, from to null, null to null).map { (a, b) -> DashboardPeriod.custom(a, b) }
    }

    private fun period(period: DashboardPeriod, today: LocalDate): JsonObject {
        val range = period.resolve(today)
        return obj(
            "kind" to str(period.kind.name),
            "year" to JsonPrimitive(period.year),
            "month" to date(period.month?.atDay(1)),
            "customFrom" to date(period.customFrom),
            "customTo" to date(period.customTo),
            "today" to date(today),
            "from" to date(range.from),
            "to" to date(range.to),
            "selected" to JsonArray(TXNS.withIndex().filter { it.value in TXNS.inPeriod(range) }.map { num(it.index) }),
        )
    }

    private fun donut(size: Int, maxSlices: Int): JsonObject {
        val random = Random(size.toLong())
        // Few distinct amounts, so that many are equal.
        val totals = (0 until size).map { CategoryTotal(if (it == 1) null else "cat-$it", 100L * random.nextInt(6)) }
        return obj(
            "totals" to JsonArray(totals.map { obj("categoryId" to str(it.categoryId), "amountCents" to num(it.amountCents)) }),
            "maxSlices" to num(maxSlices),
            "slices" to JsonArray(
                donutSlices(totals, maxSlices).map {
                    obj("categoryIds" to JsonArray(it.categoryIds.map(::str)), "amountCents" to num(it.amountCents), "isOther" to JsonPrimitive(it.isOther))
                },
            ),
        )
    }

    private fun rows(categoryIds: List<String?>) = obj(
        "transactions" to JsonArray(TXNS.map(::transaction)),
        "categoryIds" to JsonArray(categoryIds.map(::str)),
        "rows" to JsonArray(spendingRows(TXNS, categoryIds.toSet()).map(::transaction)),
    )

    private fun worthListing(cadence: Cadence): List<JsonObject> {
        val last = LocalDate.of(2024, 8, 31)
        return listOf(true, false).flatMap { active ->
            val series = RecurringSeries("X", "x", null, cadence, -1000, last, last, 3, isActive = active)
            listOf(0L, 179, 180, 223, 224, 771, 772, 2000).map { days ->
                obj(
                    "cadence" to str(cadence.name),
                    "isActive" to JsonPrimitive(active),
                    "lastDate" to date(last),
                    "today" to date(last.plusDays(days)),
                    "worthListing" to JsonPrimitive(series.worthListing(last.plusDays(days))),
                )
            }
        }
    }

    private fun manualSeries(cadence: String, nextDate: LocalDate): JsonObject {
        val series = ManualRecurring("id-1", "Verein", "cat-a", cadence, -1500, nextDate).toSeries()
        return obj(
            "cadence" to str(cadence),
            "nextDate" to date(nextDate),
            "merchantKey" to str(series.merchantKey),
            "seriesCadence" to str(series.cadence.name),
            "lastDate" to date(series.lastDate),
            "nextExpectedDate" to date(series.nextExpectedDate),
        )
    }

    private fun transaction(txn: AnalyticsTxn) = obj(
        "amountCents" to num(txn.amountCents),
        "date" to date(txn.date),
        "categoryId" to str(txn.categoryId),
        "kind" to str(txn.kind?.name),
        "counterparty" to str(txn.counterparty),
    )

    private fun obj(vararg fields: Pair<String, JsonElement>) = JsonObject(linkedMapOf(*fields))
    private fun str(text: String?): JsonPrimitive = JsonPrimitive(text)
    private fun num(number: Number): JsonPrimitive = JsonPrimitive(number)
    private fun date(date: LocalDate?): JsonPrimitive = JsonPrimitive(date?.toString())

    private companion object {
        val TODAYS = listOf("2026-03-31", "2024-02-29", "2026-01-01", "2025-12-31", "2026-08-15")
        val CADENCES = listOf("MONTHLY", "QUARTERLY", "YEARLY", "WEEKLY", "monthly", "")
        val MANUAL_DATES = listOf("2026-03-31", "2024-02-29", "2026-05-31", "2026-01-15")
        val MEDIANS = listOf(listOf(), listOf(5L), listOf(-1L, -2), listOf(-2L, 1), listOf(3L, 1, 2), listOf(-7L, -4, 9, 2))

        /** Around the bounds of the periods, with equal amounts and dates. The counterparty keeps the rows distinct. */
        val TXNS: List<AnalyticsTxn> = listOf(
            "2023-11-30", "2023-12-01", "2024-02-01", "2024-02-29", "2024-03-01", "2024-12-31", "2025-01-01", "2025-02-28", "2025-03-31",
            "2025-04-01", "2025-09-30", "2025-10-01", "2025-11-30", "2025-12-31", "2026-01-01", "2026-02-01", "2026-03-31", "2026-08-31",
        ).flatMapIndexed { index, date ->
            listOf(
                AnalyticsTxn(-100L * (index % 4), LocalDate.parse(date), listOf("cat-a", "cat-b", null)[index % 3], null, "a$index"),
                AnalyticsTxn(-100L * (index % 3 + 1), LocalDate.parse(date), listOf("cat-a", null)[index % 2], CategoryKind.EXPENSE, "b$index"),
                AnalyticsTxn(if (index % 2 == 0) 200 else -200, LocalDate.parse(date), "cat-a", if (index % 3 == 0) CategoryKind.TRANSFER else null, "c$index"),
            )
        }
    }
}
