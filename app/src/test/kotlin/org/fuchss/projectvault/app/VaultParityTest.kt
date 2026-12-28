package org.fuchss.projectvault.app

import java.io.File
import java.io.OutputStream
import java.io.PrintStream
import java.sql.Connection
import java.sql.DriverManager
import java.sql.ResultSet
import java.time.LocalDate
import java.time.YearMonth
import java.util.logging.LogManager
import kotlin.math.abs
import kotlin.math.roundToLong
import kotlin.math.sqrt
import kotlin.test.Test
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.fuchss.projectvault.analytics.Analytics
import org.fuchss.projectvault.analytics.AnalyticsTxn
import org.fuchss.projectvault.analytics.Recurring
import org.fuchss.projectvault.analytics.RecurringSeries
import org.fuchss.projectvault.classification.DjlEmbedder
import org.fuchss.projectvault.classification.Embedder
import org.fuchss.projectvault.classification.NoopEmbedder
import org.fuchss.projectvault.data.Vault
import org.fuchss.projectvault.data.VaultManager
import org.fuchss.projectvault.data.VaultRepository
import org.fuchss.projectvault.data.db.Account
import org.fuchss.projectvault.data.db.Holding
import org.fuchss.projectvault.imports.BankCatalog
import org.fuchss.projectvault.model.AccountType
import org.fuchss.projectvault.model.Bank
import org.junit.Assume.assumeTrue

/**
 * The Kotlin half of `scripts/vault-parity.sh`, which compares both apps on copies of a real vault.
 * It writes what this app reads and decides as JSON; `crates/engine/tests/vault_parity` compares.
 *
 * The vault is private. The JSON goes to a temporary folder that the script deletes. Nothing may be
 * printed, and a failure only names the type of the exception and the line of code.
 */
class VaultParityTest {

    @Test
    fun `write what Kotlin reads and decides`() = masked("before") { folder ->
        folder.writeJson("untouched.json", databaseContent(File(folder, "untouched.pvault")))

        val today = LocalDate.parse(System.getenv("PROJECT_VAULT_PARITY_TODAY"))
        openVault(File(folder, "read.pvault")) { repo ->
            Categorizer(repo).ensureSeeded()
            folder.writeJson("read.json", storedData(repo) + ParityResults(repo, folder, today).all())
        }
        folder.writeJson("read-tables.json", databaseContent(File(folder, "read.pvault")))

        val model = DjlEmbedder()
        check(model.available())
        listOf("kept" to NoopEmbedder, "kept-model" to model, "fresh" to NoopEmbedder, "fresh-model" to model)
            .forEach { (name, embedder) -> classifyAgain(folder, name, embedder) }

        val statements = System.getenv("PROJECT_VAULT_PARITY_STATEMENTS") ?: return@masked
        val files = supportedStatements(File(statements), folder)
        folder.writeJson("statements.json", mapOf("files" to files))
        importInto(File(folder, "first-kotlin.pvault"), files, folder, "first-kotlin.json")
    }

    @Test
    fun `write what Kotlin reads from the vaults of Rust`() = masked("after") { folder ->
        val rust = File(folder, "../rust")
        val opened = File(rust, "read.pvault")
        folder.writeJson("rust-read-tables.json", databaseContent(opened))
        folder.writeJson("rust-kept-tables.json", databaseContent(File(rust, "kept.pvault")))

        val today = LocalDate.parse(System.getenv("PROJECT_VAULT_PARITY_TODAY"))
        openVault(File(rust, "kept.pvault")) { repo ->
            Categorizer(repo).ensureSeeded()
            folder.writeJson("rust-kept.json", storedData(repo) + ParityResults(repo, folder, today).all())
        }

        if (System.getenv("PROJECT_VAULT_PARITY_STATEMENTS") == null) return@masked
        val files = Json.parseToJsonElement(File(folder, "statements.json").readText()).jsonObject.getValue("files") as JsonArray
        importInto(File(rust, "first-rust.pvault"), files, folder, "second-kotlin.json")
    }

