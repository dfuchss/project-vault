//! The classification screen: rules, models, actions and explanations.

use super::{Language, text};
use vault_protocol::RuleSource;

// Screen / tabs
text!(classification, "Classification", "Klassifizierung");
text!(
    classification_subtitle,
    "Everything that decides a transaction's category: the keyword rules, the two suggestion models, and re-running them.",
    "Alles, was die Kategorie eines Umsatzes bestimmt: die Stichwortregeln, die beiden Vorschlagsmodelle und ihr erneuter Durchlauf."
);
text!(tab_rules, "Rules", "Regeln");
text!(tab_models, "Models", "Modelle");
text!(tab_actions, "Actions", "Aktionen");
text!(tab_categories, "Categories", "Kategorien");
text!(loading, "Loading…", "Lade…");
text!(
    load_failed,
    "This could not be loaded.",
    "Das konnte nicht geladen werden."
);
text!(try_again, "Try again", "Erneut versuchen");

// Rules tab: list + filters
text!(
    rules_header(shown: &str, total: &str),
    "Keyword rules ({shown} of {total})",
    "Stichwortregeln ({shown} von {total})"
);
text!(
    rules_intro,
    "Tier 1. The first rule whose keyword appears in a transaction's text commits its category — highest priority first, then the earliest position in the text, then the longest keyword.",
    "Stufe 1. Die erste Regel, deren Stichwort im Text eines Umsatzes vorkommt, setzt dessen Kategorie — höchste Priorität zuerst, dann die früheste Stelle im Text, dann das längste Stichwort."
);
text!(add_rule_button, "Add rule", "Regel hinzufügen");
text!(
    search_rules_placeholder,
    "Search keyword, category or source",
    "Stichwort, Kategorie oder Herkunft suchen"
);
text!(source_prefix, "Source", "Herkunft");
text!(source_any, "Any source", "Beliebige Herkunft");
text!(source_seed, "Built-in", "Eingebaut");
text!(source_user, "Learned", "Gelernt");
pub(crate) fn rule_source_label(language: Language, source: RuleSource) -> &'static str {
    match source {
        RuleSource::Seed => source_seed(language),
        RuleSource::User => source_user(language),
    }
}
text!(column_keyword, "Keyword", "Stichwort");
text!(column_category, "Category", "Kategorie");
text!(column_priority, "Priority", "Priorität");
text!(column_matches, "Matches", "Treffer");
text!(counting, "counting", "wird gezählt");
text!(edit_item(name: &str), "Edit {name}", "{name} bearbeiten");
text!(delete_item(name: &str), "Delete {name}", "{name} löschen");
text!(
    keyword_too_short,
    "At least two characters",
    "Mindestens zwei Zeichen"
);
text!(not_a_whole_number, "Not a whole number", "Keine ganze Zahl");
text!(
    matches_hint,
    "Matches: how many of your transactions the keyword occurs in — not how many it wins, since a higher-priority rule may take them.",
    "Treffer: in wie vielen deiner Umsätze das Stichwort vorkommt — nicht wie viele es gewinnt, denn eine Regel mit höherer Priorität kann sie übernehmen."
);
text!(
    no_rules_match_filter,
    "No rules match the filter.",
    "Keine Regeln passen zum Filter."
);
text!(
    unknown_category,
    "(unknown category)",
    "(unbekannte Kategorie)"
);

