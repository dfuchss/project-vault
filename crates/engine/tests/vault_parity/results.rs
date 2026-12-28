//! What the engine shows of a vault, in the form of `ParityResults` in `VaultParityTest.kt`.

use std::{fs, path::Path};

use serde_json::{Value, json};
use vault_engine::Engine;
use vault_protocol::{
    CategoryFilter, CategoryKind, DashboardView, DecisionOutcome, ExplainRequest, ExplanationView,
    ListFilter, MergeVerdict, ModelState, Period, RuleVerdict, SeriesOrigin, SeriesView,
};

use crate::Sections;

/// As many transactions are explained.
const EXPLAINED: usize = 200;

pub(crate) fn read(engine: &Engine, folder: &Path) -> Sections {
    let mut sections = Sections::new();
    let profiles = engine.overview().unwrap().profiles;
    let owners = std::iter::once(None).chain(profiles.iter().map(|profile| Some(&*profile.id)));
    for owner in owners {
        add_dashboard(&mut sections, engine, owner);
    }
    sections.insert("review inbox".to_owned(), review_inbox(engine));
    sections.insert("rule match counts".to_owned(), match_counts(engine));
    sections.insert("csv export".to_owned(), csv_export(engine, folder));
    sections.insert("explanations".to_owned(), explanations(engine));
    sections
}

fn add_dashboard(sections: &mut Sections, engine: &Engine, owner: Option<&str>) {
    let mut add = |name: &str, mut items: Vec<Value>| {
        let section = sections.entry(name).or_insert_with(|| json!([]));
        section.as_array_mut().unwrap().append(&mut items);
    };
    let initial = engine.dashboard(owner, None).unwrap();
    for section in [
        "periods with data",
        "totals per period",
        "spending by category",
        "cash flow",
        "recurring series",
        "hidden series",
        "fixed costs",
        "variable spending",
        "forecast",
    ] {
        add(section, Vec::new());
    }
    if initial.months.is_empty() {
        return;
    }
    let months: Vec<String> = initial.months.iter().map(ToString::to_string).collect();
    add(
        "periods with data",
        vec![json!({ "years": initial.years, "months": months })],
    );
    for (name, period) in periods(&initial) {
        let view = engine.dashboard(owner, period).unwrap();
        add("totals per period", vec![totals(&name, &view)]);
        add(
            "spending by category",
            slices(&name, &view, |ids| {
                let rows = engine.spending_details(owner, view.period, ids).unwrap();
                rows.into_iter()
                    .map(|row| json!({ "date": row.booking_date.to_string(), "amount": row.amount_cents }))
                    .collect()
            }),
        );
    }
    add("cash flow", cash_flow(&initial));
    add("recurring series", all_series(&initial.recurring));
    add("hidden series", all_series(&initial.hidden_series));
    let forecast = &initial.forecast;
    let (income, expense) = (forecast.fixed_income_cents, forecast.fixed_expense_cents);
    add(
        "fixed costs",
        vec![json!({ "income": income, "expense": expense })],
    );
    add("variable spending", vec![variable_spending(&initial)]);
    add("forecast", projection(&initial));
}

fn periods(view: &DashboardView) -> Vec<(String, Option<Period>)> {
    let named = [
        ("all", Period::AllTime),
        ("LAST_3M", Period::Last3Months),
        ("LAST_6M", Period::Last6Months),
        ("LAST_12M", Period::Last12Months),
        ("YEAR_TO_DATE", Period::YearToDate),
    ];
    let named = named.map(|(name, period)| (name.to_owned(), Some(period)));
    let years = view.years.iter();
    let years = years.map(|&year| (year.to_string(), Some(Period::Year(year))));
    let months = view.months.iter();
    let months = months.map(|&month| (month.to_string(), Some(Period::Month(month))));
    std::iter::once(("initial".to_owned(), None))
        .chain(named)
        .chain(years)
        .chain(months)
        .collect()
}

fn totals(period: &str, view: &DashboardView) -> Value {
    json!({
        "period": period,
        "netWorth": view.totals.net_worth_cents,
        "income": view.totals.income_cents,
        "expense": view.totals.expense_cents,
        "net": view.totals.net_cents,
        "isExpected": view.totals.is_income_expected,
    })
}

fn slices(
    period: &str,
    view: &DashboardView,
    rows: impl Fn(&[Option<String>]) -> Vec<Value>,
) -> Vec<Value> {
    let slices = view.spending.iter();
    slices
        .map(|slice| {
            json!({
                "period": period,
                "categories": slice.category_ids,
                "amount": slice.amount_cents,
                "rows": rows(&slice.category_ids),
            })
        })
        .collect()
}