    private fun masked(phase: String, body: (File) -> Unit) {
        val folder = System.getenv("PROJECT_VAULT_PARITY_DIR")?.let { File(it, "kotlin") }
        assumeTrue("only for scripts/vault-parity.sh", folder != null && System.getenv("PROJECT_VAULT_PARITY_PHASE") == phase)
        // PDFBox logs, and Gradle keeps what a test prints.
        LogManager.getLogManager().reset()
        System.setProperty("org.slf4j.simpleLogger.defaultLogLevel", "off")
        val (out, err) = System.out to System.err
        val silent = PrintStream(OutputStream.nullOutputStream())
        System.setOut(silent)
        System.setErr(silent)
        val failure = runCatching { body(folder!!) }.exceptionOrNull()
        System.setOut(out)
        System.setErr(err)
        if (failure != null) {
            val place = failure.stackTrace.firstOrNull { it.className.startsWith("org.fuchss") }
            File(folder!!, "failure.txt").writeText("${failure.javaClass.simpleName} at ${place?.fileName}:${place?.lineNumber}\n")
        }
        check(failure == null) { "the parity dump failed" }
    }
}

private fun <T> openVault(file: File, body: (VaultRepository) -> T): T = VaultManager.open(file).useRepository(body)

private fun <T> Vault.useRepository(body: (VaultRepository) -> T): T = use { body(VaultRepository(it)) }

private fun File.writeJson(name: String, sections: Map<String, JsonElement>) =
    File(this, name).writeText(JsonObject(sections).toString())

// ---------------------------------------------------------------- The database itself

/** Every table row by row, read without either app, and what SQLite says about the file. */
private fun databaseContent(file: File): Map<String, JsonElement> =
    DriverManager.getConnection("jdbc:sqlite:${file.absolutePath}").use { connection ->
        val tables = connection.rows("SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%' ORDER BY name")
            .map { it.getValue("name").jsonPrimitive.content }
        tables.associateWith { table -> JsonArray(connection.rows("SELECT * FROM $table ORDER BY rowid")) } +
            mapOf(
                "integrity_check" to JsonArray(connection.rows("PRAGMA integrity_check")),
                "foreign_key_check" to JsonArray(connection.rows("PRAGMA foreign_key_check").map { obj("table" to it.getValue("table")) }),
            )
    }

private fun Connection.rows(sql: String): List<JsonObject> = createStatement().use { statement ->
    statement.executeQuery(sql).use { rows ->
        generateSequence { if (rows.next()) row(rows) else null }.toList()
    }
}

private fun row(rows: ResultSet): JsonObject {
    val columns = 1..rows.metaData.columnCount
    return JsonObject(
        columns.associate { column ->
            val value = when (val value = rows.getObject(column)) {
                null -> JsonNull
                is Number -> JsonPrimitive(value)
                else -> JsonPrimitive(value.toString())
            }
            rows.metaData.getColumnName(column) to value
        },
    )
}

// ---------------------------------------------------------------- What the repository reads