// Rules tab: add / edit / delete dialogs
text!(add_rule_title, "New rule", "Neue Regel");
text!(edit_rule_title, "Edit rule", "Regel bearbeiten");
text!(keyword_label, "Keyword", "Stichwort");
text!(
    keyword_rule_help,
    "Matched case- and accent-insensitively anywhere in the counterparty and purpose (DÖNER = DOENER).",
    "Wird unabhängig von Groß-/Kleinschreibung und Umlauten irgendwo in Zahlungspartner und Verwendungszweck gesucht (DÖNER = DOENER)."
);
text!(priority_label, "Priority", "Priorität");
text!(
    priority_help,
    "Higher wins. Built-in rules are 0; rules learned from your corrections are 100.",
    "Höher gewinnt. Eingebaute Regeln haben 0; aus Korrekturen gelernte Regeln 100."
);
text!(
    edit_seed_rule_note,
    "Editing a built-in rule makes it yours: it becomes a learned rule and the original keyword is not re-installed.",
    "Wer eine eingebaute Regel bearbeitet, übernimmt sie: Sie wird zu einer gelernten Regel, und das ursprüngliche Stichwort wird nicht erneut installiert."
);
text!(
    delete_rule_title,
    "Delete this rule?",
    "Diese Regel löschen?"
);
text!(
    delete_rule_body(keyword: &str, category: &str),
    "\"{keyword}\" → {category} will no longer classify anything. Transactions it already categorized keep their category until you re-run classification.",
    "„{keyword}“ → {category} klassifiziert nichts mehr. Bereits kategorisierte Umsätze behalten ihre Kategorie, bis du die Klassifizierung erneut ausführst."
);
text!(
    delete_seed_rule_note,
    "This is a built-in keyword. It stays removed — re-opening the vault will not bring it back.",
    "Dies ist ein eingebautes Stichwort. Es bleibt entfernt — beim erneuten Öffnen des Vaults kommt es nicht zurück."
);

// Rules tab: removed built-ins
text!(
    removed_builtins_header(n: usize),
    "Removed built-in keywords ({n})",
    "Entfernte eingebaute Stichwörter ({n})"
);
text!(restore, "Restore", "Wiederherstellen");

// Rules tab: the rule tester
text!(test_rule_header, "Test a rule", "Regel testen");
text!(
    test_rule_intro,
    "Type a counterparty or purpose to see which rule would win and which category gets committed.",
    "Gib einen Zahlungspartner oder Verwendungszweck ein, um zu sehen, welche Regel gewinnt und welche Kategorie gesetzt wird."
);
text!(
    test_rule_placeholder,
    "e.g. REWE SAGT DANKE 12345",
    "z. B. REWE SAGT DANKE 12345"
);
text!(
    test_rule_no_match,
    "No rule matches — this transaction would go to Tier 2 for a suggestion.",
    "Keine Regel passt — dieser Umsatz ginge für einen Vorschlag an Stufe 2."
);
text!(
    test_rule_winner(keyword: &str, source: &str),
    "Winning rule: \"{keyword}\" ({source})",
    "Gewinnende Regel: „{keyword}“ ({source})"
);
text!(test_rule_commits, "Commits", "Setzt");

