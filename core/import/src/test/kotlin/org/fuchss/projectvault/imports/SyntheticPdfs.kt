package org.fuchss.projectvault.imports

import org.apache.pdfbox.cos.COSArray
import org.apache.pdfbox.cos.COSDictionary
import org.apache.pdfbox.cos.COSInteger
import org.apache.pdfbox.cos.COSName
import org.apache.pdfbox.pdmodel.PDDocument
import org.apache.pdfbox.pdmodel.PDPage
import org.apache.pdfbox.pdmodel.PDPageContentStream
import org.apache.pdfbox.pdmodel.common.PDRectangle
import org.apache.pdfbox.pdmodel.encryption.AccessPermission
import org.apache.pdfbox.pdmodel.encryption.StandardProtectionPolicy
import org.apache.pdfbox.pdmodel.font.PDFont
import org.apache.pdfbox.pdmodel.font.PDTrueTypeFont
import org.apache.pdfbox.pdmodel.font.PDType0Font
import org.apache.pdfbox.pdmodel.font.PDType1Font
import org.apache.pdfbox.pdmodel.font.Standard14Fonts.FontName
import org.apache.pdfbox.pdmodel.font.encoding.WinAnsiEncoding
import org.apache.pdfbox.pdmodel.graphics.form.PDFormXObject
import org.apache.pdfbox.util.Matrix
import java.io.File

/** Fictional statements in the layouts the templates expect, and PDF features that are easy to get wrong. */
object SyntheticPdfs {

    val all: Map<String, (File) -> Unit> = linkedMapOf(
        "dkb-giro.pdf" to ::giro,
        "dkb-visa.pdf" to ::visa,
        "ing-depot.pdf" to ::depot,
        "quirks.pdf" to ::quirks,
    )

    private fun liberationSans() = PDDocument::class.java
        .getResourceAsStream("/org/apache/pdfbox/resources/ttf/LiberationSans-Regular.ttf")!!

    /** Text at [x] and [y] from the top of an A4 page. */
    private class Canvas(private val content: PDPageContentStream, private val font: PDFont, private val size: Float = 9f) {
        fun at(x: Float, y: Float, text: String, font: PDFont = this.font) = at(x, y, font) { showText(text) }

        /** Numbers move the next text to the left, in thousandths of the font size. */
        fun adjusted(x: Float, y: Float, vararg parts: Any) = at(x, y, font) { showTextWithPositioning(parts) }

        private fun at(x: Float, y: Float, font: PDFont, show: PDPageContentStream.() -> Unit) = with(content) {
            beginText()
            setFont(font, size)
            newLineAtOffset(x, PDRectangle.A4.height - y)
            show()
            endText()
        }

        /** Each word placed on its own, without space characters. */
        fun words(x: Float, y: Float, text: String) {
            var wordX = x
            for (word in text.split(" ")) {
                at(wordX, y, word)
                wordX += (font.getStringWidth(word) + 278f) / 1000 * size
            }
        }
    }

    private fun write(file: File, build: (PDDocument) -> Unit) {
        PDDocument().use { document ->
            document.documentId = 1L
            build(document)
            document.save(file)
        }
    }

    private fun PDDocument.page(font: PDFont, draw: Canvas.() -> Unit) {
        val page = PDPage(PDRectangle.A4)
        addPage(page)
        PDPageContentStream(this, page).use { Canvas(it, font).draw() }
    }

    private fun giro(file: File) = write(file) { document ->
        val body = PDType0Font.load(document, liberationSans(), true)
        val bold = PDType1Font(FontName.HELVETICA_BOLD)
        document.page(body) {
            at(43f, 40f, "Deutsche Kreditbank AG")
            at(68f, 60f, "Kontoauszug 10/2026", bold)
            at(512f, 60f, "Seite 1 von 2")
            adjusted(68f, 80f, "G", 200f, " irokonto 12345678, DE02 1203 0000 0000 0000 00")
            at(71f, 100f, "Datum", bold)
            at(123f, 100f, "Erläuterung", bold)
            at(394f, 100f, "Betrag Soll EUR", bold)
            at(394.2f, 100f, "Betrag Soll EUR", bold) // drawn twice to look bolder
            at(486f, 100f, "Betrag Haben EUR", bold)
            at(123f, 120f, "Kontostand am 04.09.2026, Auszug Nr. 9")
            at(498f, 120f, "1.500,00")
            at(70f, 140f, "01.10.2026Basislastschrift / Wert: 30.09.2026")
            at(403f, 140f, "-40,00")
            words(123f, 152f, "Stromversorger Müllerstraße GmbH")
            at(123f, 164f, "Abschlag Oktober  Vertrag 4711")
            adjusted(70f, 180f, "0", 400f, " 2.10.2026Kartenzahlung") // the space lies within the 0
            at(403f, 180.8f, "-12,34")
            at(123f, 192f, "BÄCKEREI.MUSTER/Musterstadt/../DE 2026-10-01T08:15")
            at(490f, 208f, "2.345,67") // the amount on its own line
            at(70f, 214f, "03.10.2026Lohn/Gehalt")
            at(123f, 226f, "Musterfirma AG DATUM 02.10.2026, 21.14 UHR")
        }
        val simple = PDTrueTypeFont.load(document, liberationSans(), WinAnsiEncoding.INSTANCE)
        document.page(simple) {
            at(68f, 60f, "Kontoauszug 10/2026")
            adjusted(70f, 100f, "0", -700f, "5.10.2026Überweisung") // a gap splits the date
            at(403f, 100f, "-1.000,00")
            at(123f, 112f, "Erika Musterfrau")
            at(123f, 124f, "Miete „Oktober“ – 2 Zimmer")
            at(123f, 150f, "Kontostand am 05.10.2026 um 18:05 Uhr")
            at(498f, 150f, "2.793,33")
        }
    }

