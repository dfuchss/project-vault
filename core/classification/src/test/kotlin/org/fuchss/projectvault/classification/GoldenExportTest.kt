package org.fuchss.projectvault.classification

import ai.djl.huggingface.tokenizers.HuggingFaceTokenizer
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import org.fuchss.projectvault.classification.StatisticalClassifier.Example
import org.junit.Assume.assumeTrue
import java.io.File
import kotlin.math.roundToLong
import kotlin.test.Test

/**
 * Writes the decisions of this module as the reference the Rust port is tested against. Synthetic
 * data only. Run:
 * `WRITE_GOLDEN=true ./gradlew :core:classification:test --tests '*GoldenExportTest*'`.
 */
class GoldenExportTest {

    @Test
    fun `write the golden file`() {
        assumeTrue("set WRITE_GOLDEN=true to regenerate", System.getenv("WRITE_GOLDEN") == "true")
        val sections = linkedMapOf(
            "normalizer" to normalizer(),
            "keywordFor" to keywords(),
            "seedCategories" to seedCategories(),
            "seedRules" to SeedCatalog.rules.map(::ruleJson),
            "ruleEngine" to ruleEngine(),
            "samples" to samples(),
            "statistical" to statistical(),
            "syntheticEmbedding" to syntheticEmbedding(),
        ) + modelSections()
        // One case per line keeps the file small and its diffs readable.
        val json = sections.entries.joinToString(",\n", "{\n", "\n}\n") { (name, cases) ->
            cases.joinToString(",\n", "\"$name\": [\n", "\n]")
        }
        File("../../fixtures/golden/classification.json").apply { parentFile.mkdirs() }.writeText(json)
    }

    // ---------------------------------------------------------------- text and rules

    private fun normalizer() = TEXTS.map { text ->
        obj("input" to str(text), "output" to str(TextNormalizer.fold(text)))
    }

    private fun keywords() = (TEXTS + COUNTERPARTIES).map { text ->
        obj("input" to str(text), "output" to str(RuleEngine.keywordFor(text)))
    }

    private fun seedCategories() = SeedCatalog.categories.map {
        obj("id" to str(it.id), "name" to str(it.name), "kind" to str(it.kind.name), "color" to str(it.color))
    }

    private fun ruleEngine(): List<JsonElement> {
        val tieRules = listOf(
            // Same priority, position and length: the first in the list wins.
            CategoryRule("KIOSK", "cat-shopping", 0, RuleSource.SEED),
            CategoryRule("KIOSK", "cat-groceries", 0, RuleSource.SEED),
            CategoryRule("KIOSK NORD", "cat-leisure", 0, RuleSource.SEED),
            CategoryRule("NORD", "cat-travel", 5, RuleSource.USER),
            CategoryRule("Nord", "cat-transfers", 5, RuleSource.USER),
            // Longer than CAFE as written, equal once folded or not: length is that of the raw keyword.
            CategoryRule("Cafe\u0301", "cat-events", 0, RuleSource.SEED),
            CategoryRule("CAFE", "cat-restaurants", 0, RuleSource.SEED),
            CategoryRule("Straße", "cat-mobility", 0, RuleSource.USER),
            CategoryRule("STRASSE", "cat-fuel", 0, RuleSource.USER),
            CategoryRule("", "cat-other", 1000, RuleSource.USER),
        )
        val texts = TEXTS + COUNTERPARTIES + RULE_TEXTS + ComparisonFixture.samples.map { it.text }
        return ruleCases("seed", SeedCatalog.rules, texts) + ruleCases("ties", tieRules, TIE_TEXTS)
    }

    private fun ruleCases(name: String, rules: List<CategoryRule>, texts: List<String>) = listOf(
        obj(
            "name" to str(name),
            "rules" to JsonArray(rules.map(::ruleJson)),
            "queries" to JsonArray(texts.flatMap { text -> AMOUNTS.map { ruleQuery(RuleEngine(rules), text, it) } }),
        ),
    )

    private fun ruleQuery(engine: RuleEngine, text: String, amountCents: Long): JsonElement {
        val accepts = ComparisonFixture.accepts(amountCents)
        val candidates = engine.explain(text, accepts).map {
            obj("rule" to ruleJson(it.rule), "index" to JsonPrimitive(it.index), "accepted" to JsonPrimitive(it.accepted))
        }
        return obj(
            "text" to str(text),
            "amountCents" to JsonPrimitive(amountCents),
            "best" to (engine.bestRule(text, accepts)?.let(::ruleJson) ?: JsonNull),
            "candidates" to JsonArray(candidates),
        )
    }