// Models tab
text!(
    models_intro,
    "Tier 2. For transactions no rule matches, these two propose a category — a suggestion you confirm in the transaction inspector. They never commit on their own.",
    "Stufe 2. Für Umsätze, auf die keine Regel passt, schlagen diese beiden eine Kategorie vor — ein Vorschlag, den du im Umsatz-Inspektor bestätigst. Sie setzen nie selbst."
);
text!(
    statistical_model_name,
    "Statistical (TF-IDF + Naive Bayes)",
    "Statistisch (TF-IDF + Naive Bayes)"
);
text!(
    statistical_model_desc,
    "Trained on-device from your labeled transactions plus the seed keywords, on every pass. No model file, no download — always available.",
    "Bei jedem Durchlauf auf dem Gerät aus deinen kategorisierten Umsätzen und den Seed-Stichwörtern trainiert. Keine Modelldatei, kein Download — immer verfügbar."
);
text!(
    embedding_model_name,
    "Semantic embeddings (multilingual-e5-small)",
    "Semantische Embeddings (multilingual-e5-small)"
);
text!(
    embedding_model_desc,
    "Compares the transaction text to category prototypes and your past labels, and proposes the nearest one — but only when it is clearly nearer than the runner-up. Runs only when the bundled model is present.",
    "Vergleicht den Umsatztext mit Kategorie-Prototypen und deinen bisherigen Zuordnungen und schlägt die nächstgelegene vor — aber nur, wenn sie deutlich näher liegt als die zweitbeste. Läuft nur, wenn das mitgelieferte Modell vorhanden ist."
);
text!(model_status_checking, "Checking…", "Prüfe…");
text!(model_status_loaded, "Model loaded", "Modell geladen");
text!(
    model_status_missing,
    "Not provisioned",
    "Nicht bereitgestellt"
);
text!(
    model_status_always_on,
    "Always available",
    "Immer verfügbar"
);
text!(
    model_missing_hint,
    "No embedding model is bundled in this build. The statistical model handles Tier 2 on its own.",
    "In diesem Build ist kein Embedding-Modell enthalten. Das statistische Modell übernimmt Stufe 2 allein."
);
text!(
    threshold_confidence,
    "Minimum confidence",
    "Mindest-Konfidenz"
);
text!(
    threshold_margin,
    "Minimum lead over the runner-up",
    "Mindest-Vorsprung vor der Zweitplatzierten"
);
text!(
    threshold_help,
    "Higher = fewer but safer suggestions; lower = more coverage and more noise.",
    "Höher = weniger, aber sicherere Vorschläge; niedriger = mehr Abdeckung und mehr Rauschen."
);
text!(
    margin_help,
    "How far ahead of the second-best category the best one has to be. Raw similarity says little — German bank text scores high against every category — so the lead is what decides. At 0 every transaction gets a proposal, including the ones the model has no opinion about; higher = fewer but safer suggestions.",
    "Wie weit die beste Kategorie vor der zweitbesten liegen muss. Die reine Ähnlichkeit sagt wenig aus — deutsche Umsatztexte liegen zu jeder Kategorie hoch — entscheidend ist der Vorsprung. Bei 0 erhält jeder Umsatz einen Vorschlag, auch die, zu denen das Modell keine Meinung hat; höher = weniger, aber sicherere Vorschläge."
);
text!(
    default_value(value: &str),
    "default {value}",
    "Standard {value}"
);
text!(
    reset_to_defaults,
    "Reset to defaults",
    "Auf Standard zurücksetzen"
);
text!(
    settings_apply_note,
    "They apply from the next import or re-run on; existing suggestions stay.",
    "Sie gelten ab dem nächsten Import oder erneuten Durchlauf; bestehende Vorschläge bleiben."
);
text!(
    settings_scope_note,
    "These settings are stored in the vault file, so they travel with your data.",
    "Diese Einstellungen werden in der Vault-Datei gespeichert und wandern so mit deinen Daten mit."
);
text!(
    both_models_off_warning,
    "Both suggesters are off — only the keyword rules will classify anything.",
    "Beide Vorschlagsmodelle sind aus — nur die Stichwortregeln klassifizieren noch."
);

// Actions tab
text!(
    reclassify_header,
    "Re-run classification",
    "Klassifizierung erneut ausführen"
);
text!(
    reclassify_intro,
    "A normal pass only fills in blanks, so an improved rule never reaches transactions that already have a category. Choose how far this run should reach.",
    "Ein normaler Durchlauf füllt nur Lücken, eine verbesserte Regel erreicht also nie bereits kategorisierte Umsätze. Wähle, wie weit dieser Durchlauf reichen soll."
);
text!(
    scope_uncategorized_title,
    "Uncategorized only",
    "Nur nicht kategorisierte"
);
text!(
    scope_uncategorized_desc,
    "Exactly what an import does: transactions with no category yet.",
    "Genau das, was ein Import tut: Umsätze, die noch keine Kategorie haben."
);
text!(
    scope_all_title,
    "Re-apply rules to everything",
    "Regeln auf alles erneut anwenden"
);
text!(
    scope_all_desc,
    "Drops every automatically-set category first, then classifies again. Transactions you set manually are never touched.",
    "Verwirft zuerst jede automatisch gesetzte Kategorie und klassifiziert dann erneut. Manuell gesetzte Umsätze bleiben unberührt."
);
text!(scope_affects(n: &str), "affects {n}", "betrifft {n}");
text!(
    manual_always_respected,
    "Transactions you categorized yourself are MANUAL and are never overwritten by either scope.",
    "Selbst kategorisierte Umsätze sind MANUELL und werden von keinem der beiden Bereiche überschrieben."
);
text!(
    reclassify_confirm_title,
    "Re-run classification?",
    "Klassifizierung erneut ausführen?"
);
text!(
    reclassify_confirm_body(n: &str, scope: &str),
    "This run re-examines {n} ({scope}). Manual categories are kept. This can't be undone automatically.",
    "Dieser Lauf prüft {n} erneut ({scope}). Manuelle Kategorien bleiben erhalten. Das kann nicht automatisch rückgängig gemacht werden."
);
text!(reclassify_confirm, "Run", "Ausführen");
text!(reclassify_running, "Re-classifying…", "Klassifiziere neu…");
text!(
    reclassify_embedding(done: &str, total: &str),
    "The embedding model reads {done} of {total} texts…",
    "Das Embedding-Modell liest {done} von {total} Texten…"
);
text!(
    reclassify_embedding_failed,
    "The embedding model failed, so only the statistical model made suggestions.",
    "Das Embedding-Modell ist ausgefallen, daher kommen die Vorschläge nur vom statistischen Modell."
);
text!(
    reclassify_result(cleared: &str, committed: &str, suggested: &str),
    "Re-classified. Categories reset: {cleared}, committed by rules: {committed}, suggestions to review: {suggested}.",
    "Neu klassifiziert. Kategorien zurückgesetzt: {cleared}, per Regel gesetzt: {committed}, Vorschläge zu prüfen: {suggested}."
);
text!(
    no_accounts_to_classify,
    "No accounts yet — add one and import a statement first.",
    "Noch keine Konten — lege eines an und importiere zuerst einen Auszug."
);