    private fun visa(file: File) = write(file) { document ->
        val font = PDTrueTypeFont.load(document, liberationSans(), WinAnsiEncoding.INSTANCE)
        document.page(font) {
            at(354f, 30f, "www.DKB.de")
            at(40f, 60f, "Ihre Abrechnung vom 01.06.2026 bis 30.06.2026")
            at(356f, 60f, "DKB-VISA-Card:")
            at(482f, 60f, "4930 00XX XXXX 0000")
            at(82f, 100f, "01.06.26")
            at(125f, 100f, "Saldo letzte Abrechnung")
            at(535f, 100f, "212,00")
            at(573f, 100f, "-")
            at(43f, 120f, "02.06.26")
            at(82f, 120f, "03.06.26")
            at(125f, 120f, "Café Größenwahn, Köln")
            at(542f, 120f, "63,50")
            at(573f, 120f, "-")
            at(43f, 140f, "10.06.26")
            at(82f, 140f, "11.06.26")
            at(125f, 140f, "CLOUD SERVICE,")
            at(302f, 140f, "USD")
            at(400f, 140f, "17,82")
            at(480f, 140f, "1,1000")
            at(546f, 140f, "16,20")
            at(573f, 140f, "-")
            at(125f, 152f, "SAN FRANCISCO")
            at(43f, 170f, "15.06.26")
            at(82f, 170f, "15.06.26")
            at(125f, 170f, "Ausgleich Kreditkarte")
            at(535f, 170f, "150,00")
            at(573f, 170f, "+")
            at(125f, 190f, "Neuer Saldo")
            at(535f, 190f, "141,70")
            at(573f, 190f, "-")
            at(40f, 220f, "Sehr geehrter Herr Mustermann")
        }
    }

    /** Encrypted with an empty user password, as many banks do to forbid changes. */
    private fun depot(file: File) = write(file) { document ->
        val font = PDType0Font.load(document, liberationSans(), true)
        document.page(font) {
            at(67f, 40f, "ING-DiBa AG   60628 Frankfurt am Main")
            at(330f, 60f, "Direkt-Depot Nr.:")
            at(470f, 60f, "1234567890")
            at(67f, 80f, "Depotauszug per 31.03.2026")
            at(67f, 100f, "Stücke/Nominale")
            at(180f, 100f, "Wertpapier-Informationen")
            at(414f, 100f, "Kurs")
            at(506f, 100f, "Kurswert")
            position(120f, "10", "MUSTER AG", "63,00 EUR", "630,00 EUR", "DE0001234567 (ABC123)")
            position(180f, "2,50000", "MUSTER WORLD ETF", "184,0000 EUR", "460,00 EUR", "IE0009999999 (XYZ999)")
            at(67f, 240f, "Anzahl Posten: 2")
            at(248f, 240f, "Gesamtkurswert")
            at(481f, 240f, "1.090,00 EUR")
        }
        val policy = StandardProtectionPolicy("owner", "", AccessPermission())
        policy.encryptionKeyLength = 128
        policy.isPreferAES = true
        document.protect(policy)
    }

    private fun Canvas.position(y: Float, quantity: String, name: String, price: String, value: String, isin: String) {
        at(67f, y, quantity)
        at(152f, y, "Stück")
        at(180f, y, name)
        at(389f, y, price)
        at(490f, y, value)
        at(180f, y + 12, "Inhaber-Aktien o.N.")
        at(180f, y + 24, "ISIN (WKN):")
        at(248f, y + 24, isin)
        at(180f, y + 36, "Verwahrart:")
        at(248f, y + 36, "Girosammelverwahrung")
    }

    private fun quirks(file: File) = write(file) { document ->
        val helvetica = PDType1Font(FontName.HELVETICA)
        val times = PDType1Font(FontName.TIMES_ROMAN)
        textStatePage(document, helvetica)
        croppedPageWithForm(document, helvetica)
        rotatedPage(document, times)
        markedContentPage(document, helvetica)
        fontWithoutSpace(document)
    }

    private fun PDDocument.contentOf(page: PDPage, draw: PDPageContentStream.() -> Unit) {
        addPage(page)
        PDPageContentStream(this, page).use { it.draw() }
    }