private fun storedData(repo: VaultRepository): Map<String, JsonElement> {
    val accounts = repo.accounts()
    return mapOf(
        "accounts and balances" to items(accounts) { accountItem(repo, it) },
        "profiles" to items(repo.profiles()) { obj("id" to str(it.id), "name" to str(it.name), "color" to str(it.color)) },
        "transactions" to items(accounts.flatMap { repo.transactions(it.id) }) {
            obj(
                "id" to str(it.id), "account" to str(it.accountId), "bookingDate" to day(it.bookingDate), "valueDate" to day(it.valueDate),
                "amount" to num(it.amountCents), "currency" to str(it.currency), "counterparty" to str(it.counterparty),
                "purpose" to str(it.purpose), "bookingType" to str(it.bookingType), "category" to str(it.categoryId),
                "source" to str(it.categorySource), "suggestion" to str(it.suggestedCategoryId), "batch" to str(it.importBatchId),
                "hash" to str(it.dedupHash), "createdAt" to num(it.createdAt),
            )
        },
        "latest holdings" to items(accounts.flatMap { repo.latestHoldings(it.id) }, ::holdingItem),
        "holdings per snapshot" to items(
            accounts.flatMap { account -> repo.valuationDates(account.id).flatMap { repo.holdingsForValuationDate(account.id, it) } },
            ::holdingItem,
        ),
        "snapshots" to JsonArray(accounts.flatMap { snapshotItems(repo, it) }),
        "import batches" to items(accounts.flatMap { repo.batches(it.id) }) {
            obj(
                "id" to str(it.id), "account" to str(it.accountId), "kind" to str(it.kind), "sourceName" to str(it.sourceName),
                "institution" to str(it.institution), "statementNumber" to str(it.statementNumber), "periodStart" to day(it.periodStart),
                "periodEnd" to day(it.periodEnd), "valuationDate" to day(it.valuationDate), "endBalance" to num(it.endBalanceCents),
                "reconciled" to bool(it.reconciled == 1L), "importedAt" to num(it.importedAt), "itemCount" to num(it.itemCount),
            )
        },
        "categories" to items(repo.categories()) {
            obj(
                "id" to str(it.id), "name" to str(it.name), "kind" to str(it.kind.name), "color" to str(it.color),
                "isSystem" to bool(it.isSystem == 1L), "enabled" to bool(it.enabled == 1L),
            )
        },
        "rules after seeding" to items(repo.categoryRules()) {
            obj("keyword" to str(it.keyword), "category" to str(it.categoryId), "priority" to num(it.priority), "source" to str(it.source))
        },
        "suppressed rules" to items(repo.suppressedRules().sortedWith(compareBy({ it.first }, { it.second }))) {
            obj("keyword" to str(it.first), "category" to str(it.second))
        },
        "settings" to items(repo.settings().toSortedMap().toList()) { (key, value) -> obj("key" to str(key), "value" to str(value)) },
        "series changes" to items(repo.recurringOverrides().toSortedMap().values) {
            obj("key" to str(it.merchantKey), "label" to str(it.label), "hidden" to bool(it.hidden))
        },
        "own series" to items(repo.manualRecurring()) {
            obj(
                "id" to str(it.id), "label" to str(it.label), "category" to str(it.categoryId), "cadence" to str(it.cadence),
                "amount" to num(it.amountCents), "nextDate" to str(it.nextDate.toString()),
            )
        },
    )
}

private fun accountItem(repo: VaultRepository, account: Account) = obj(
    "id" to str(account.id), "name" to str(account.name), "type" to str(account.type.name), "currency" to str(account.currency),
    "institution" to str(account.institution), "iban" to str(account.iban), "liveQuotes" to bool(account.liveQuotes == 1L),
    "balance" to num(repo.currentBalanceCents(account.id)), "netFlow" to num(repo.netFlowCents(account.id)),
    "transactions" to num(repo.transactionCount(account.id)), "uncategorized" to num(repo.uncategorizedCount(account.id)),
    "owners" to strings(repo.profilesForAccount(account.id).map { it.id }),
    "canImport" to bool(ImportSupport.isSupported(account)),
)

private fun holdingItem(holding: Holding) = obj(
    "id" to str(holding.id), "account" to str(holding.accountId), "batch" to str(holding.importBatchId), "isin" to str(holding.isin),
    "wkn" to str(holding.wkn), "name" to str(holding.name), "quantity" to str(holding.quantity), "price" to str(holding.priceText),
    "value" to num(holding.marketValueCents), "currency" to str(holding.currency), "date" to day(holding.valuationDate),
    "quoteAt" to num(holding.quoteAt),
)

private fun snapshotItems(repo: VaultRepository, account: Account): List<JsonElement> {
    val live = repo.liveValuationDates(account.id)
    val statements = repo.statementValuationDates(account.id)
    return repo.valuationDates(account.id).map {
        obj("account" to str(account.id), "date" to day(it), "isLive" to bool(it in live), "isStatement" to bool(it in statements))
    }
}