// Explain tab
text!(tab_explain, "Explain", "Erklärung");
text!(
    explain_intro,
    "Pick a transaction — or type any text — and see the whole decision path: what the amount's sign allows, which rule wins, what each of the two Tier-2 models scores, and what comes of it.",
    "Wähle einen Umsatz — oder gib einen beliebigen Text ein — und sieh den gesamten Entscheidungsweg: was das Vorzeichen des Betrags zulässt, welche Regel gewinnt, was die beiden Stufe-2-Modelle bewerten und was daraus folgt."
);
text!(
    explain_now_note,
    "This is what the classifier decides for this input NOW — with today's rules, categories and labels. A transaction classified before you changed them can well explain differently than it was decided.",
    "Dies ist, was der Klassifizierer JETZT für diese Eingabe entscheidet — mit den heutigen Regeln, Kategorien und Zuordnungen. Ein früher klassifizierter Umsatz kann daher anders erklärt werden, als er entschieden wurde."
);

// Explain tab: the input picker
text!(explain_input_header, "Input", "Eingabe");
text!(explain_mode_transaction, "A transaction", "Ein Umsatz");
text!(explain_mode_free_text, "Free text", "Freier Text");
text!(
    explain_search_placeholder,
    "Search counterparty or purpose",
    "Zahlungspartner oder Verwendungszweck suchen"
);
text!(
    explain_no_transactions,
    "No transactions yet — import a statement, or switch to free text.",
    "Noch keine Umsätze — importiere einen Auszug oder wechsle zu freiem Text."
);
text!(
    explain_no_txn_match,
    "No transaction matches the search.",
    "Kein Umsatz passt zur Suche."
);
text!(
    explain_pick_prompt,
    "Pick a transaction to see why it got the category it has.",
    "Wähle einen Umsatz, um zu sehen, warum er seine Kategorie bekommen hat."
);
text!(
    explain_type_prompt,
    "Type a counterparty or purpose, and set the amount — the sign changes the answer.",
    "Gib einen Zahlungspartner oder Verwendungszweck ein und setze den Betrag — das Vorzeichen ändert die Antwort."
);
text!(
    explain_text_label,
    "Counterparty / purpose",
    "Zahlungspartner / Verwendungszweck"
);
text!(explain_amount_label, "Amount (€)", "Betrag (€)");
text!(
    explain_amount_help,
    "Negative = money out, positive = money in. The sign decides which categories are even possible.",
    "Negativ = Geld raus, positiv = Geld rein. Das Vorzeichen entscheidet, welche Kategorien überhaupt möglich sind."
);
text!(
    explain_building_models,
    "Building the models — one pass over your labeled transactions. Done once, then reused for every query.",
    "Modelle werden gebaut — ein Durchlauf über deine kategorisierten Umsätze. Einmalig, danach für jede Abfrage wiederverwendet."
);
text!(explain_computing, "Working…", "Berechne…");
text!(
    explain_model_basis(prototypes: &str, examples: &str),
    "What Tier 2 is built from: category prototypes: {prototypes}, labeled transactions: {examples}.",
    "Grundlage von Stufe 2: Kategorie-Prototypen: {prototypes}, kategorisierte Umsätze: {examples}."
);
text!(explain_currently_suggested, "Suggested", "Vorgeschlagen");
text!(
    explain_uncategorized,
    "uncategorized",
    "nicht kategorisiert"
);

