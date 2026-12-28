package org.fuchss.projectvault.app

import java.io.File
import java.nio.file.Files
import java.time.LocalDate
import java.time.YearMonth
import java.util.Random
import kotlin.math.abs
import kotlin.math.roundToLong
import kotlin.math.sqrt
import kotlin.test.Test
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import org.fuchss.projectvault.analytics.Analytics
import org.fuchss.projectvault.analytics.AnalyticsTxn
import org.fuchss.projectvault.analytics.Recurring
import org.fuchss.projectvault.analytics.RecurringSeries
import org.fuchss.projectvault.classification.DjlEmbedder
import org.fuchss.projectvault.classification.Embedder
import org.fuchss.projectvault.classification.NoopEmbedder
import org.fuchss.projectvault.data.VaultManager
import org.fuchss.projectvault.data.VaultRepository
import org.fuchss.projectvault.model.AccountType
import org.fuchss.projectvault.model.CategoryKind
import org.junit.Assume.assumeTrue

/**
 * Writes what the app does with a synthetic household, step by step, as the reference the Rust port
 * (`crates/engine`) repeats. Synthetic data only. Run:
 * `WRITE_GOLDEN=true ./gradlew :app:test --tests '*EngineGoldenExportTest*'`.
 */
class EngineGoldenExportTest {

    @Test
    fun `write the golden file`() = write("engine.json", NoopEmbedder)

    @Test
    fun `write the golden file with the embedding model`() {
        val embedder = DjlEmbedder()
        assumeTrue("the embedding model is not provisioned", System.getenv("WRITE_GOLDEN") != "true" || embedder.available())
        write("engine_embeddings.json", embedder)
    }

    private fun write(name: String, embedder: Embedder) {
        assumeTrue("set WRITE_GOLDEN=true to regenerate", System.getenv("WRITE_GOLDEN") == "true")
        val household = SyntheticHousehold(embedder)
        household.run()
        // One step per line keeps the diffs readable.
        val sections = household.sections.entries.joinToString(",\n", "{\n", "\n}\n") { (section, lines) ->
            lines.joinToString(",\n", "\"$section\": [\n", "\n]")
        }
        File("../fixtures/golden/$name").apply { parentFile.mkdirs() }.writeText(sections)
    }
}

/** One vault and the log of what was done to it. */
private class SyntheticHousehold(embedder: Embedder) {
    private val folder = Files.createTempDirectory("pv-engine-golden").toFile()
    private val repo = VaultRepository(VaultManager.create(File(folder, "v.pvault")))
    private val categorizer = Categorizer(repo, embedder).apply { ensureSeeded() }
    private val imports = ImportService(repo)
    private val bulk = BulkAssign(repo, categorizer)
    private val accounts = linkedMapOf<String, String>()
    private var states = mapOf<String, String>()
    private val profile = repo.addProfile("Alice", "#445566")

    private val files = mapOf(
        "giro.csv" to giroCsv("Girokonto", giroRows()),
        "savings.csv" to giroCsv("Tagesgeld", savingsRows()),
        "visa.csv" to visaCsv(),
        "depot.csv" to depotCsv(),
    )
    private val steps = mutableListOf<JsonElement>()
    private val explanations = mutableListOf<JsonElement>()
    private val matchCounts = mutableListOf<JsonElement>()
    private val dashboards = mutableListOf<JsonElement>()

    val sections: Map<String, List<JsonElement>>
        get() = linkedMapOf(
            "files" to files.map { (name, text) -> obj("name" to str(name), "text" to str(text)) },
            "steps" to steps,
            "explanations" to explanations,
            "matchCounts" to matchCounts,
            "dashboards" to dashboards,
        )