// ---------------------------------------------------------------- Classification

/** Re-runs the classification; the `fresh` runs drop the stored suggestions first, so all are made anew. */
private fun classifyAgain(folder: File, name: String, embedder: Embedder) = openVault(File(folder, "$name.pvault")) { repo ->
    val categorizer = Categorizer(repo, embedder).apply { ensureSeeded() }
    if (name.startsWith("fresh")) {
        repo.accounts().flatMap { repo.transactions(it.id) }.forEach { repo.clearSuggestion(it.id) }
    }
    val candidates = categorizer.reclassifyCandidateCount(ReclassifyScope.ALL_EXCEPT_MANUAL)
    val open = categorizer.reclassifyCandidateCount(ReclassifyScope.UNCATEGORIZED)
    val result = categorizer.reclassify(ReclassifyScope.ALL_EXCEPT_MANUAL)
    val counts = obj(
        "candidates" to num(candidates), "uncategorized" to num(open), "cleared" to num(result.cleared),
        "committed" to num(result.committed), "suggested" to num(result.suggested),
    )
    val decisions = items(repo.accounts().flatMap { repo.transactions(it.id) }) {
        obj("id" to str(it.id), "category" to str(it.categoryId), "source" to str(it.categorySource), "suggestion" to str(it.suggestedCategoryId))
    }
    folder.writeJson("$name.json", mapOf("counts" to JsonArray(listOf(counts)), "decisions" to decisions))
}

// ---------------------------------------------------------------- Results

/** What the screens show, computed as they do. */
private class ParityResults(private val repo: VaultRepository, private val folder: File, private val today: LocalDate) {
    private val accounts = repo.accounts()
    private val kinds = repo.categories().associate { it.id to it.kind }
    private val txns = accounts.flatMap { repo.transactions(it.id) }
    private val owners = listOf(null) + repo.profiles().map { it.id }

    fun all(): Map<String, JsonElement> {
        val dashboards = owners.map(::dashboard)
        fun section(name: String) = name to JsonArray(dashboards.flatMap { it.getValue(name) })
        return listOf(
            "periods with data", "totals per period", "spending by category", "cash flow", "recurring series", "hidden series",
            "fixed costs", "variable spending", "forecast",
        ).associate(::section) + mapOf(
            "review inbox" to reviewInbox(),
            "rule match counts" to matchCounts(),
            "csv export" to csvExport(),
            "explanations" to explanations(),
        )
    }

    private fun dashboard(owner: String?): Map<String, List<JsonElement>> {
        val shown = accounts.filter { account -> owner == null || repo.profilesForAccount(account.id).any { it.id == owner } }
        val rows = shown.flatMap { repo.transactions(it.id) }
            .map { AnalyticsTxn(it.amountCents, LocalDate.ofEpochDay(it.bookingDate), it.categoryId, it.categoryId?.let(kinds::get), it.counterparty) }
        if (rows.isEmpty()) return emptyMap<String, List<JsonElement>>().withDefault { emptyList() }
        val netWorth = shown.sumOf { repo.currentBalanceCents(it.id) ?: 0L }
        val years = rows.map { it.date.year }.distinct().sortedDescending()
        val months = rows.map { YearMonth.from(it.date) }.distinct().sortedDescending()
        val periods = listOf("initial" to DashboardPeriod.ofMonth(months.first()), "all" to DashboardPeriod.allTime) +
            listOf(PeriodKind.LAST_3M, PeriodKind.LAST_6M, PeriodKind.LAST_12M, PeriodKind.YEAR_TO_DATE).map { it.name to DashboardPeriod.of(it) } +
            years.map { "$it" to DashboardPeriod.ofYear(it) } + months.map { "$it" to DashboardPeriod.ofMonth(it) }
        val monthly = Analytics.monthlyCashflow(rows)
        return mapOf(
            "periods with data" to listOf(obj("years" to JsonArray(years.map(::num)), "months" to strings(months.map { "$it" }))),
            "totals per period" to periods.map { (name, period) -> totals(name, period, rows, netWorth) },
            "spending by category" to periods.flatMap { (name, period) -> slices(name, rows.inPeriod(period.resolve(today))) },
            "cash flow" to monthly.takeLast(12).map {
                obj("month" to str("%d-%02d".format(it.year, it.month)), "income" to num(it.incomeCents), "expense" to num(it.expenseCents))
            } + obj("peak" to num(monthly.maxOf { maxOf(it.incomeCents, it.expenseCents) })),
        ) + forecast(rows, netWorth)
    }

