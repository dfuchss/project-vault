package org.fuchss.projectvault.imports

import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import org.fuchss.projectvault.imports.ReferenceJson.date
import org.fuchss.projectvault.imports.ReferenceJson.lines
import org.fuchss.projectvault.imports.ReferenceJson.obj
import org.fuchss.projectvault.imports.ReferenceJson.str
import org.fuchss.projectvault.imports.parse.GermanFormats
import org.fuchss.projectvault.imports.pdf.PdfTextExtractor
import org.junit.Assume.assumeTrue
import java.io.File
import java.nio.charset.Charset
import java.time.LocalDate
import kotlin.test.Test

/**
 * Writes the results of this module as the reference the Rust port is tested against. Synthetic
 * data only. Run:
 * `WRITE_GOLDEN=true ./gradlew :core:import:test --tests '*GoldenExportTest*'`.
 */
class GoldenExportTest {

    private val fixtures = File("../../fixtures")

    @Test
    fun `write the golden file`() {
        assumeTrue("set WRITE_GOLDEN=true to regenerate", System.getenv("WRITE_GOLDEN") == "true")
        val sections = linkedMapOf(
            "transactions" to transactions(),
            "germanFormats" to NUMBERS_AND_DATES.map(::germanFormats),
            "csv" to CSV_FILES.map { (name, text) -> csv(name, text) },
            "pdf" to pdfs(),
        )
        // One case per line keeps the diffs readable.
        val json = sections.entries.joinToString(",\n", "{\n", "\n}\n") { (name, cases) ->
            cases.joinToString(",\n", "\"$name\": [\n", "\n]")
        }
        fixtures.resolve("golden/import.json").apply { parentFile.mkdirs() }.writeText(json)
    }

    private fun transactions(): List<JsonElement> {
        val booking = LocalDate.of(2026, 8, 7)
        val texts = TEXTS.map { ParsedTransaction(booking, booking.minusDays(1), -2784, it, it, it) }
        val empty = ParsedTransaction(booking, null, 100, null, "", "")
        val old = ParsedTransaction(LocalDate.of(1969, 12, 30), null, 0, " ", "alt", "alt", "Typ")
        return (texts + empty + old).map(ReferenceJson::transaction)
    }

    private fun germanFormats(text: String) = obj(
        "input" to str(text),
        "isAmount" to JsonPrimitive(GermanFormats.isAmount(text)),
        "isCurrencyAmount" to JsonPrimitive(GermanFormats.isCurrencyAmount(text)),
        "amountCents" to JsonPrimitive(runCatching { GermanFormats.amountToCents(text) }.getOrNull()),
        "currencyAmountCents" to JsonPrimitive(runCatching { GermanFormats.currencyAmountToCents(text) }.getOrNull()),
        "decimal" to str(runCatching { GermanFormats.decimal(text).toPlainString() }.getOrNull()),
        "date" to date(GermanFormats.findDate(text)),
    )

    private fun csv(name: String, text: String): JsonObject {
        val charset = if (name.endsWith("latin1")) "ISO-8859-1" else "UTF-8"
        val file = File.createTempFile("golden", ".csv")
        try {
            file.writeBytes(text.toByteArray(Charset.forName(charset)))
            return obj("name" to str(name), "charset" to str(charset), "text" to str(text), "parsed" to ReferenceJson.parsed(file))
        } finally {
            file.delete()
        }
    }

    private fun pdfs(): List<JsonElement> = SyntheticPdfs.all.map { (name, write) ->
        val file = fixtures.resolve("pdf/$name")
        file.parentFile.mkdirs()
        write(file)
        val parsed = ReferenceJson.parsed(file).filterKeys { it != "lines" }
        obj("file" to str(name), "lines" to lines(PdfTextExtractor.extract(file)), "parsed" to JsonObject(parsed))
    }