    fun run() {
        addAccount("giro", AccountType.GIRO, "DKB", listOf(profile))
        addAccount("savings", AccountType.TAGESGELD, "DKB", emptyList())
        addAccount("visa", AccountType.KREDITKARTE, "DKB", emptyList())
        addAccount("depot", AccountType.DEPOT, "ING", listOf(profile))

        import("giro", "giro.csv")
        correct("Kletterhalle Nordwand", "cat-leisure", null)
        correct("Hofladen Sonnenfeld", "cat-groceries", " Hofladen ")
        applyToOne("Hans Meier", "cat-transfers")
        import("giro", "dkb-giro.pdf")
        import("giro", "giro.csv")
        import("savings", "savings.csv")
        import("visa", "visa.csv")
        import("visa", "dkb-visa.pdf")
        import("depot", "ing-depot.pdf")
        import("depot", "depot.csv")

        addCategory("Haustier", CategoryKind.EXPENSE, listOf("FRESSNAPF", "Tierarzt"))
        rerun(ReclassifyScope.UNCATEGORIZED)
        val assigned = bulkAssign(listOf("Tierarzt Dr. Pfote", "Unbekannt GmbH", "REWE Markt 1"), "cat-leisure")
        undo(assigned)
        bulkAssign(listOf("Unbekannt GmbH", "Schreinerei Holz"), "cat-housing")

        updateRule("REWE", "cat-groceries", "REWE", "cat-shopping", 50)
        deleteRule("NETFLIX", "cat-subscriptions")
        rerun(ReclassifyScope.ALL_EXCEPT_MANUAL)
        deleteRule("AMAZON", "cat-shopping")
        restoreRule("NETFLIX", "cat-subscriptions")
        // Not lower: the ONNX runtimes of Kotlin and Rust differ by up to 0.002 in the margin.
        settings(ClassifierSettings(statisticalThreshold = 0.52, embeddingMargin = 0.02))
        disableCategory("cat-restaurants")
        rerun(ReclassifyScope.ALL_EXCEPT_MANUAL)

        explainSamples()
        countMatches()
        changeSeries()
        dashboards()
    }

    // ---------------------------------------------------------------- Steps

    private fun addAccount(name: String, type: AccountType, bank: String, owners: List<String>) {
        accounts[name] = repo.addAccount(name, type, institution = bank, ownerProfileIds = owners)
        step("addAccount", "account" to str(name), "type" to str(type.name), "bank" to str(bank), "owned" to bool(owners.isNotEmpty()))
    }

    private fun import(account: String, fileName: String) {
        val source = files[fileName]?.let { text -> File(folder, fileName).apply { writeText(text) } }
            ?: File("../fixtures/pdf/$fileName")
        val id = accounts.getValue(account)
        val preview = imports.preview(repo.account(id)!!, source)
        val duplicates = (preview as? ImportPreview.Transactions)?.duplicateCount ?: 0
        val stored = imports.commit(id, preview)
        val result = categorizer.classifyAccount(id)
        step(
            "import", "account" to str(account), "file" to str(fileName),
            "ok" to bool(preview.ok), "verifiable" to bool(preview.verifiable), "rows" to num(preview.rowCount),
            "duplicates" to num(duplicates), "warnings" to num(preview.warnings.size), "stored" to num(stored),
            "committed" to num(result.committed), "suggested" to num(result.suggested),
        )
    }

    private fun correct(text: String, category: String, keyword: String?) {
        val (account, txn) = find(text)
        val derived = categorizer.learnedKeywordFor(txn)
        val others = categorizer.otherMatchesCount(account, txn, category)
        val matches = keyword?.let { categorizer.keywordMatchCounter(account, txn, category)(it.trim()) }
        categorizer.setCategory(account, txn, category, keyword)
        step(
            "correct", "hash" to str(txn.dedupHash), "category" to str(category), "keyword" to str(keyword),
            "derived" to str(derived), "others" to num(others), "matches" to JsonPrimitive(matches),
        )
    }

    private fun applyToOne(text: String, category: String) {
        val (_, txn) = find(text)
        categorizer.applyToOne(txn, category)
        step("applyToOne", "hash" to str(txn.dedupHash), "category" to str(category))
    }

    private fun bulkAssign(texts: List<String>, category: String): BulkResult {
        val txns = texts.map { find(it).second }
        val result = bulk.apply(txns, category)
        step("bulkAssign", "hashes" to JsonArray(txns.map { str(it.dedupHash) }), "category" to str(category))
        return result
    }

    private fun undo(result: BulkResult) {
        bulk.undo(result)
        step("undo")
    }

    private fun addCategory(name: String, kind: CategoryKind, keywords: List<String>) {
        categorizer.addCategory(name, kind, "#112233", keywords)
        step("addCategory", "name" to str(name), "kind" to str(kind.name), "keywords" to JsonArray(keywords.map(::str)))
    }

    private fun disableCategory(category: String) {
        repo.disableCategory(category, CAT_OTHER, CAT_INCOME)
        step("disableCategory", "category" to str(category))
    }

    private fun rule(keyword: String, category: String) =
        repo.categoryRules().single { it.keyword == keyword && it.categoryId == category }