// Explain step 1: the amount sign
text!(
    explain_sign_header,
    "1 · What the amount allows",
    "1 · Was der Betrag zulässt"
);
text!(
    explain_sign_intro(amount: &str),
    "{amount}, so only these kinds of category may be assigned — by any tier, and by you.",
    "{amount}, also dürfen nur diese Kategoriearten vergeben werden — von jeder Stufe und von dir."
);
text!(
    explain_sign_zero,
    "A zero amount carries no direction, so nothing is ruled out.",
    "Ein Betrag von null hat keine Richtung, also wird nichts ausgeschlossen."
);
text!(explain_kind_allowed, "allowed", "zulässig");
text!(explain_kind_excluded, "ruled out", "ausgeschlossen");
text!(
    explain_admissible(n: usize),
    "{n} admissible",
    "{n} zulässig"
);
text!(
    explain_ruled_out(n: usize),
    "{n} ruled out",
    "{n} ausgeschlossen"
);
text!(
    explain_ruled_out_hint,
    "Filing incoming money under an expense category is not a weak guess but a category error, so these never reach any tier.",
    "Eingehendes Geld unter einer Ausgabenkategorie zu verbuchen, ist keine schwache Vermutung, sondern ein Kategoriefehler — diese erreichen daher keine Stufe."
);

// Explain step 2: Tier 1 rules
text!(
    explain_rules_header,
    "2 · Tier 1 — keyword rules",
    "2 · Stufe 1 — Stichwortregeln"
);
text!(
    explain_rules_intro,
    "Every rule whose keyword occurs in the text, in the order the engine resolves them: priority, then the earliest position in the text, then the longest keyword. The first admissible one commits.",
    "Alle Regeln, deren Stichwort im Text vorkommt, in der Reihenfolge der Auflösung: Priorität, dann früheste Stelle im Text, dann längstes Stichwort. Die erste zulässige setzt die Kategorie."
);
text!(
    explain_no_rule_matches,
    "No rule's keyword occurs in this text, so Tier 1 says nothing and the decision falls to Tier 2.",
    "Kein Regelstichwort kommt in diesem Text vor — Stufe 1 sagt nichts, die Entscheidung fällt an Stufe 2."
);
text!(column_position, "At", "Pos.");
text!(column_verdict, "Verdict", "Ergebnis");
text!(
    explain_rule_wins(keyword: &str),
    "“{keyword}” wins and sets the category.",
    "„{keyword}“ gewinnt und setzt die Kategorie."
);
text!(
    explain_no_rule_admissible,
    "Keywords occur in this text, but none of their rules may apply, so the decision falls to Tier 2.",
    "Stichwörter kommen in diesem Text vor, aber keine ihrer Regeln ist zulässig — die Entscheidung fällt an Stufe 2."
);
text!(verdict_winner, "wins", "gewinnt");
text!(verdict_outranked, "out-ranked", "überstimmt");
text!(verdict_sign_rejected, "wrong sign", "falsches Vorzeichen");
text!(verdict_disabled, "category off", "Kategorie aus");