    private fun totals(name: String, period: DashboardPeriod, rows: List<AnalyticsTxn>, netWorth: Long): JsonObject {
        val totals = Analytics.incomeExpense(rows.inPeriod(period.resolve(today)))
        val expected = period.selectedMonth?.takeIf { totals.incomeCents == 0L }?.let { month ->
            rows.filter { it.categoryId == CAT_SALARY && it.amountCents > 0 && YearMonth.from(it.date) < month }
                .groupBy { YearMonth.from(it.date) }.maxByOrNull { it.key }?.value?.sumOf { it.amountCents }
        }
        val income = expected ?: totals.incomeCents
        return obj(
            "period" to str(name), "netWorth" to num(netWorth), "income" to num(income), "expense" to num(totals.expenseCents),
            "net" to num(income - totals.expenseCents), "isExpected" to bool(expected != null),
        )
    }

    private fun slices(period: String, selected: List<AnalyticsTxn>): List<JsonElement> =
        donutSlices(Analytics.spendingByCategory(selected)).map { slice ->
            obj(
                "period" to str(period), "categories" to strings(slice.categoryIds), "amount" to num(slice.amountCents),
                "rows" to items(spendingRows(selected, slice.categoryIds.toSet())) { obj("date" to str("${it.date}"), "amount" to num(it.amountCents)) },
            )
        }

    private fun forecast(rows: List<AnalyticsTxn>, netWorth: Long): Map<String, List<JsonElement>> {
        val detected = Recurring.detect(rows, asOf = today)
        val overrides = repo.recurringOverrides()
        val order = compareByDescending<RecurringSeries> { it.isActive }.thenByDescending { abs(it.typicalAmountCents) }
        val (hidden, visible) = detected.filter { it.worthListing(today) }.partition { overrides[it.merchantKey]?.hidden == true }
        val listed = (visible + repo.manualRecurring().map { it.toSeries() }).sortedWith(order)
        val fixed = Recurring.monthlyFixed(listed)
        val variable = Recurring.variableMonthlySpending(rows, detected)
        val hasVariable = variable.sampleMonths > 0
        var running = netWorth
        val flows = Recurring.forecast(listed, today.withDayOfMonth(1).plusMonths(1), months = 6)
        val points = flows.mapIndexed { index, month ->
            running += month.netCents - variable.meanCents
            val halfWidth = (variable.stdDevCents * sqrt((index + 1).toDouble())).roundToLong()
            obj(
                "month" to str("%d-%02d".format(month.year, month.month)), "expected" to num(running),
                "low" to num(running - halfWidth), "high" to num(running + halfWidth),
            )
        }
        fun series(it: RecurringSeries) = obj(
            "key" to str(it.merchantKey), "label" to str(overrides[it.merchantKey]?.label ?: it.label), "detectedLabel" to str(it.label),
            "category" to str(it.categoryId), "cadence" to str(it.cadence.name), "amount" to num(it.typicalAmountCents),
            "nextDate" to str("${it.nextExpectedDate}"), "lastDate" to str("${it.lastDate}"), "isActive" to bool(it.isActive),
            "previousAmount" to num(it.amountChange?.previousCents), "currentAmount" to num(it.amountChange?.currentCents),
            "changedOn" to str(it.amountChange?.since?.toString()),
        )
        return mapOf(
            "recurring series" to listed.map(::series),
            "hidden series" to hidden.sortedWith(order).map(::series),
            "fixed costs" to listOf(obj("income" to num(fixed.incomeCents), "expense" to num(fixed.expenseCents))),
            "variable spending" to listOf(
                obj("mean" to num(variable.meanCents.takeIf { hasVariable }), "deviation" to num(variable.stdDevCents.takeIf { hasVariable }), "months" to num(variable.sampleMonths)),
            ),
            // Rust projects nothing when there is nothing to project.
            "forecast" to points.takeIf { hasVariable || flows.any { it.incomeCents != 0L || it.expenseCents != 0L } }.orEmpty(),
        )
    }