    private fun updateRule(keyword: String, category: String, newKeyword: String, newCategory: String, priority: Int) {
        categorizer.updateRule(rule(keyword, category), newKeyword, newCategory, priority)
        step(
            "updateRule", "keyword" to str(keyword), "category" to str(category),
            "newKeyword" to str(newKeyword), "newCategory" to str(newCategory), "priority" to num(priority),
        )
    }

    private fun deleteRule(keyword: String, category: String) {
        categorizer.deleteRule(rule(keyword, category))
        step("deleteRule", "keyword" to str(keyword), "category" to str(category))
    }

    private fun restoreRule(keyword: String, category: String) {
        categorizer.restoreSeedRule(categorizer.suppressedSeedRules().single { it.keyword == keyword && it.categoryId == category })
        step("restoreRule", "keyword" to str(keyword), "category" to str(category))
    }

    private fun settings(settings: ClassifierSettings) {
        ClassifierSettings.save(repo, settings)
        step("settings", "statisticalThreshold" to num(settings.statisticalThreshold), "embeddingMargin" to num(settings.embeddingMargin))
    }

    private fun rerun(scope: ReclassifyScope) {
        val candidates = categorizer.reclassifyCandidateCount(scope)
        val result = categorizer.reclassify(scope)
        step(
            "rerun", "everything" to bool(scope == ReclassifyScope.ALL_EXCEPT_MANUAL), "candidates" to num(candidates),
            "cleared" to num(result.cleared), "committed" to num(result.committed), "suggested" to num(result.suggested),
        )
    }

    /** Logs a step with the balances and the transactions it changed. */
    private fun step(action: String, vararg fields: Pair<String, JsonElement>) {
        val balances = accounts.map { (name, id) -> name to JsonPrimitive(repo.currentBalanceCents(id)) }
        val now = transactions().associate { (_, txn) ->
            txn.dedupHash to listOf(categoryName(txn.categoryId), txn.categorySource, categoryName(txn.suggestedCategoryId)).joinToString("|")
        }
        val changes = now.filter { (hash, state) -> states[hash] != state }.toSortedMap()
        states = now
        steps += obj(
            "action" to str(action), *fields,
            "balances" to JsonObject(balances.toMap()),
            "changes" to JsonObject(changes.mapValues { str(it.value) }),
        )
    }

    private fun transactions() = accounts.values.flatMap { id -> repo.transactions(id).map { id to it } }

    /** The newest transaction with this text. */
    private fun find(text: String) = transactions().filter { text in explainTextOf(it.second) }.maxBy { it.second.bookingDate }

    private fun categoryName(id: String?): String? = id?.let { repo.categories().single { category -> category.id == it }.name }

    // ---------------------------------------------------------------- Classification screens

    private fun explainSamples() {
        val models = categorizer.buildExplainModels()
        val samples = listOf(
            "REWE Markt 5 Kartenzahlung" to -1234L,
            "AMAZON.de Rueckerstattung Bestellung" to 2499L,
            "Kletterhalle Nordwand Monatsbeitrag" to -2900L,
            "Kletterwald Ausflug" to -1500L,
            "Restaurant Vapiano" to -2100L,
            "Arbeitgeber Bonuszahlung" to 50000L,
            "Zinsen" to 0L,
            "" to -1L,
        )
        samples.mapTo(explanations) { (text, amount) ->
            val explanation = models.explain(text, amount)
            obj(
                "text" to str(text),
                "amountCents" to num(amount),
                "rules" to JsonArray(explanation.rules.map { str("${it.rule.keyword}|${categoryName(it.rule.categoryId)}|${it.index}|${it.verdict}") }),
                "statistical" to str(categoryName(explanation.statistical.explanation?.decision?.categoryId)),
                "embedding" to str(categoryName(explanation.embedding.explanation?.decision?.categoryId)),
                "verdict" to str(explanation.merge.verdict.name),
                "outcome" to str(explanation.outcome.kind.name),
                "category" to str(categoryName(explanation.outcome.categoryId)),
                "source" to str(explanation.outcome.source),
                "prototypes" to num(models.prototypeCount),
                "examples" to num(models.exampleCount),
            )
        }
    }

    private fun countMatches() {
        val rules = repo.categoryRules()
        val counts = ruleMatchCounts(rules, transactions().map { explainTextOf(it.second) })
        rules.filter { counts.getValue(it.id) > 0 }
            .map { obj("keyword" to str(it.keyword), "category" to str(categoryName(it.categoryId)), "count" to num(counts.getValue(it.id))) }
            .sortedBy { it.toString() }
            .forEach(matchCounts::add)
    }