    private fun ruleJson(rule: CategoryRule) = obj(
        "keyword" to str(rule.keyword),
        "categoryId" to str(rule.categoryId),
        "priority" to JsonPrimitive(rule.priority),
        "source" to str(rule.source.name),
    )

    // ---------------------------------------------------------------- statistical model

    private fun samples() = ComparisonFixture.samples.map {
        obj("text" to str(it.text), "gold" to str(it.gold), "amountCents" to JsonPrimitive(it.amountCents))
    }

    /** [excluded] = the sample left out of the training set, `null` = all of them are in it. */
    private fun statistical(): List<JsonElement> {
        val tieExamples = listOf(
            Example("Alpha gemeinsam", "cat-leisure"),
            Example("Beta gemeinsam", "cat-events"),
            Example("Gamma gemeinsam", "cat-travel"),
        )
        val leaveOneOut = ComparisonFixture.samples.mapIndexed { index, sample ->
            val examples = ComparisonFixture.seedDocs + ComparisonFixture.labeledExcept(index)
            statisticalQuery("samples", index, StatisticalClassifier(examples), sample.text, sample.amountCents)
        }
        val all = StatisticalClassifier(ComparisonFixture.seedDocs + ComparisonFixture.labeledExcept(null))
        val ties = StatisticalClassifier(tieExamples, minConfidence = 0.5)
        return leaveOneOut +
            BANK_TEXTS.flatMap { text -> AMOUNTS.map { statisticalQuery("samples", null, all, text, it) } } +
            listOf("gemeinsam", "Beta", "beta Gamma", "Alpha Alpha Beta", "unbekannt", "")
                .map { statisticalQuery("ties", null, ties, it, -100) } +
            statisticalQuery("untrained", null, StatisticalClassifier(emptyList()), "REWE Markt", -100)
    }

    private fun statisticalQuery(
        model: String,
        excluded: Int?,
        classifier: StatisticalClassifier,
        text: String,
        amountCents: Long,
    ): JsonElement {
        val accepts = ComparisonFixture.accepts(amountCents)
        val explanation = classifier.explain(text, accepts)
        return obj(
            "model" to str(model),
            "excluded" to JsonPrimitive(excluded),
            "text" to str(text),
            "amountCents" to JsonPrimitive(amountCents),
            "decision" to statisticalResult(classifier.classify(text, accepts)),
            "tokens" to JsonArray(explanation.tokens.map {
                obj("token" to str(it.token), "weight" to num(it.weight), "towardWinner" to num(it.towardWinner), "lift" to num(it.lift))
            }),
            "scores" to JsonArray(explanation.scores.map {
                obj("categoryId" to str(it.categoryId), "logScore" to num(it.logScore), "share" to num(it.share), "admissible" to JsonPrimitive(it.admissible))
            }),
            "unknownTokens" to JsonArray(explanation.unknownTokens.map(::str)),
        )
    }

    private fun statisticalResult(result: StatisticalClassifier.Result?): JsonElement =
        result?.let { obj("categoryId" to str(it.categoryId), "confidence" to num(it.confidence)) } ?: JsonNull

    // ---------------------------------------------------------------- embeddings