    private fun reviewInbox(): JsonArray {
        val candidates = accounts.filter { it.type != AccountType.DEPOT }.flatMap { repo.transactions(it.id) }
        return JsonArray(
            listOf("NONE", "REVIEW").flatMap { filter ->
                filterTransactions(candidates, "", filter, null, null, null, null, null, TxnSort.DATE_DESC)
                    .map { obj("filter" to str(filter), "id" to str(it.id), "suggestion" to str(it.suggestedCategoryId)) }
            },
        )
    }

    private fun matchCounts(): JsonArray {
        val rules = repo.categoryRules()
        val counts = ruleMatchCounts(rules, txns.map(::explainTextOf))
        return items(rules) { obj("keyword" to str(it.keyword), "category" to str(it.categoryId), "count" to num(counts.getValue(it.id))) }
    }

    /** Line by line, but joined again the lines are the bytes of the file. */
    private fun csvExport(): JsonArray {
        val categories = repo.categories().associateBy { it.id }
        val file = File(folder, "export.csv")
        return JsonArray(
            accounts.flatMap { account ->
                writeCsv(file, exportCsv(exportRowsOf(repo.transactions(account.id), categories) { account.name }))
                file.readText().split("\r\n").map { obj("account" to str(account.id), "line" to str(it)) }
            },
        )
    }

    /** The ids are random, so the first ones are a sample that both sides can find. */
    private fun explanations(): JsonArray {
        val models = Categorizer(repo).buildExplainModels()
        val types = accounts.associate { it.id to it.type }
        return items(txns.sortedBy { it.id }.take(200)) {
            explanationItem(models, models.explain(explainTextOf(it), it.amountCents, types.getValue(it.accountId)))
        }
    }

    private fun explanationItem(models: ExplainModels, explanation: ClassificationExplanation): JsonObject {
        val statistical = explanation.statistical.explanation
        return obj(
            "kinds" to strings(explanation.allowedKinds.map { it.name }.sorted()),
            "accountDefault" to str(explanation.accountTypeDefault?.categoryId),
            "rules" to items(explanation.rules) {
                obj(
                    "keyword" to str(it.rule.keyword), "category" to str(it.rule.categoryId), "priority" to num(it.rule.priority),
                    "source" to str(it.rule.source.name), "position" to num(it.index), "verdict" to str(it.verdict.name),
                )
            },
            "statisticalState" to str(explanation.statistical.state.name),
            "statisticalDecision" to str(statistical?.decision?.categoryId),
            "confidence" to num(statistical?.decision?.confidence),
            "scores" to items(statistical?.scores.orEmpty()) {
                obj("category" to str(it.categoryId), "logScore" to num(it.logScore), "share" to num(it.share), "fits" to bool(it.admissible))
            },
            "words" to items(statistical?.tokens.orEmpty()) {
                obj("word" to str(it.token), "weight" to num(it.weight), "towardWinner" to num(it.towardWinner), "lift" to num(it.lift))
            },
            "unknownWords" to strings(statistical?.unknownTokens.orEmpty()),
            "embeddingState" to str(explanation.embedding.state.name),
            "strength" to num(explanation.merge.statistical?.second?.toDouble()),
            "merge" to str(explanation.merge.verdict.name),
            "outcome" to str(explanation.outcome.kind.name),
            "category" to str(explanation.outcome.categoryId),
            "source" to str(explanation.outcome.source.takeIf { explanation.outcome.kind == OutcomeKind.COMMITTED }),
            "prototypes" to num(models.prototypeCount),
            "examples" to num(models.exampleCount),
        )
    }
}