fn cash_flow(view: &DashboardView) -> Vec<Value> {
    let months = view.cash_flow.months.iter().map(|totals| {
        json!({
            "month": totals.month.to_string(),
            "income": totals.income_cents,
            "expense": totals.expense_cents,
        })
    });
    months
        .chain([json!({ "peak": view.cash_flow.peak_cents })])
        .collect()
}

fn all_series(list: &[SeriesView]) -> Vec<Value> {
    list.iter().map(series).collect()
}

fn series(series: &SeriesView) -> Value {
    let (key, detected_label) = match &series.origin {
        SeriesOrigin::Detected {
            merchant_key,
            detected_label,
        } => (merchant_key.clone(), detected_label),
        SeriesOrigin::Manual { id } => (format!("manual:{id}"), &series.label),
    };
    let change = series.amount_change;
    json!({
        "key": key,
        "label": series.label,
        "detectedLabel": detected_label,
        "category": series.category_id,
        "cadence": series.cadence.name(),
        "amount": series.amount_cents,
        "nextDate": series.next_date.to_string(),
        "lastDate": series.last_date.to_string(),
        "isActive": series.is_active,
        "previousAmount": change.map(|change| change.previous_cents),
        "currentAmount": change.map(|change| change.current_cents),
        "changedOn": change.map(|change| change.since.to_string()),
    })
}

fn variable_spending(view: &DashboardView) -> Value {
    let variable = view.forecast.variable;
    json!({
        "mean": variable.map(|variable| variable.mean_cents),
        "deviation": variable.map(|variable| variable.std_dev_cents),
        "months": variable.map_or(0, |variable| variable.sample_months),
    })
}

fn projection(view: &DashboardView) -> Vec<Value> {
    let projection = view.forecast.projection.as_ref();
    let points = projection.map_or(&[][..], |projection| &projection.points);
    let point_item = |point: &vault_protocol::BalancePoint| {
        json!({
            "month": point.month.to_string(),
            "expected": point.expected_cents,
            "low": point.low_cents,
            "high": point.high_cents,
        })
    };
    points.iter().map(point_item).collect()
}

/// The inbox as the UI lists it.
fn review_inbox(engine: &Engine) -> Value {
    let rows = engine.review_inbox(None).unwrap();
    let filters = [
        ("NONE", CategoryFilter::Uncategorized),
        ("REVIEW", CategoryFilter::ToReview),
    ];
    let mut items = Vec::new();
    for (name, category) in filters {
        let filter = ListFilter {
            category,
            ..ListFilter::default()
        };
        items.extend(filter.apply(&rows).into_iter().map(|index| {
            let row = &rows[index];
            json!({ "filter": name, "id": row.id, "suggestion": row.suggested_category_id })
        }));
    }
    items.into()
}

fn match_counts(engine: &Engine) -> Value {
    let rules = engine.rules_view().unwrap().rules.into_iter();
    rules
        .map(|rule| {
            json!({
                "keyword": rule.keyword,
                "category": rule.category_id,
                "count": rule.match_count,
            })
        })
        .collect()
}

/// Line by line, but joined again the lines are the bytes of the file.
fn csv_export(engine: &Engine, folder: &Path) -> Value {
    let columns = [
        "Buchungsdatum",
        "Wertstellung",
        "Konto",
        "Zahlungspartner",
        "Verwendungszweck",
        "Art",
        "Betrag",
        "Kategorie",
    ]
    .map(str::to_owned);
    let file = folder.join("export.csv");
    let mut items: Vec<Value> = Vec::new();
    for account in engine.overview().unwrap().accounts {
        let rows = engine.account_view(&account.id).unwrap().transactions;
        let ids: Vec<String> = rows.into_iter().map(|row| row.id).collect();
        engine.export_transactions(&file, &ids, &columns).unwrap();
        let text = fs::read_to_string(&file).unwrap();
        let lines = text.split("\r\n");
        items.extend(lines.map(|line| json!({ "account": account.id, "line": line })));
    }
    items.into()
}

/// The ids are random, so the first ones are a sample that both sides can find.
fn explanations(engine: &Engine) -> Value {
    let rows = engine.transactions(None).unwrap().into_iter();
    let mut ids: Vec<String> = rows.map(|row| row.id).collect();
    ids.sort_unstable();
    ids.truncate(EXPLAINED);
    ids.into_iter()
        .map(|id| explanation_item(&engine.explain(&ExplainRequest::Transaction(id)).unwrap()))
        .collect()
}

