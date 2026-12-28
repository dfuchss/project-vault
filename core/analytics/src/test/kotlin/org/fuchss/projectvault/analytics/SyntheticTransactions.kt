package org.fuchss.projectvault.analytics

import org.fuchss.projectvault.model.CategoryKind
import java.time.LocalDate
import java.util.Random

/** Invented transaction histories for [GoldenExportTest], the same on every run. */
internal object SyntheticTransactions {

    private val CATEGORIES = listOf("cat-housing", "cat-subscriptions", "cat-insurance", "cat-groceries", null)
    private val DAYS = listOf(1, 5, 15, 28, 29, 30, 31)
    private val AMOUNTS = listOf(99L, 199, 699, 1099, 4999, 12000, 28900, 85000, 328000)

    fun dataSets(): List<List<AnalyticsTxn>> =
        listOf(emptyList(), monthEnds(), ties(), yearsOfRent(), thresholds()) +
            (1L..30L).map { seed -> history(Random(seed), merchants = 5) } +
            listOf(history(Random(1000), merchants = 40))

    /** Last seen on 31 January or 30 November, with the data going on: the next date is clamped step by step. */
    private fun monthEnds(): List<AnalyticsTxn> {
        val january = listOf("2025-10-31", "2025-11-30", "2025-12-31", "2026-01-31").map { txn(-85000, it, "Miete Muster") }
        val quarterly = listOf("2025-05-31", "2025-08-31", "2025-11-30").map { txn(-34500, it, "Versicherung Muster") }
        val yearly = listOf("2022-02-28", "2023-02-28", "2024-02-29", "2025-02-28").map { txn(-9900, it, "Verein Muster") }
        return january + quarterly + yearly + txn(-1234, "2026-03-20", "Kiosk")
    }

    /** Equal dates, amounts, totals and category counts, where only the order decides. */
    private fun ties(): List<AnalyticsTxn> {
        val sameDay = (1..6).flatMap { month ->
            val date = "2026-0$month-10"
            listOf(
                txn(-5000, date, "Studio Nord", if (month % 2 == 0) "cat-b" else "cat-a"),
                txn(-9000, date, "Studio Sued", if (month % 2 == 0) "cat-a" else "cat-b"),
                txn(9000, date, "Dritter Zahler", "cat-c"),
                txn(-9000, date, "Vierter Zahler", "cat-d"),
            )
        }
        val sameDayAndAmount = (1..6).flatMap { month ->
            listOf("Funk Eins", "Funk Zwei").map { txn(-1000L * month, "2026-0$month-20", it, "cat-e") }
        }
        return sameDay + sameDayAndAmount
    }

    /** Rents at three levels around both tolerances, one creeping bill and one contract that is replaced by another. */
    private fun yearsOfRent(): List<AnalyticsTxn> {
        val start = LocalDate.of(2022, 1, 31)
        return (0L until 40).flatMap { month ->
            val date = start.plusMonths(month).toString()
            val rent = if (month < 12) -80000L else if (month < 24) -90000L else -90000L - (month / 30) * 3601
            val replaced = if (month < 15) -2000L else -6000L
            listOf(txn(rent, date, "Miete Muster"), txn(-10000 - month * 60, date, "Strom Muster"), txn(replaced, date, "Mobil Muster"))
        }
    }

    /** Every threshold of the detection, exactly met and just missed. */
    private fun thresholds(): List<AnalyticsTxn> {
        val end = LocalDate.of(2026, 6, 30)
        fun every(gap: Int, count: Int, last: LocalDate, cents: Long, name: String) =
            (0 until count).map { txn(cents, last.minusDays(gap.toLong() * it).toString(), name) }

        val gaps = listOf(23, 24, 38, 39, 79, 80, 100, 101, 349, 350, 380, 381).flatMap { every(it, 4, end, -5000, "Abstand$it") }
        val overdue = listOf(30 to 51, 91 to 112, 365 to 386).flatMap { (gap, limit) ->
            listOf(limit, limit + 1).flatMap { every(gap, 4, end.minusDays(it.toLong()), -5000, "Alter$it") }
        }
        // Side by side: one irregular cluster within the tolerance, two series beyond it.
        val tolerance = listOf(80000L to 70000L, 80000L to 69999L, 1000L to 800L, 1000L to 799L).flatMap { (high, low) ->
            every(30, 4, end, -high, "Betrag${high}x$low") + every(30, 4, end, -low, "Betrag${high}x$low")
        }
        val levels = listOf(50000L to 52000L, 50000L to 52001L, 3000L to 3200L, 3000L to 3201L).flatMap { (old, new) ->
            every(30, 3, end.minusDays(90), -old, "Stufe${old}x$new") + every(30, 3, end, -new, "Stufe${old}x$new")
        }
        val handovers = listOf(90L, 91L).flatMap {
            every(30, 4, end, -9000, "Wechsel$it") + every(30, 4, end.minusDays(90 + it), -5000, "Wechsel$it")
        }
        return gaps + overdue + tolerance + levels + handovers
    }