// ---------------------------------------------------------------- Statements

/** Which file is read as a statement of which bank and account type; the others are listed too. */
private fun supportedStatements(statements: File, folder: File): JsonArray =
    VaultManager.create(File(folder, "supported.pvault")).useRepository { repo ->
        val imports = ImportService(repo)
        val accounts = Bank.entries.flatMap { bank ->
            // Tagesgeld uses the templates of a Giro account.
            listOf(AccountType.GIRO, AccountType.KREDITKARTE, AccountType.DEPOT)
                .filter { BankCatalog.isSupported(bank, ImportSupport.kindFor(it)) }
                .map { repo.account(repo.addAccount("$bank $it", it, institution = bank.name))!! }
        }
        val files = statements.listFiles { file -> file.isFile && file.extension.lowercase() in setOf("pdf", "csv") }!!.sorted()
        JsonArray(
            files.flatMap { file ->
                accounts.map { account ->
                    val isSupported = runCatching { imports.preview(account, file) }.isSuccess
                    obj("path" to str(file.path), "bank" to str(account.institution), "type" to str(account.type.name), "isSupported" to bool(isSupported))
                }
            },
        )
    }

/**
 * Imports every supported file twice: into an account of its own, and into one account per bank and
 * type that all files share. The accounts are found by name, so a second import reaches the same ones.
 */
private fun importInto(vault: File, files: JsonArray, folder: File, result: String) {
    val opened = if (vault.exists()) VaultManager.open(vault) else VaultManager.create(vault)
    opened.useRepository { repo ->
        Categorizer(repo).ensureSeeded()
        val imports = ImportService(repo)
        val supported = files.withIndex().filter { (_, file) -> file.jsonObject.getValue("isSupported").jsonPrimitive.content == "true" }
        val entries = supported.flatMap { (index, file) ->
            fun text(name: String) = file.jsonObject.getValue(name).jsonPrimitive.content
            listOf("file $index", "all ${text("bank")} ${text("type")}").map { name ->
                val account = repo.accounts().firstOrNull { it.name == name }
                    ?: repo.account(repo.addAccount(name, AccountType.valueOf(text("type")), institution = text("bank")))!!
                val before = entryCount(repo, account.id)
                imports.commit(account.id, imports.preview(account, File(text("path"))))
                obj("account" to str(name), "added" to num(entryCount(repo, account.id) - before), "entries" to num(entryCount(repo, account.id)))
            }
        }
        folder.writeJson(result, mapOf("imports" to JsonArray(entries)))
    }
}

/** The transactions and positions of an account. */
private fun entryCount(repo: VaultRepository, account: String): Long =
    repo.transactionCount(account) + repo.valuationDates(account).sumOf { repo.holdingsForValuationDate(account, it).size }

// ---------------------------------------------------------------- JSON

private fun obj(vararg fields: Pair<String, JsonElement>) = JsonObject(linkedMapOf(*fields))
private fun str(text: String?): JsonPrimitive = if (text == null) JsonNull else JsonPrimitive(text)
private fun num(number: Number?): JsonPrimitive = if (number == null) JsonNull else JsonPrimitive(number)
private fun bool(value: Boolean): JsonPrimitive = JsonPrimitive(value)
private fun day(epochDay: Long?): JsonPrimitive = str(epochDay?.let { LocalDate.ofEpochDay(it).toString() })
private fun strings(values: List<String?>) = JsonArray(values.map(::str))
private fun <T> items(values: Iterable<T>, item: (T) -> JsonElement) = JsonArray(values.map(item))