// Explain steps 3 & 4: the Tier-2 models
text!(
    explain_outcome_account_default,
    "committed by the account type, before any rule was consulted",
    "durch die Kontoart gesetzt, noch bevor eine Regel geprüft wurde"
);
text!(
    explain_account_default(account_type: &str, category: &str),
    "This is a {account_type} account: its transactions default to “{category}” by account type, and the rule engine is never consulted. Everything below shows what the rules and models would have said — none of it was applied.",
    "Dies ist ein {account_type}-Konto: Umsätze werden per Kontoart auf „{category}“ gesetzt, die Regel-Engine wird gar nicht befragt. Alles Folgende zeigt, was Regeln und Modelle gesagt hätten — angewendet wurde nichts davon."
);
text!(
    explain_not_consulted,
    "A rule already committed a category, so Tier 2 is not consulted for this transaction. Its scores are shown anyway, for comparison.",
    "Eine Regel hat bereits eine Kategorie gesetzt, Stufe 2 wird für diesen Umsatz also nicht befragt. Die Werte werden trotzdem zum Vergleich gezeigt."
);
text!(
    explain_statistical_header,
    "3 · Tier 2 — statistical (TF-IDF + Naive Bayes)",
    "3 · Stufe 2 — statistisch (TF-IDF + Naive Bayes)"
);
text!(
    explain_embedding_header,
    "4 · Tier 2 — semantic embeddings",
    "4 · Stufe 2 — semantische Embeddings"
);
text!(
    explain_tier_switched_off,
    "Switched off in the Models tab — it did not run.",
    "Im Reiter „Modelle“ ausgeschaltet — es lief nicht."
);
text!(
    explain_tier_model_missing,
    "No embedding model is provisioned in this build, so this tier cannot run at all. The statistical model handles Tier 2 on its own.",
    "In diesem Build ist kein Embedding-Modell vorhanden, diese Stufe kann also gar nicht laufen. Das statistische Modell übernimmt Stufe 2 allein."
);
text!(
    explain_tier_untrained,
    "Nothing to train on — no enabled categories, so the model has no classes.",
    "Keine Trainingsgrundlage — keine aktiven Kategorien, das Modell hat also keine Klassen."
);
text!(explain_token_evidence, "Token evidence", "Token-Belege");
text!(
    explain_token_evidence_hint,
    "Sorted by lift — how much a token pushed the winner over the runner-up. A token can score high and decide nothing, because every category likes it equally (GMBH, SEPA, DE).",
    "Sortiert nach Lift — wie stark ein Token den Sieger vor die Zweitplatzierte schiebt. Ein Token kann hoch bewertet sein und nichts entscheiden, weil jede Kategorie es gleichermaßen mag (GMBH, SEPA, DE)."
);
text!(column_token, "Token", "Token");
text!(column_weight, "TF-IDF", "TF-IDF");
text!(column_toward, "toward winner", "für Sieger");
text!(column_lift, "lift", "Lift");
text!(column_log_score, "log score", "Log-Score");
text!(column_share, "share", "Anteil");
text!(column_cosine, "cosine", "Cosinus");
text!(
    explain_class_scores,
    "Where every category landed",
    "Wo jede Kategorie landet"
);
text!(
    explain_share_hint,
    "The share is a softmax over the admissible categories, shown so the log scores read as proportions. The decision is not made on it, but on the winner's margin over the runner-up.",
    "Der Anteil ist ein Softmax über die zulässigen Kategorien und dient nur der Lesbarkeit der Log-Scores. Entschieden wird nicht danach, sondern nach dem Vorsprung des Siegers vor der Zweitplatzierten."
);
text!(
    explain_unknown_tokens(n: usize),
    "Words the model has never seen ({n})",
    "Wörter, die das Modell nie gesehen hat ({n})"
);
text!(
    explain_all_unknown,
    "Every word in this text is unknown to the model, so it has nothing to go on — which is the honest reason there is no proposal.",
    "Jedes Wort dieses Textes ist dem Modell unbekannt, es hat also keine Grundlage — das ist der ehrliche Grund für den fehlenden Vorschlag."
);
text!(
    explain_stat_decision(category: &str, confidence: &str, threshold: &str),
    "Proposes {category} — confidence {confidence}, clearing the {threshold} bar.",
    "Schlägt {category} vor — Konfidenz {confidence}, über der Schwelle {threshold}."
);
text!(
    explain_stat_no_decision(confidence: &str, threshold: &str),
    "No proposal: the winner's confidence {confidence} stays below the {threshold} bar.",
    "Kein Vorschlag: Die Konfidenz des Siegers {confidence} bleibt unter der Schwelle {threshold}."
);
text!(
    explain_stat_no_vocabulary,
    "No proposal: none of this text's words are in the model's vocabulary.",
    "Kein Vorschlag: Keines der Wörter dieses Textes ist im Vokabular des Modells."
);
text!(
    explain_cosine_hint,
    "The raw cosines say little on their own — German bank text scores high against every category. What decides is the winner's lead over the best other category.",
    "Die reinen Cosinus-Werte sagen für sich wenig — deutsche Umsatztexte liegen zu jeder Kategorie hoch. Entscheidend ist der Vorsprung des Siegers vor der besten anderen Kategorie."
);
text!(
    explain_margin_line(top1: &str, top2: &str, margin: &str),
    "Winner {top1} − runner-up {top2} = margin {margin}",
    "Sieger {top1} − Zweite {top2} = Vorsprung {margin}"
);
text!(
    explain_margin_cleared(min_margin: &str),
    "clears the {min_margin} bar → proposal",
    "über der Schwelle {min_margin} → Vorschlag"
);
text!(
    explain_margin_missed(min_margin: &str),
    "below the {min_margin} bar → no proposal",
    "unter der Schwelle {min_margin} → kein Vorschlag"
);
text!(
    explain_emb_no_candidates,
    "No admissible category to compare against, so nothing is proposed.",
    "Keine zulässige Kategorie zum Vergleich — daher kein Vorschlag."
);

