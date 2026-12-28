package org.fuchss.projectvault.imports

import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import org.fuchss.projectvault.imports.csv.CsvFormat
import org.fuchss.projectvault.imports.pdf.PdfDocument
import org.fuchss.projectvault.imports.pdf.PdfTextExtractor
import java.io.File
import java.time.LocalDate

/** The JSON form of parsed files, as the Rust port (`crates/import/tests/common`) writes it too. */
object ReferenceJson {

    fun lines(document: PdfDocument) = JsonArray(
        document.lines.map { line ->
            obj(
                "y" to JsonPrimitive(line.y),
                "tokens" to JsonArray(
                    line.tokens.map { obj("text" to str(it.text), "x" to JsonPrimitive(it.x), "width" to JsonPrimitive(it.width)) },
                ),
            )
        },
    )

    /** Parses [file] as an account statement, else as a Depot. Errors are reduced to a name. */
    fun parsed(file: File): JsonObject {
        val isCsv = file.extension.equals("csv", ignoreCase = true)
        val csv = if (isCsv) CsvFormat.read(file) else null
        val pdf = if (isCsv) null else PdfTextExtractor.extract(file)
        val statement = outcome {
            val importer = StatementImporter()
            val result = if (csv != null) importer.importCsv(csv) else importer.importDocument(pdf!!)
            obj("statement" to statement(result))
        }
        if (statement["error"] != str("unsupported")) return withLines(statement, pdf)
        val depot = outcome {
            val importer = DepotImporter()
            val result = if (csv != null) importer.importCsv(csv) else importer.importDocument(pdf!!)
            obj("depot" to depot(result))
        }
        return if (depot["error"] == str("unsupported")) depot else withLines(depot, pdf)
    }

    private fun withLines(result: JsonObject, pdf: PdfDocument?) =
        if (pdf == null) result else JsonObject(result + ("lines" to lines(pdf)))

    private fun outcome(parse: () -> JsonObject): JsonObject = try {
        parse()
    } catch (_: UnsupportedStatementException) {
        obj("error" to str("unsupported"))
    } catch (_: Exception) {
        obj("error" to str("failed"))
    }

    private fun statement(result: ImportResult) = with(result.statement) {
        obj(
            "templateId" to str(templateId),
            "kind" to str(kind.name),
            "institution" to str(institution),
            "accountRef" to str(accountRef),
            "iban" to str(iban),
            "statementNumber" to str(statementNumber),
            "periodStart" to date(periodStart),
            "periodEnd" to date(periodEnd),
            "currency" to str(currency),
            "openingBalanceCents" to JsonPrimitive(openingBalanceCents),
            "closingBalanceCents" to JsonPrimitive(closingBalanceCents),
            "transactions" to JsonArray(transactions.map(::transaction)),
            "check" to obj(
                "sumCents" to JsonPrimitive(result.balance.sumCents),
                "computedClosingCents" to JsonPrimitive(result.balance.computedClosingCents),
                "differenceCents" to JsonPrimitive(result.balance.differenceCents),
                "ok" to JsonPrimitive(result.balance.ok),
                "verifiable" to JsonPrimitive(result.balance.verifiable),
            ),
        )
    }

    fun transaction(tx: ParsedTransaction) = obj(
        "bookingDate" to date(tx.bookingDate),
        "valueDate" to date(tx.valueDate),
        "amountCents" to JsonPrimitive(tx.amountCents),
        "counterparty" to str(tx.counterparty),
        "purpose" to str(tx.purpose),
        "rawText" to str(tx.rawText),
        "bookingType" to str(tx.bookingType),
        "contentHash" to str(Dedup.hash(tx)),
        "coarseKey" to str(Dedup.coarseKey(tx.bookingDate, tx.amountCents)),
    )

    private fun depot(result: DepotImportResult) = with(result.statement) {
        obj(
            "templateId" to str(templateId),
            "institution" to str(institution),
            "depotNumber" to str(depotNumber),
            "valuationDate" to date(valuationDate),
            "currency" to str(currency),
            "totalValueCents" to JsonPrimitive(totalValueCents),
            "statedPositionCount" to JsonPrimitive(statedPositionCount),
            "positions" to JsonArray(
                positions.map {
                    obj(
                        "name" to str(it.name),
                        "isin" to str(it.isin),
                        "wkn" to str(it.wkn),
                        "quantity" to str(it.quantity.toPlainString()),
                        "priceText" to str(it.priceText),
                        "marketValueCents" to JsonPrimitive(it.marketValueCents),
                        "currency" to str(it.currency),
                    )
                },
            ),
            "check" to obj(
                "sumOfPositionsCents" to JsonPrimitive(result.check.sumOfPositionsCents),
                "differenceCents" to JsonPrimitive(result.check.differenceCents),
                "positionCountOk" to JsonPrimitive(result.check.positionCountOk),
                "ok" to JsonPrimitive(result.check.ok),
            ),
        )
    }

    fun obj(vararg fields: Pair<String, JsonElement>) = JsonObject(linkedMapOf(*fields))

    fun str(text: String?) = JsonPrimitive(text)

    fun date(date: LocalDate?) = JsonPrimitive(date?.toString())
}