    private fun syntheticEmbedding(): List<JsonElement> {
        val labeled = listOf(
            EmbeddingClassifier.Labeled("cat-groceries", floatArrayOf(1f, 0f, 0f)),
            EmbeddingClassifier.Labeled("cat-restaurants", floatArrayOf(0f, 1f, 0f)),
            EmbeddingClassifier.Labeled("cat-salary", floatArrayOf(0f, 0f, 1f)),
            EmbeddingClassifier.Labeled("cat-groceries", floatArrayOf(0.8f, 0.1f, 0.3f)),
            EmbeddingClassifier.Labeled("cat-transfers", floatArrayOf(0.4f, 0.4f, 0.7f)),
        )
        val queries = listOf(
            floatArrayOf(1f, 0f, 0f), floatArrayOf(0.5f, 0.5f, 0f), floatArrayOf(0.9f, 0.4f, 0.1f),
            floatArrayOf(0f, 0f, 0f), floatArrayOf(-1f, 0.2f, 0.3f), floatArrayOf(0.2f, 0.3f, 0.9f),
            floatArrayOf(0.33f, 0.34f, 0.35f), floatArrayOf(), floatArrayOf(1f, 0f),
        )
        return listOf(0.0f, 0.03f, 0.3f).flatMap { minMargin ->
            val classifier = EmbeddingClassifier(labeled, minMargin)
            queries.flatMap { query ->
                AMOUNTS.map { amountCents ->
                    val case = embeddingCase(classifier, query, amountCents)
                    val inputs = JsonArray(labeled.map { obj("categoryId" to str(it.categoryId), "vector" to vector(it.vector)) })
                    obj("labeled" to inputs, "query" to vector(query), "minMargin" to JsonPrimitive(minMargin), "result" to case)
                }
            }
        }
    }

    private fun modelSections(): Map<String, List<JsonElement>> {
        val embedder = DjlEmbedder()
        assumeTrue("the embedding model is needed", embedder.available())
        val tokenizer = javaClass.getResourceAsStream("/embedding/model/tokenizer.json")!!
            .use { HuggingFaceTokenizer.newInstance(it, emptyMap()) }
        val vectors = BANK_TEXTS.map { text ->
            val ids = tokenizer.encode("query: $text").ids.map { JsonPrimitive(it) }
            obj("text" to str(text), "tokenIds" to JsonArray(ids), "vector" to vector(embedder.embed(text)))
        }
        return mapOf("vectors" to vectors, "embedding" to modelDecisions(embedder))
    }

    private fun modelDecisions(embedder: Embedder): List<JsonElement> {
        fun label(text: String, id: String) = EmbeddingClassifier.Labeled(id, embedder.embed(text))
        val prototypes = ComparisonFixture.prototypeTexts.map { (id, text) -> label(text, id) }
        fun classifier(excluded: Int?) =
            EmbeddingClassifier(prototypes + ComparisonFixture.labeledExcept(excluded).map { label(it.text, it.categoryId) })

        fun query(classifier: EmbeddingClassifier, excluded: Int?, text: String, amountCents: Long) = obj(
            "excluded" to JsonPrimitive(excluded),
            "text" to str(text),
            "result" to embeddingCase(classifier, embedder.embed(text), amountCents),
        )
        val all = classifier(null)
        return ComparisonFixture.samples.mapIndexed { index, sample ->
            query(classifier(index), index, sample.text, sample.amountCents)
        } + BANK_TEXTS.flatMap { text -> AMOUNTS.map { query(all, null, text, it) } }
    }

    private fun embeddingCase(classifier: EmbeddingClassifier, query: FloatArray, amountCents: Long): JsonElement {
        val accepts = ComparisonFixture.accepts(amountCents)
        val explanation = classifier.explain(query, accepts)
        return obj(
            "amountCents" to JsonPrimitive(amountCents),
            "decision" to str(classifier.classify(query, accepts)?.categoryId),
            "winner" to str(explanation.winner),
            "runnerUp" to str(explanation.runnerUp),
            "similarity" to JsonPrimitive(explanation.similarity),
            "margin" to JsonPrimitive(explanation.margin),
            "scores" to JsonArray(explanation.scores.map {
                obj("categoryId" to str(it.categoryId), "similarity" to JsonPrimitive(it.similarity), "admissible" to JsonPrimitive(it.admissible))
            }),
        )
    }

    // ---------------------------------------------------------------- JSON helpers

    private fun obj(vararg fields: Pair<String, JsonElement>) = buildJsonObject { fields.forEach { (key, value) -> put(key, value) } }

    private fun str(value: String?): JsonElement = JsonPrimitive(value)

    private fun num(value: Double): JsonElement = JsonPrimitive(value)

    /** Six decimals: far below the drift that matters, and a third of the size. */
    private fun vector(values: FloatArray) = JsonArray(values.map { JsonPrimitive((it * 1e6).roundToLong() / 1e6) })