// Explain step 5: the merge and the outcome
text!(
    explain_merge_header,
    "5 · The merge, and what comes of it",
    "5 · Die Zusammenführung und was daraus folgt"
);
text!(
    explain_merge_intro,
    "Each proposal is first normalized against its own threshold — a Naive-Bayes confidence lives in [0.5, 1] and an embedding margin in [0, ~0.15], so comparing them raw would hand every disagreement to the statistical model by arithmetic rather than by evidence.",
    "Jeder Vorschlag wird zuerst an seiner eigenen Schwelle normiert — eine Naive-Bayes-Konfidenz liegt in [0,5; 1], ein Embedding-Vorsprung in [0; ~0,15]. Ein direkter Vergleich würde jede Uneinigkeit rechnerisch statt sachlich dem statistischen Modell zuschlagen."
);
text!(column_strength, "strength", "Stärke");
text!(
    explain_merge_nothing,
    "Neither model proposed anything.",
    "Keines der Modelle hat etwas vorgeschlagen."
);
text!(
    explain_merge_agreed,
    "Both models agree — agreement is strong evidence, so that category is taken.",
    "Beide Modelle stimmen überein — Übereinstimmung ist ein starkes Indiz, diese Kategorie wird genommen."
);
text!(
    explain_merge_only_stat,
    "Only the statistical model proposed anything, so its proposal is used.",
    "Nur das statistische Modell hat etwas vorgeschlagen, sein Vorschlag wird genommen."
);
text!(
    explain_merge_only_emb,
    "Only the embedding model proposed anything, so its proposal is used.",
    "Nur das Embedding-Modell hat etwas vorgeschlagen, sein Vorschlag wird genommen."
);
text!(
    explain_merge_stat_stronger,
    "They disagree; the statistical model cleared its own bar by more, so it wins.",
    "Sie sind uneins; das statistische Modell hat seine eigene Schwelle deutlicher übertroffen und gewinnt."
);
text!(
    explain_merge_emb_stronger,
    "They disagree; the embedding model cleared its own bar by more, so it wins.",
    "Sie sind uneins; das Embedding-Modell hat seine eigene Schwelle deutlicher übertroffen und gewinnt."
);
text!(explain_outcome_header, "Result", "Ergebnis");
text!(
    explain_outcome_committed(source: &str),
    "Committed by a rule ({source}). Rules are reliable, so Tier 1 sets the category outright.",
    "Per Regel gesetzt ({source}). Regeln sind verlässlich, Stufe 1 setzt die Kategorie also direkt."
);
text!(
    explain_outcome_suggested,
    "Proposed as a suggestion. Tier 2 never commits — you accept or dismiss it in the transaction inspector.",
    "Als Vorschlag hinterlegt. Stufe 2 setzt nie selbst — du nimmst ihn im Umsatz-Inspektor an oder verwirfst ihn."
);
text!(
    explain_outcome_nothing,
    "Nothing fires: no rule matches and neither model is confident enough. The transaction stays uncategorized, waiting for you.",
    "Nichts greift: Keine Regel passt und kein Modell ist sicher genug. Der Umsatz bleibt nicht kategorisiert und wartet auf dich."
);
text!(learned_rule, "learned rule", "gelernte Regel");
text!(built_in_rule, "built-in rule", "eingebaute Regel");
text!(
    test_rule_see_explain,
    "Rules only. For the amount-sign constraint, the Tier-2 model scores and the merge, use the Explain tab.",
    "Nur Regeln. Für die Vorzeichen-Beschränkung, die Werte der Stufe-2-Modelle und ihre Zusammenführung siehe den Reiter „Erklärung“."
);
text!(explain_more_rows(n: usize), "+{n} more", "+{n} weitere");