    private fun history(random: Random, merchants: Int): List<AnalyticsTxn> {
        val txns = (0 until merchants).flatMap { index -> merchant(random, "Haendler$index") } + noise(random, merchants * 3)
        // Accounts are read one after another, so the input is only sometimes chronological.
        return if (random.nextBoolean()) txns.sortedBy { it.date } else txns.shuffled(random)
    }

    /** One or two series of a merchant, perhaps at the same time. */
    private fun merchant(random: Random, name: String): List<AnalyticsTxn> =
        (0..random.nextInt(3) / 2).flatMap { series(random, name) }

    private fun series(random: Random, name: String): List<AnalyticsTxn> {
        val months = random.pick(listOf(1L, 1, 1, 1, 3, 12))
        val occurrences = 2 + random.nextInt(if (months == 1L) 16 else 6)
        val first = LocalDate.of(2023, 1 + random.nextInt(12), 1).plusMonths(random.nextInt(18).toLong())
        val start = first.withDayOfMonth(minOf(random.pick(DAYS), first.lengthOfMonth()))
        val category = random.pick(CATEGORIES)
        val jitterDays = random.pick(listOf(0, 0, 2, 5))
        val jitterPercent = random.pick(listOf(0, 0, 2, 6))
        val shifts = random.nextInt(3) == 0
        val isTransfer = random.nextInt(8) == 0
        var amount = random.pick(AMOUNTS) * (if (random.nextInt(4) == 0) 1 else -1)
        return (0 until occurrences).mapNotNull { index ->
            if (shifts && random.nextInt(5) == 0) amount += amount * random.pick(listOf(-20, -5, 3, 5, 12, 13, 25, 60)) / 100
            val outlier = if (random.nextInt(20) == 0) 3 else 1
            val billed = (amount + amount * (random.nextInt(2 * jitterPercent + 1) - jitterPercent) / 100) * outlier
            val date = start.plusMonths(months * index).plusDays((random.nextInt(2 * jitterDays + 1) - jitterDays).toLong())
            val label = random.pick(listOf(name, "$name GmbH", "${name.lowercase()}/DE//$index"))
            val categoryId = if (random.nextInt(6) == 0) random.pick(CATEGORIES) else category
            if (random.nextInt(12) == 0) null else AnalyticsTxn(billed, date, categoryId, kind(categoryId, billed, isTransfer), label)
        }
    }

    /** Irregular spending, some of it without a counterparty. */
    private fun noise(random: Random, count: Int): List<AnalyticsTxn> = (0 until count).map {
        val amount = -(random.nextInt(9000) - 200).toLong()
        val categoryId = random.pick(CATEGORIES)
        val date = LocalDate.of(2024, 1, 1).plusDays(random.nextInt(700).toLong())
        AnalyticsTxn(amount, date, categoryId, kind(categoryId, amount, false), random.pick(listOf("Kiosk", "Markt Eins", "Öl", "  ", null)))
    }

    private fun kind(categoryId: String?, amount: Long, isTransfer: Boolean) = when {
        isTransfer -> CategoryKind.TRANSFER
        categoryId == null -> null
        else -> if (amount < 0) CategoryKind.EXPENSE else CategoryKind.INCOME
    }

    private fun txn(cents: Long, date: String, counterparty: String, categoryId: String? = "cat-x") =
        AnalyticsTxn(cents, LocalDate.parse(date), categoryId, null, counterparty)

    private fun <T> Random.pick(values: List<T>): T = values[nextInt(values.size)]
}