    private companion object {
        val TEXTS = listOf(
            "REWE Markt",
            "  rewe   markt ",
            "Müller Straße 5", // composed umlaut, sharp s
            "Mu\u0308ller Strasse 5", // decomposed umlaut
            "a\u00A0b", // no-break space
            "\u00A0a\u00A0",
            "a\tb\r\nc",
            "a\u0085b\u0085",
            "\u001Ca\u001F",
            "\u2003weit\u2003",
            "ŉ ǰ ﬁ İ ı ς",
            "€ – „x“ 😀",
            "",
        )

        val NUMBERS_AND_DATES = listOf(
            "3.482,91", "-38,45", "+38,45", "275,00", "58.213,40", "1.234.567,89", "2.884,50 -", "275,00 +", "- 5,00", "-5,00-",
            "1,2537", "1,738204", "3471", "0,005", "-0,005", "12,3", ",50", "5,", "1234,56", "12.34,56", "1 234,56", "\u00A07,00\u00A0",
            "1.056,58 EUR", "109,2466 EUR", "10 USD", "EUR", "5,00EUR ", "2,50000", "1.250", "0,00", "", "-", "abc", "1,2,3", "1_0,00",
            "06.07.2026 Kartenzahlung", "22.06.26", "vom 01.02.2026 bis 28.02.2026", "31.02.2026", "2026-07-05T21:49", "1.2.2026", "00.00.00",
        )

        private const val GIRO_HEADER = "\"Buchungsdatum\";\"Wertstellung\";\"Status\";\"Zahlungspflichtige*r\";\"Zahlungsempfänger*in\";" +
            "\"Verwendungszweck\";\"Umsatztyp\";\"IBAN\";\"Betrag (€)\";\"Gläubiger-ID\";\"Mandatsreferenz\";\"Kundenreferenz\""

        private val GIRO = """
            "Girokonto";"DE00 0000 0000 0000 0000 00"

            "Kontostand vom 07.08.2026:";"3.482,91 €"
            ""
            $GIRO_HEADER
            "07.08.26";"06.08.26";"Gebucht";"ISSUER";"Muster Supermarkt";"Kauf; ""Bio"" Äpfel";"Ausgang";"DE00";"-27,84";"";"";"REF1"
            "06.08.26";"";"gebucht";"Max Muster";"";" Rechnung 42 ";"Ausgang";"DE00";"-58,1";"";"";"REF2"
            "05.08.26";"05.08.26";"Vorgemerkt";"ACME";"Max Muster";"Pending";"Eingang";"DE00";"175";"";"";""
            "01.08.26";"01.08.26";"Gebucht";"Muster GmbH Lohn";"Max Muster";"";"Eingang";"DE00";"3.150";"";"";"REF3"
        """.trimIndent()

        private val VISA = """
            "Karte";"Visa Kreditkarte";"0000 •••• •••• 0000"
            ""
            "Saldo vom 07.08.2026:";"-263,58 EUR"
            ""
            "Belegdatum";"Wertstellung";"Status";"Beschreibung";"Umsatztyp";"Betrag (€)";"Fremdwährungsbetrag"
            "02.08.26";"03.08.26";"Gebucht";"Muster Shop GmbH";"Onlinezahlung";"-72,65";""
            "22.07.26";"";"Gebucht";"Ausgleich Kreditkarte";"";"1.845,20";""
            "20.07.26";"21.07.26";"Vorgemerkt";"Pending Shop";"Onlinezahlung";"-14,30";""
        """.trimIndent()

        private val DEPOT = """
            Depotübersicht vom 07.08.2026 21:28
            Kunde;Max Muster

            Depotnummer;0000000000

            ISIN;Wertpapiername;Stück/Nominale;Einheitskennzeichen;Einstandskurs;Währung;Einstandswert;Währung;Bewertungskurs;Währung;Zeit;Handelsplatz;Kurswert;Währung;Gewinn/Verlust;Währung;Gewinn/Verlust (%)
            US0000000001;MUSTER CORP DL-,01;10;Stück;150,00;EUR;1.500,00;EUR;173,00;EUR;21:28 Uhr;Direkthandel;1.730,00;EUR;230,00;EUR;15,33%
            IE0000000002;MUSTER WORLD ETF;5,5000;Stück;90,00;EUR;495,00;EUR;;;21:28 Uhr;Direkthandel;660,00;;165,00;EUR;33,33%
            "";;;;;Depot-Gesamtwert;1.995,00;EUR;;;;;2.390,00;EUR;395,00;EUR;19,80%
        """.trimIndent()

        val CSV_FILES = listOf(
            "giro" to GIRO,
            "giro with BOM and CRLF" to "\uFEFF" + GIRO.replace("\n", "\r\n"),
            "savings" to GIRO.replaceFirst("Girokonto", "Tagesgeld"),
            "giro with an invalid amount" to GIRO.replace("-27,84", "n/a"),
            "visa" to VISA,
            "depot in latin1" to DEPOT,
            "depot with a wrong total" to DEPOT.replace("2.390,00", "2.391,00"),
            "unknown" to "a;b\n1;2",
        )
    }
}