fn explanation_item(explanation: &ExplanationView) -> Value {
    let kinds = explanation.allowed_kinds.iter().copied();
    let mut kinds: Vec<&str> = kinds.map(CategoryKind::name).collect();
    kinds.sort_unstable();
    let default = explanation.account_default.as_ref();
    let (outcome, category, source) = outcome(&explanation.outcome);
    let mut item = json!({
        "kinds": kinds,
        "accountDefault": default.map(|default| &default.category_id),
        "rules": matching_rules(explanation),
        "embeddingState": state_name(explanation.embedding.state),
        "strength": explanation.merge.statistical.as_ref().map(|it| f64::from(it.strength)),
        "merge": merge_name(explanation.merge.verdict),
        "outcome": outcome,
        "category": category,
        "source": source,
        "prototypes": explanation.category_count,
        "examples": explanation.example_count,
    });
    let object = item.as_object_mut().unwrap();
    object.append(&mut statistical_fields(explanation));
    item
}

fn matching_rules(explanation: &ExplanationView) -> Value {
    let rules = explanation.rules.iter();
    rules
        .map(|rule| {
            json!({
                "keyword": rule.keyword,
                "category": rule.category_id,
                "priority": rule.priority,
                "source": rule.source.name(),
                "position": rule.position,
                "verdict": match rule.verdict {
                    RuleVerdict::Winner => "WINNER",
                    RuleVerdict::OutRanked => "OUTRANKED",
                    RuleVerdict::WrongSign => "SIGN_REJECTED",
                    RuleVerdict::CategoryDisabled => "CATEGORY_DISABLED",
                },
            })
        })
        .collect()
}

fn statistical_fields(explanation: &ExplanationView) -> Sections {
    let details = explanation.statistical.details.as_ref();
    let decision = details.and_then(|details| details.decision.as_ref());
    let scores = details.map_or(&[][..], |details| &details.scores).iter();
    let scores = scores.map(|score| {
        json!({
            "category": score.category_id,
            "logScore": score.log_score,
            "share": score.share,
            "fits": score.is_admissible,
        })
    });
    let words = details.map_or(&[][..], |details| &details.words).iter();
    let words = words.map(|word| {
        json!({
            "word": word.word,
            "weight": word.weight,
            "towardWinner": word.toward_winner,
            "lift": word.lift,
        })
    });
    let fields = json!({
        "statisticalState": state_name(explanation.statistical.state),
        "statisticalDecision": decision,
        // Kotlin only has the confidence of a decision.
        "confidence": decision.and(details).map(|details| details.confidence),
        "scores": scores.collect::<Vec<_>>(),
        "words": words.collect::<Vec<_>>(),
        "unknownWords": details.map_or(&[][..], |details| &details.unknown_words),
    });
    fields.as_object().unwrap().clone()
}

fn outcome(outcome: &DecisionOutcome) -> (&'static str, Option<&String>, Option<&'static str>) {
    match outcome {
        DecisionOutcome::AccountDefault { category_id } => {
            ("ACCOUNT_DEFAULT", Some(category_id), None)
        }
        DecisionOutcome::Committed {
            category_id,
            source,
        } => ("COMMITTED", Some(category_id), Some(source.name())),
        DecisionOutcome::Suggested { category_id } => ("SUGGESTED", Some(category_id), None),
        DecisionOutcome::Nothing => ("NOTHING", None, None),
    }
}

const fn state_name(state: ModelState) -> &'static str {
    match state {
        ModelState::Ran => "RAN",
        ModelState::SwitchedOff => "SWITCHED_OFF",
        ModelState::Missing => "MODEL_MISSING",
        ModelState::Untrained => "UNTRAINED",
    }
}

const fn merge_name(verdict: MergeVerdict) -> &'static str {
    match verdict {
        MergeVerdict::Nothing => "NOTHING",
        MergeVerdict::OnlyStatistical => "ONLY_STATISTICAL",
        MergeVerdict::OnlyEmbedding => "ONLY_EMBEDDING",
        MergeVerdict::Agreed => "AGREED",
        MergeVerdict::StatisticalStronger => "STATISTICAL_STRONGER",
        MergeVerdict::EmbeddingStronger => "EMBEDDING_STRONGER",
    }
}