    // ---------------------------------------------------------------- Dashboard

    private fun changeSeries() {
        repo.setRecurringOverride(Recurring.merchantKey("Vermieter Immobilien"), "Miete", false)
        repo.setRecurringOverride(Recurring.merchantKey("Stadtwerke Musterstadt"), null, true)
        repo.addManualRecurring("Verein", null, "YEARLY", -6000, LocalDate.of(2027, 1, 15))
    }

    private fun dashboards() {
        val periods = listOf(
            "initial" to null,
            "all" to DashboardPeriod.allTime,
            "last3" to DashboardPeriod.of(PeriodKind.LAST_3M),
            "last12" to DashboardPeriod.of(PeriodKind.LAST_12M),
            "yearToDate" to DashboardPeriod.of(PeriodKind.YEAR_TO_DATE),
            "2025" to DashboardPeriod.ofYear(2025),
            "2025-06" to DashboardPeriod.ofMonth(YearMonth.of(2025, 6)),
            "2026-10" to DashboardPeriod.ofMonth(YearMonth.of(2026, 10)),
        )
        listOf(null, profile).forEach { owner -> periods.mapTo(dashboards) { (name, period) -> dashboard(name, period, owner) } }
    }

    /** Repeats what `DashboardScreen` computes. */
    private fun dashboard(name: String, requested: DashboardPeriod?, owner: String?): JsonObject {
        val shown = repo.accounts().filter { account -> owner == null || repo.profilesForAccount(account.id).any { it.id == owner } }
        val kinds = repo.categories().associate { it.id to it.kind }
        val txns = shown.flatMap { repo.transactions(it.id) }
            .map { AnalyticsTxn(it.amountCents, LocalDate.ofEpochDay(it.bookingDate), it.categoryId, it.categoryId?.let(kinds::get), it.counterparty) }
        val period = requested ?: DashboardPeriod.ofMonth(YearMonth.from(txns.maxOf { it.date }))
        val selected = txns.inPeriod(period.resolve(TODAY))
        val totals = Analytics.incomeExpense(selected)
        val expected = period.selectedMonth?.takeIf { totals.incomeCents == 0L }?.let { month ->
            txns.filter { it.categoryId == CAT_SALARY && it.amountCents > 0 && YearMonth.from(it.date) < month }
                .groupBy { YearMonth.from(it.date) }.maxByOrNull { it.key }?.value?.sumOf { it.amountCents }
        }
        val slices = donutSlices(Analytics.spendingByCategory(selected))
        val monthly = Analytics.monthlyCashflow(txns)
        return obj(
            "period" to str(name),
            "owned" to bool(owner != null),
            "netWorth" to num(shown.sumOf { repo.currentBalanceCents(it.id) ?: 0L }),
            "income" to num(expected ?: totals.incomeCents),
            "expense" to num(totals.expenseCents),
            "net" to num((expected ?: totals.incomeCents) - totals.expenseCents),
            "isExpected" to bool(expected != null),
            "slices" to JsonArray(
                slices.map { slice ->
                    val rows = spendingRows(selected, slice.categoryIds.toSet())
                    obj(
                        "categories" to JsonArray(slice.categoryIds.map { str(categoryName(it)) }),
                        "amount" to num(slice.amountCents),
                        "rows" to JsonArray(rows.map { str("${it.date} ${it.amountCents}") }),
                    )
                },
            ),
            "cashFlow" to JsonArray(monthly.takeLast(12).map { str("%d-%02d %d %d".format(it.year, it.month, it.incomeCents, it.expenseCents)) }),
            "peak" to num(monthly.maxOf { maxOf(it.incomeCents, it.expenseCents) }),
            *forecast(txns, shown.sumOf { repo.currentBalanceCents(it.id) ?: 0L }),
        )
    }