    private fun textStatePage(document: PDDocument, font: PDFont) = document.contentOf(PDPage(PDRectangle.A4)) {
        beginText()
        setFont(font, 11f)
        setLeading(14.5f)
        newLineAtOffset(50f, 700f)
        setCharacterSpacing(1.5f)
        showText("Zeichenabstand gesetzt")
        newLine()
        setCharacterSpacing(0f)
        setWordSpacing(9f)
        showText("Weite  Wortabstände hier")
        newLine()
        setWordSpacing(0f)
        setHorizontalScaling(70f)
        showText("Schmale Schrift mit Lücken")
        newLine()
        setHorizontalScaling(100f)
        showText("Fußnote")
        setTextRise(2.5f)
        showText(" 1) hoch")
        setTextRise(0f)
        setTextMatrix(Matrix(1.2f, 0f, 0.3f, 1.2f, 50f, 600f))
        showText("Schräg gestellt")
        endText()
    }

    private fun croppedPageWithForm(document: PDDocument, font: PDFont) {
        val page = PDPage(PDRectangle(10f, 20f, 500f, 700f))
        page.cropBox = PDRectangle(30f, 45f, 400f, 600f)
        val form = PDFormXObject(document)
        form.bBox = PDRectangle(0f, 0f, 300f, 300f)
        form.setMatrix(java.awt.geom.AffineTransform(0.9, 0.0, 0.0, 0.9, 25.0, 35.0))
        form.resources = org.apache.pdfbox.pdmodel.PDResources().apply { put(COSName.getPDFName("F9"), font) }
        form.cosObject.createOutputStream().use {
            it.write("BT /F9 10 Tf 15 100 Td (Text im Formular) Tj 0 -12 Td [(Ta) 120 (belle)] TJ ET".toByteArray())
        }
        document.contentOf(page) {
            saveGraphicsState()
            transform(Matrix(1.1f, 0f, 0f, 1.1f, 5f, 7f))
            drawForm(form)
            restoreGraphicsState()
            beginText()
            setFont(font, 10f)
            newLineAtOffset(60f, 500f)
            showText("Neben dem Formular")
            endText()
        }
    }

    private fun rotatedPage(document: PDDocument, font: PDFont) {
        val page = PDPage(PDRectangle.A4)
        page.rotation = 90
        document.contentOf(page) {
            beginText()
            setFont(font, 12f)
            setTextMatrix(Matrix(0f, 1f, -1f, 0f, 200f, 100f))
            showText("Gedrehte Seite mit Text")
            endText()
            beginText()
            setTextMatrix(Matrix(0f, 1f, -1f, 0f, 220f, 100f))
            showText("Zweite Zeile")
            endText()
        }
    }

    private fun markedContentPage(document: PDDocument, font: PDFont) = document.contentOf(PDPage(PDRectangle.A4)) {
        beginText()
        setFont(font, 12f)
        newLineAtOffset(50f, 700f)
        @Suppress("DEPRECATION")
        appendRawCommands("/Span << /ActualText (Ersatztext) >> BDC\n")
        showText("fi")
        @Suppress("DEPRECATION")
        appendRawCommands("EMC\n")
        showText(" danach")
        endText()
        // An accent drawn over its letter.
        beginText()
        newLineAtOffset(50f, 650f)
        showTextWithPositioning(arrayOf("Mu", 450f, "¨", -110f, "nchen"))
        endText()
    }

    /** A subset font whose texts have no space, so its width must be guessed. */
    private fun fontWithoutSpace(document: PDDocument) {
        val font = PDType0Font.load(document, liberationSans(), true)
        val page = PDPage(PDRectangle.A4)
        document.addPage(page)
        PDPageContentStream(document, page).use { Canvas(it, font).words(50f, 100f, "Nur Wörter ohne Leerzeichen 12,50") }
        val different = PDType1Font(FontName.TIMES_BOLD)
        val encoding = COSDictionary()
        encoding.setItem(COSName.BASE_ENCODING, COSName.WIN_ANSI_ENCODING)
        encoding.setItem(
            COSName.DIFFERENCES,
            COSArray(listOf(COSInteger.get(65), COSName.getPDFName("adieresis"), COSName.getPDFName("uni20AC"), COSName.getPDFName("g42"))),
        )
        different.cosObject.setItem(COSName.ENCODING, encoding)
        // Without widths, PDFBox would measure whatever font the machine has instead.
        different.cosObject.setInt(COSName.FIRST_CHAR, 32)
        different.cosObject.setInt(COSName.LAST_CHAR, 99)
        different.cosObject.setItem(COSName.WIDTHS, COSArray((32..99).map { COSInteger.get(if (it == 32) 250L else 400L + it) }))
        PDPageContentStream(document, page, PDPageContentStream.AppendMode.APPEND, true, true).use {
            Canvas(it, different).at(50f, 130f, "ABC abc")
        }
    }
}