    private companion object {
        /** A credit, a debit and no direction. */
        val AMOUNTS = listOf(1_250L, -1_250L, 0L)

        val TEXTS = listOf(
            "", " ", "Döner Käse Müsli Grüße", "ÄÖÜ äöü ß ẞ",
            "Do\u0308ner Mu\u0308ller", "Cafe\u0301 Café Ça va", "Ångström naïve œuvre Øre Łódź",
            "50 m² Wohnfläche", "REWE\u00A0Markt\u00A0Nord", "ﬁtness Straßenbahn STRASSE", "İstanbul ıspanak ŉ",
            "E.ON/Energie*Abschlag-2026", "H&M L'Osteria", "Ⅳ ٣ 三井 Ελλάδα", "Kiosk 🥐 Bäckerei", "a\u20DDb\u0903c",
            "Zeile1\nZeile2\tTab",
        )

        val COUNTERPARTIES = listOf(
            "REWE.Markt/Musterstadt/../DE", "1+1 Telecom GmbH", "DKB Visa Debit", "KFC", "Döner Palast",
            "AB 12", "  x  ", "..//..", "Öl & Co", "٣٣٣٣ Laden", "ING DiBa AG", "D\u0308M Markt",
        )

        val RULE_TEXTS = listOf(
            "Nettobezuege 05/2026", "Nettolohn Juni", "NETTO Marken-Discount", "Nettobezuege und NETTO Markt",
            "Restaurante Da Vinci", "Restaurantes El Puerto", "MCDONALDS450 Musterstadt", "MCDONALD4x", "MCDONALDabc",
            "MCDONALDab12c", "HOTEL²", "²HOTEL", "HOTEL٣", "HOTELⅣ", "HOTEL三井", "HOTEL三井銀", "xHOTEL HOTEL", "HOTEL\u00A0Sonne",
            "𝐀HOTEL", "HOTEL𝐀𝐀𝐀", "Hotels.com", "Mieteinnahme Wohnung", "Ueberweisung Umbuchung",
            "AMZN Mktp DE Rueckerstattung Bestellung", "AMAZON PRIME VIDEO", "Booking.com Amsterdam",
            "Techniker Krankenkasse Erstattung Zahnarzt", "H&M Hennes", "O2 Rechnung", "XO2 O2X",
            "1&1 Telecom", "Lohn/Gehalt Juni", "Bäckerei Schmidt", "BAföG Amt", "C.A.HAUS", "S-Bahn Berlin",
        )

        val TIE_TEXTS = listOf(
            "Kiosk", "Kiosk Nord", "Nord Kiosk", "Café am Eck", "Straße 5", "STRASSE Kiosk Café", "Kiosknord", "",
        )

        /** Bank-style strings embedded with the real model; the last ones probe the tokenizer. */
        val BANK_TEXTS = listOf(
            "Bäckerei Sonnenschein Brötchen und Kaffee", "Supermarkt Einkauf Kartenzahlung Musterstadt",
            "Autohaus Lindner Inspektion Reifenwechsel", "Stadtkasse Musterstadt Gebührenbescheid",
            "Zahnarztpraxis Dr. Beispiel Rechnung 4711", "Fahrschule Schneider Fahrstunde",
            "Blumenladen Tulpe Strauß", "Kfz-Versicherung Jahresbeitrag Police 12-345",
            "Mobilfunk Rechnung Juni Rufnummer", "Energieversorger Abschlag Strom und Gas",
            "Vermieter Kaltmiete Juli Wohnung 3. OG", "Tankstelle Super E10 Säule 4",
            "Kinokarten Samstag Abend", "Hotelbuchung Ostsee 3 Nächte", "Geldautomat Auszahlung EUR 50",
            "Arbeitgeber GmbH Lohn Juni 2026", "Familienkasse Bundesagentur Leistung", "Zinsen Tagesgeldkonto Quartal",
            "Umbuchung auf Sparkonto", "Rückerstattung Bestellung 998877", "Lastschrift Fitnessclub Monatsbeitrag",
            "PayPal *Händler Online Einkauf", "Kreditkartenabrechnung Mai", "Spende Tierschutzverein",
            "Buchhandlung Seitenweise Roman", "Apotheke am Markt Medikamente",
            "Mu\u0308nchner  Verkehr\u00A0Ticket 5 m²", "三井 Kiosk 🥐 ﬁt", "", "<s> Sonderzeichen </s> €%&/()=?",
            "Sammelüberweisung Rechnung Nummer 12345 Musterfirma ".repeat(60),
        )
    }
}