    private fun forecast(txns: List<AnalyticsTxn>, netWorth: Long): Array<Pair<String, JsonElement>> {
        val detected = Recurring.detect(txns, asOf = TODAY)
        val overrides = repo.recurringOverrides()
        val order = compareByDescending<RecurringSeries> { it.isActive }.thenByDescending { abs(it.typicalAmountCents) }
        val (hidden, visible) = detected.filter { it.worthListing(TODAY) }.partition { overrides[it.merchantKey]?.hidden == true }
        val listed = (visible + repo.manualRecurring().map { it.toSeries() }).sortedWith(order)
        val fixed = Recurring.monthlyFixed(listed)
        val variable = Recurring.variableMonthlySpending(txns, detected)
        val months = Recurring.forecast(listed, TODAY.withDayOfMonth(1).plusMonths(1), months = 6)
        var running = netWorth
        val points = months.mapIndexed { index, month ->
            running += month.netCents - variable.meanCents
            val halfWidth = (variable.stdDevCents * sqrt((index + 1).toDouble())).roundToLong()
            str("%d-%02d %d %d %d".format(month.year, month.month, running, running - halfWidth, running + halfWidth))
        }
        fun series(it: RecurringSeries): JsonElement {
            val change = it.amountChange?.let { "${it.previousCents}>${it.currentCents}@${it.since}" }
            val label = overrides[it.merchantKey]?.label ?: it.label
            return str(listOf(label, categoryName(it.categoryId), it.cadence, it.typicalAmountCents, it.nextExpectedDate, it.lastDate, it.isActive, change).joinToString("|"))
        }
        return arrayOf(
            "recurring" to JsonArray(listed.map(::series)),
            "hidden" to JsonArray(hidden.sortedWith(order).map(::series)),
            "fixed" to str("${fixed.incomeCents} ${fixed.expenseCents}"),
            "variable" to str("${variable.meanCents} ${variable.stdDevCents} ${variable.sampleMonths}"),
            "projection" to JsonArray(points),
        )
    }
}

private val TODAY: LocalDate = LocalDate.of(2026, 10, 20)

// ---------------------------------------------------------------- Statements

/** A row of a statement; the amount is negative for money out. */
private data class Row(val date: LocalDate, val amountCents: Long, val party: String, val purpose: String)

private fun months() = generateSequence(YearMonth.of(2025, 1)) { it.plusMonths(1) }.takeWhile { it <= YearMonth.of(2026, 9) }

private fun giroRows(): List<Row> {
    val random = Random(7)
    fun amount(from: Int, to: Int) = -(from + random.nextInt(to - from)).toLong()
    val rows = months().toList().flatMapIndexed { index, month ->
        val monthly = listOf(
            Row(month.atDay(1), if (index < 9) -85_000 else -92_000, "Vermieter Immobilien", "Miete $month"),
            Row(month.atDay(2), -1_399, "NETFLIX International", "Abo"),
            Row(month.atDay(3), amount(2_000, 9_000), "REWE Markt ${index % 4}", "Kartenzahlung"),
            Row(month.atDay(9), amount(1_000, 5_000), "EDEKA Center", "Kartenzahlung"),
            Row(month.atDay(12), -2_900, "Kletterhalle Nordwand", "Monatsbeitrag"),
            Row(month.atDay(15), amount(1_500, 6_000), listOf("Restaurant Bella Italia", "Trattoria Napoli", "Doenerhaus Karlsruhe")[index % 3], "Kartenzahlung"),
            Row(month.atDay(18), amount(1_000, 12_000), listOf("AMAZON.de", "Unbekannt GmbH", "Hofladen Sonnenfeld", "Schreinerei Holz", "Tierarzt Dr. Pfote")[index % 5], "Rechnung ${1000 + index}"),
            Row(month.atDay(20), -20_000, "Max Mustermann", "Sparen Übertrag Tagesgeld"),
            Row(month.atDay(28), if (index < 12) 280_000 else 295_000, "Arbeitgeber GmbH", "Lohn/Gehalt $month"),
        )
        val quarterly = Row(month.atDay(5), -18_000, "Stadtwerke Musterstadt", "Abschlag Strom")
        if (index % 3 == 0) monthly + quarterly else monthly
    }
    val single = listOf(
        Row(LocalDate.of(2025, 4, 22), 2_499, "AMAZON.de", "Rueckerstattung Bestellung"),
        Row(LocalDate.of(2025, 8, 11), 7_350, "Techniker Krankenkasse", "Erstattung Zahnarzt"),
        Row(LocalDate.of(2026, 2, 14), -5_000, "Hans Meier", "Danke; für \"alles\""),
        Row(LocalDate.of(2026, 5, 23), 4_000, "Hofladen Sonnenfeld", "Pfand Rückgabe"),
        // Also in the PDF statement, worded differently.
        Row(LocalDate.of(2026, 10, 2), -1_234, "Baeckerei Muster", "Brot"),
    )
    return (rows + single).sortedByDescending { it.date }
}

