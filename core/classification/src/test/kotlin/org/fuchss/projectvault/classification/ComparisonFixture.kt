package org.fuchss.projectvault.classification

import org.fuchss.projectvault.classification.StatisticalClassifier.Example
import org.fuchss.projectvault.model.CategoryKind
import org.fuchss.projectvault.model.categoryAllowedForAmount

/** The invented evaluation rows and model inputs shared by [ClassifierComparisonTest] and [GoldenExportTest]. */
internal object ComparisonFixture {

    /** [gold] `null` = the row has no right answer; the only correct behaviour is to propose nothing. */
    data class Sample(val text: String, val gold: String?, val amountCents: Long)

    private const val CAT_OTHER = "cat-other"

    // ~5 novel merchants per category, clustered by shared descriptive words (not brand names).
    val samples = listOf(
        // Lebensmittel — food words: fleisch, wurst, kaese, gemuese, obst, frisch
        Sample("Metzgerei Wagner Fleisch und Wurst frisch", "cat-groceries", -2_340),
        Sample("Hofladen Bauer Gemuese Obst frisch regional", "cat-groceries", -1_875),
        Sample("Feinkost Mueller Kaese Wurst Aufschnitt", "cat-groceries", -3_120),
        Sample("Obsthof Sonnenberg Beeren Obst frisch", "cat-groceries", -960),
        Sample("Kaeserei Alpenhof Kaese frisch regional", "cat-groceries", -1_450),
        // Restaurant & Café — meal words: abendessen, mittagessen, speisen, pasta, nudeln
        Sample("Trattoria Bella Pasta Pizza Abendessen", "cat-restaurants", -4_280),
        Sample("Gasthaus Krone Mittagessen warme Speisen", "cat-restaurants", -1_690),
        Sample("Ramen Haus Tokio Nudeln Abendessen", "cat-restaurants", -2_750),
        Sample("Wirtshaus Adler Mittagessen Speisen Getraenke", "cat-restaurants", -3_340),
        Sample("Pasta Bar Roma Nudeln Mittagessen", "cat-restaurants", -1_290),
        // Abos & Digitales — subscription words: abo, streaming, monatsbeitrag, jahresabo, cloud
        Sample("Cloudspeicher Anbieter Jahresabo Cloud", "cat-subscriptions", -9_900),
        Sample("Musikdienst Premium Streaming Monatsbeitrag Abo", "cat-subscriptions", -1_099),
        Sample("Videostreaming Portal Streaming Monatsbeitrag", "cat-subscriptions", -1_399),
        Sample("Software Lizenz Jahresabo Cloud Dienst", "cat-subscriptions", -5_900),
        Sample("Hoerbuch Dienst Abo Streaming Monatsbeitrag", "cat-subscriptions", -999),
        // Mobilität — transit words: ticket, fahrschein, monatskarte, nahverkehr, fahrkarte
        Sample("Nahverkehr Monatskarte Ticket Bus", "cat-mobility", -5_800),
        Sample("Regionalbus Fahrschein Ticket Fahrt", "cat-mobility", -420),
        Sample("Verkehrsverbund Monatskarte Nahverkehr Ticket", "cat-mobility", -6_450),
        Sample("Fahrkarte Automat Ticket Nahverkehr", "cat-mobility", -310),
        Sample("Buslinie Fahrschein Fahrkarte Fahrt", "cat-mobility", -280),
        // Versicherung — insurance words: beitrag, police, versicherungsschutz, tarif
        Sample("Haftpflicht Police Beitrag Versicherungsschutz", "cat-insurance", -7_200),
        Sample("Hausrat Tarif Beitrag Police Schutz", "cat-insurance", -5_400),
        Sample("Rechtsschutz Police Jahresbeitrag Tarif", "cat-insurance", -11_800),
        Sample("Unfallschutz Beitrag Police Versicherungsschutz", "cat-insurance", -6_100),
        // --- credits: income. Sign-constrained, so only INCOME/TRANSFER categories are candidates. ---
        // Gehalt — employer words: arbeitgeber, monatsabrechnung, personalnummer, angestellte
        Sample("Nordwind Werke GmbH Monatsabrechnung Personalnummer 8842", "cat-salary", 284_500),
        Sample("Talmann AG Arbeitgeber Monatsabrechnung Mitarbeiterbezug", "cat-salary", 312_400),
        Sample("Sonnenblick Systeme Arbeitgeber Monatsabrechnung Angestellte", "cat-salary", 268_900),
        Sample("Talmann AG Personalabteilung Monatsabrechnung Angestelltenbezug", "cat-salary", 305_100),
        // Weitere Einkünfte — other-income words: jahresausgleich, ertrag, aufwandsentschaedigung
        Sample("Finanzkasse Mittelstadt Jahresausgleich Bescheid", "cat-income", 41_200),
        Sample("Fondsgesellschaft Quartalsausschuettung Wertpapier Ertrag", "cat-income", 8_740),
        Sample("Nebentaetigkeit Vortrag Aufwandsentschaedigung Abrechnung", "cat-income", 25_000),
        // Umbuchung & Sparen — own-account words: eigenes konto, verrechnungskonto, zuweisung
        Sample("Verrechnungskonto eigenes Konto monatliche Zuweisung", "cat-transfers", -50_000),
        Sample("Sparkonto eigenes Konto Guthaben Verschiebung", "cat-transfers", -20_000),
        Sample("Verrechnungskonto Gutschrift aus eigenem Konto Ausgleich", "cat-transfers", 15_000),
        // --- no gold category: the model should propose NOTHING. A proposal here is a false positive. ---
        Sample("Hans Meier Verwendungszweck 884213", null, -12_000),
        Sample("Zahlungseingang 5512 Referenz XQ88", null, 7_500),
        Sample("Kartenzahlung TA-Nr 0815 Terminal 4471", null, -2_190),
        Sample("Martina Kessler Verwendungszweck ohne Angabe", null, -8_000),
        Sample("SEPA Lastschrift Mandat 99213 Glaeubiger DE44", null, -3_450),
        Sample("Gutschrift Referenz 7781 Sammelbuchung", null, 4_900),
    )

    /** Kind per seed category, for the amount-sign candidate filter (the one the app applies). */
    private val kinds: Map<String, CategoryKind> = SeedCatalog.categories.associate { it.id to it.kind }

    /** Exactly `Categorizer.admissibleFor` ∘ "Sonstiges is never proposed". */
    fun accepts(amountCents: Long): (String) -> Boolean = { id ->
        id != CAT_OTHER && (kinds[id]?.let { categoryAllowedForAmount(amountCents, it) } ?: true)
    }

    private val suggestableCategories = SeedCatalog.categories.filter { it.id != CAT_OTHER }

    val seedDocs: List<Example> =
        SeedCatalog.rules.filter { it.categoryId != CAT_OTHER }.map { Example(it.keyword, it.categoryId) } +
            suggestableCategories.map { Example(it.name, it.id) }

    /** Category id → the text its zero-shot prototype vector is made from. */
    val prototypeTexts: List<Pair<String, String>> = suggestableCategories.map { category ->
        val keywords = SeedCatalog.rules.filter { it.categoryId == category.id }.map { it.keyword }
        category.id to (listOf(category.name) + keywords).joinToString(" ")
    }

    /** Every labeled sample except the one at [excluded] (`null` = none) as training examples. */
    fun labeledExcept(excluded: Int?): List<Example> = samples.withIndex()
        .filter { (index, sample) -> index != excluded && sample.gold != null }
        .map { (_, sample) -> Example(sample.text, sample.gold!!) }
}