private fun savingsRows(): List<Row> = months().toList().flatMap { month ->
    listOf(Row(month.atDay(20), 20_000, "Max Mustermann", "Sparen Übertrag Tagesgeld")) +
        if (month.monthValue == 12) listOf(Row(month.atDay(31), 1_476, "DKB", "Zinsen"), Row(month.atDay(30), -390, "DKB", "Kapitalertragsteuer auf Zinsen")) else emptyList()
}.sortedByDescending { it.date }

private fun giroCsv(product: String, rows: List<Row>) = buildString {
    append("\"$product\";\"DE00000000000000000000\"\n\n\"Kontostand vom 20.09.2026:\";\"4.321,09 €\"\n\"\"\n")
    append(
        listOf(
            "Buchungsdatum", "Wertstellung", "Status", "Zahlungspflichtige*r", "Zahlungsempfänger*in", "Verwendungszweck",
            "Umsatztyp", "IBAN", "Betrag (€)", "Gläubiger-ID", "Mandatsreferenz", "Kundenreferenz",
        ).joinToString(";", postfix = "\n") { "\"$it\"" },
    )
    rows.forEach { row ->
        val (payer, payee) = if (row.amountCents < 0) "Max Muster" to row.party else row.party to "Max Muster"
        val direction = if (row.amountCents < 0) "Ausgang" else "Eingang"
        val fields = listOf(shortDate(row.date), shortDate(row.date), "Gebucht", payer, payee, row.purpose, direction, "DE00", csvAmount(row.amountCents), "", "", "")
        append(fields.joinToString(";", postfix = "\n") { "\"" + it.replace("\"", "\"\"") + "\"" })
    }
}

private fun visaCsv() = buildString {
    append("\"Karte\";\"Visa Kreditkarte\";\"0000 •••• •••• 0000\"\n\"\"\n\"Saldo vom 07.08.2026:\";\"-263,58 EUR\"\n\"\"\n")
    append("\"Belegdatum\";\"Wertstellung\";\"Status\";\"Beschreibung\";\"Umsatztyp\";\"Betrag (€)\";\"Fremdwährungsbetrag\"\n")
    listOf(
        Row(LocalDate.of(2026, 8, 3), -7_265, "SPOTIFY AB", "Onlinezahlung"),
        Row(LocalDate.of(2026, 7, 28), -4_410, "SHELL Tankstelle", "Im Geschäft"),
        Row(LocalDate.of(2026, 7, 22), 15_000, "Ausgleich Kreditkarte", ""),
        Row(LocalDate.of(2026, 7, 4), -1_999, "FRESSNAPF 123", "Im Geschäft"),
    ).forEach { append("\"${shortDate(it.date)}\";\"${shortDate(it.date)}\";\"Gebucht\";\"${it.party}\";\"${it.purpose}\";\"${csvAmount(it.amountCents)}\";\"\"\n") }
}

private fun depotCsv() = """
    Depotübersicht vom 07.08.2026 21:28
    Kunde;Max Muster

    Depotnummer;0000000000

    ISIN;Wertpapiername;Stück/Nominale;Einheitskennzeichen;Einstandskurs;Währung;Einstandswert;Währung;Bewertungskurs;Währung;Zeit;Handelsplatz;Kurswert;Währung;Gewinn/Verlust;Währung;Gewinn/Verlust (%)
    US0000000001;MUSTER CORP DL-,01;10;Stück;150,00;EUR;1.500,00;EUR;173,00;EUR;21:28 Uhr;Direkthandel;1.730,00;EUR;230,00;EUR;15,33%
    IE0000000002;MUSTER WORLD ETF;5,5000;Stück;90,00;EUR;495,00;EUR;;;21:28 Uhr;Direkthandel;660,00;;165,00;EUR;33,33%
    "";;;;;Depot-Gesamtwert;1.995,00;EUR;;;;;2.390,00;EUR;395,00;EUR;19,80%
""".trimIndent()

private fun shortDate(date: LocalDate) = "%02d.%02d.%02d".format(date.dayOfMonth, date.monthValue, date.year % 100)

// ---------------------------------------------------------------- JSON

private fun obj(vararg fields: Pair<String, JsonElement>) = JsonObject(linkedMapOf(*fields))
private fun str(text: String?): JsonPrimitive = if (text == null) JsonNull else JsonPrimitive(text)
private fun num(number: Number): JsonPrimitive = JsonPrimitive(number)
private fun bool(value: Boolean): JsonPrimitive = JsonPrimitive(value)
