//! Repeats the recorded steps of a synthetic household and compares every result with the fixed
//! reference data in `fixtures/golden/engine*.json`, exported once from app version 0.5.

use std::{
    cell::RefCell,
    collections::{BTreeMap, HashMap},
    path::{Path, PathBuf},
    sync::Arc,
};

use jiff::civil::date;
use serde_json::{Map, Value, json};
use tempfile::TempDir;
use vault_classification::{Embedder, NoopEmbedder};
use vault_engine::Engine;
use vault_protocol::{
    AccountType, Bank, BulkAssignment, CalendarMonth, CategoryInput, CategoryKind,
    ClassificationOutcome, ClassifierSettings, CommandError, DashboardView, DecisionOutcome,
    ExplainRequest, ExplanationView, ForecastView, ImportOutcome, ImportReview, ManualSeriesInput,
    MergeVerdict, NewAccountInput, Period, PreviewContent, RerunScope, RuleInput, RuleVerdict,
    SeriesOrigin, SeriesView, StatementCheck,
};
use vault_store::{Transaction, Vault};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(name)
}

fn string(value: &Value) -> &str {
    value.as_str().unwrap()
}

fn strings(value: &Value) -> Vec<String> {
    let values = value.as_array().unwrap().iter();
    values.map(|value| string(value).to_owned()).collect()
}

/// The vault of the household and what the steps need to refer to each other.
struct Household {
    folder: TempDir,
    engine: Engine,
    golden: Value,
    profile: String,
    accounts: Vec<(String, String)>,
    states: RefCell<HashMap<String, String>>,
    assigned: Option<BulkAssignment>,
}

impl Household {
    fn new(golden: &str, embedder: impl Embedder + 'static) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let golden = std::fs::read_to_string(fixture("golden").join(golden)).unwrap();
        let golden: Value = serde_json::from_str(&golden).unwrap();
        for file in golden["files"].as_array().unwrap() {
            let path = folder.path().join(string(&file["name"]));
            std::fs::write(path, string(&file["text"])).unwrap();
        }
        let engine = Engine::create(&folder.path().join("v.pvault"), Arc::new(embedder)).unwrap();
        let engine = engine.with_today(date(2026, 10, 20));
        let profile = engine.add_profile("Alice", Some("#445566")).unwrap();
        Self {
            folder,
            engine,
            golden,
            profile,
            accounts: Vec::new(),
            states: RefCell::default(),
            assigned: None,
        }
    }

    fn section(&self, name: &str) -> Vec<Value> {
        self.golden[name].as_array().unwrap().clone()
    }

    fn vault(&self) -> Vault {
        Vault::open(self.engine.path()).unwrap()
    }

    fn account(&self, name: &Value) -> &str {
        let mut accounts = self.accounts.iter();
        &accounts.find(|(known, _)| known == name).unwrap().1
    }

    fn transactions(&self) -> Vec<Transaction> {
        let vault = self.vault();
        let accounts = self.accounts.iter();
        accounts
            .flat_map(|(_, id)| vault.transactions(id).unwrap())
            .collect()
    }

    fn transaction_id(&self, hash: &Value) -> String {
        let mut transactions = self.transactions().into_iter();
        transactions.find(|row| row.dedup_hash == *hash).unwrap().id
    }

    fn category_name(&self, id: Option<&str>) -> Option<String> {
        let overview = self.engine.overview().unwrap();
        id.map(|id| overview.category(id).unwrap().name.clone())
    }

    /// The balances, and the transactions whose category changed since the last call.
    fn state(&self) -> (Value, Value) {
        let overview = self.engine.overview().unwrap();
        let balances: Map<String, Value> = self
            .accounts
            .iter()
            .map(|(name, id)| {
                (
                    name.clone(),
                    overview.account(id).unwrap().balance_cents.into(),
                )
            })
            .collect();
        let name = |id: &Option<String>| {
            let category = id.as_deref().map(|id| overview.category(id).unwrap());
            category
                .map_or("null", |category| &category.name)
                .to_owned()
        };
        let mut changes = BTreeMap::new();
        let mut states = self.states.borrow_mut();
        for row in self.transactions() {
            let source = row.category_source.map_or("null", |source| source.name());
            let category = name(&row.category_id);
            let state = format!("{category}|{source}|{}", name(&row.suggested_category_id));
            if states.insert(row.dedup_hash.clone(), state.clone()) != Some(state.clone()) {
                changes.insert(row.dedup_hash, state);
            }
        }
        (balances.into(), json!(changes))
    }

    /// Does what the step says and returns the numbers that the reference has for it.
    fn perform(&mut self, step: &Value) -> Value {
        match string(&step["action"]) {
            "addAccount" => self.add_account(step),
            "import" => return self.import(step),
            "correct" => return self.correct(step),
            "applyToOne" => {
                let id = self.transaction_id(&step["hash"]);
                let applied = self.engine.apply_to_one(&id, string(&step["category"]));
                applied.unwrap();
            }
            "bulkAssign" => {
                let hashes = step["hashes"].as_array().unwrap().iter();
                let ids: Vec<String> = hashes.map(|hash| self.transaction_id(hash)).collect();
                let assigned = self.engine.assign_category(&ids, string(&step["category"]));
                self.assigned = Some(assigned.unwrap());
            }
            "undo" => {
                let assigned = self.assigned.take().unwrap();
                self.engine.undo_assignment(&assigned).unwrap();
            }
            "settings" => {
                let settings = ClassifierSettings {
                    statistical_threshold: step["statisticalThreshold"].as_f64().unwrap(),
                    embedding_margin: step["embeddingMargin"].as_f64().unwrap(),
                    ..ClassifierSettings::default()
                };
                self.engine.save_classifier_settings(settings).unwrap();
            }
            "rerun" => return self.rerun(step),
            _ => self.change_categories(step).unwrap(),
        }
        json!({})
    }

    fn change_categories(&self, step: &Value) -> Result<(), CommandError> {
        let engine = &self.engine;
        match string(&step["action"]) {
            "addCategory" => {
                let category = CategoryInput {
                    name: string(&step["name"]).to_owned(),
                    kind: CategoryKind::Expense,
                    color: "#112233".to_owned(),
                    keywords: strings(&step["keywords"]),
                };
                engine.add_category(&category).map(drop)
            }
            "disableCategory" => engine.set_category_enabled(string(&step["category"]), false),
            "updateRule" => {
                let rule = RuleInput {
                    keyword: string(&step["newKeyword"]).to_owned(),
                    category_id: string(&step["newCategory"]).to_owned(),
                    priority: i32::try_from(step["priority"].as_i64().unwrap()).unwrap(),
                };
                engine.update_rule(&self.rule_id(step), &rule)
            }
            "deleteRule" => engine.delete_rule(&self.rule_id(step)),
            "restoreRule" => {
                let removed = engine.rules_view()?.removed_built_ins;
                let mut removed = removed.iter();
                let rule = removed.find(|rule| rule.keyword == step["keyword"]);
                engine.restore_rule(rule.unwrap())
            }
            other => panic!("unknown action {other}"),
        }
    }

    fn rule_id(&self, step: &Value) -> String {
        let mut rules = self.engine.rules_view().unwrap().rules.into_iter();
        let rule = rules
            .find(|rule| rule.keyword == step["keyword"] && rule.category_id == step["category"]);
        rule.unwrap().id
    }

    fn add_account(&mut self, step: &Value) {
        let owned = step["owned"].as_bool().unwrap();
        let account = NewAccountInput {
            name: string(&step["account"]).to_owned(),
            bank: Bank::from_name(string(&step["bank"])).unwrap(),
            account_type: AccountType::from_name(string(&step["type"])).unwrap(),
            iban: String::new(),
            owner_ids: owned.then(|| self.profile.clone()).into_iter().collect(),
        };
        let id = self.engine.add_account(&account).unwrap();
        self.accounts.push((account.name, id));
    }

    fn import(&self, step: &Value) -> Value {
        let name = string(&step["file"]);
        let path = if Path::new(name).extension().is_some_and(|it| it == "pdf") {
            fixture("pdf").join(name)
        } else {
            self.folder.path().join(name)
        };
        let account = self.account(&step["account"]);
        let review = self
            .engine
            .review_import(account, &[path], &|_| ())
            .unwrap();
        let outcome = self.engine.commit_import(review.id, &|_| ()).unwrap();
        import_numbers(&review, outcome)
    }

    fn correct(&self, step: &Value) -> Value {
        let id = self.transaction_id(&step["hash"]);
        let category = string(&step["category"]);
        let count = |keyword: &str| {
            let count = self.engine.count_keyword_matches(&id, category, keyword);
            count.unwrap()
        };
        let keyword = step["keyword"].as_str();
        let numbers = json!({
            "others": count(string(&step["derived"])),
            "matches": keyword.map(count),
        });
        self.engine.apply_and_learn(&id, category, keyword).unwrap();
        numbers
    }

    fn rerun(&self, step: &Value) -> Value {
        let counts = self.engine.rerun_counts().unwrap();
        let (scope, candidates) = if step["everything"] == true {
            (RerunScope::AllExceptManual, counts.all_except_manual)
        } else {
            (RerunScope::Uncategorized, counts.uncategorized)
        };
        let outcome = self.engine.rerun_classification(scope, &|_| ()).unwrap();
        let ClassificationOutcome {
            committed,
            suggested,
            embedding_failed,
        } = outcome.classification;
        assert!(!embedding_failed);
        json!({
            "candidates": candidates,
            "cleared": outcome.cleared,
            "committed": committed,
            "suggested": suggested,
        })
    }

    fn compare_steps(&mut self) {
        for (index, step) in self.section("steps").iter().enumerate() {
            let numbers = self.perform(step);
            for (name, number) in numbers.as_object().unwrap() {
                assert_eq!(*number, step[name], "{name} of step {index}");
            }
            let (balances, changes) = self.state();
            assert_eq!(balances, step["balances"], "step {index}");
            assert_eq!(changes, step["changes"], "step {index}");
        }
    }

    fn compare_explanations(&self) {
        for case in self.section("explanations") {
            let request = ExplainRequest::Sample {
                text: string(&case["text"]).to_owned(),
                amount_cents: case["amountCents"].as_i64().unwrap(),
            };
            let explanation = self.engine.explain(&request).unwrap();
            assert_eq!(self.explanation(&explanation), case);
        }
    }

    fn explanation(&self, explanation: &ExplanationView) -> Value {
        let name = |id: Option<&String>| self.category_name(id.map(String::as_str));
        let rules = explanation.rules.iter().map(|rule| {
            let verdict = match rule.verdict {
                RuleVerdict::Winner => "WINNER",
                RuleVerdict::OutRanked => "OUTRANKED",
                RuleVerdict::WrongSign => "WRONG_SIGN",
                RuleVerdict::CategoryDisabled => "CATEGORY_DISABLED",
            };
            let category = name(Some(&rule.category_id)).unwrap();
            format!("{}|{category}|{}|{verdict}", rule.keyword, rule.position)
        });
        let (outcome, category, source) = match &explanation.outcome {
            DecisionOutcome::AccountDefault { category_id } => {
                ("ACCOUNT_DEFAULT", Some(category_id), None)
            }
            DecisionOutcome::Committed {
                category_id,
                source,
            } => ("COMMITTED", Some(category_id), Some(source.name())),
            DecisionOutcome::Suggested { category_id } => ("SUGGESTED", Some(category_id), None),
            DecisionOutcome::Nothing => ("NOTHING", None, None),
        };
        let words = explanation.statistical.details.as_ref();
        let meaning = explanation.embedding.details.as_ref();
        json!({
            "text": explanation.text,
            "amountCents": explanation.amount_cents,
            "rules": rules.collect::<Vec<_>>(),
            "statistical": name(words.and_then(|details| details.decision.as_ref())),
            "embedding": name(meaning.and_then(|details| details.decision.as_ref())),
            "verdict": verdict_name(explanation.merge.verdict),
            "outcome": outcome,
            "category": name(category),
            "source": source,
            "prototypes": explanation.category_count,
            "examples": explanation.example_count,
        })
    }

    fn compare_match_counts(&self) {
        let rules = self.engine.rules_view().unwrap().rules;
        let mut counts: Vec<Value> = rules
            .iter()
            .filter(|rule| rule.match_count > Some(0))
            .map(|rule| {
                json!({
                    "keyword": rule.keyword,
                    "category": self.category_name(Some(&rule.category_id)),
                    "count": rule.match_count,
                })
            })
            .collect();
        let mut expected = self.section("matchCounts");
        counts.sort_by_key(Value::to_string);
        expected.sort_by_key(Value::to_string);
        assert_eq!(counts, expected);
    }

    /// The series are changed through the dashboard, as a user would.
    fn change_series(&self) {
        let listed = self.engine.dashboard(None, None).unwrap().recurring;
        let key = |label: &str| {
            let origins = listed.iter().map(|series| &series.origin);
            let mut keys = origins.filter_map(|origin| match origin {
                SeriesOrigin::Detected {
                    merchant_key,
                    detected_label,
                } => (detected_label == label).then_some(merchant_key),
                SeriesOrigin::Manual { .. } => None,
            });
            keys.next().unwrap()
        };
        let engine = &self.engine;
        engine
            .rename_series(key("Vermieter Immobilien"), "Miete")
            .unwrap();
        engine
            .set_series_hidden(key("Stadtwerke Musterstadt"), true)
            .unwrap();
        let club = ManualSeriesInput {
            label: "Verein".to_owned(),
            category_id: None,
            cadence: vault_protocol::Cadence::Yearly,
            amount_cents: -6000,
            next_date: "2027-01-15".parse().unwrap(),
        };
        engine.add_manual_series(&club).unwrap();
    }

    fn compare_dashboards(&self) {
        for case in self.section("dashboards") {
            let owned = case["owned"].as_bool().unwrap();
            let profile = owned.then_some(self.profile.as_str());
            let period = golden_period(string(&case["period"]));
            let view = self.engine.dashboard(profile, period).unwrap();
            let actual = self.dashboard(&view, profile);
            for (name, value) in actual.as_object().unwrap() {
                assert_eq!(*value, case[name], "{name} of {}", case["period"]);
            }
            let compared = actual.as_object().unwrap().len() + 2;
            assert_eq!(compared, case.as_object().unwrap().len());
        }
    }

    fn dashboard(&self, view: &DashboardView, profile: Option<&str>) -> Value {
        let slices = view.spending.iter().map(|slice| {
            let ids = &slice.category_ids;
            let rows = self.engine.spending_details(profile, view.period, ids);
            let rows = rows.unwrap().into_iter();
            let rows = rows.map(|row| format!("{} {}", row.booking_date, row.amount_cents));
            let categories = ids.iter().map(|id| self.category_name(id.as_deref()));
            json!({
                "categories": categories.collect::<Vec<_>>(),
                "amount": slice.amount_cents,
                "rows": rows.collect::<Vec<_>>(),
            })
        });
        let months = view.cash_flow.months.iter().map(|totals| {
            let (income, expense) = (totals.income_cents, totals.expense_cents);
            format!("{} {income} {expense}", totals.month)
        });
        let series = |list: &[SeriesView]| -> Vec<String> {
            list.iter().map(|series| self.series(series)).collect()
        };
        let forecast = &view.forecast;
        json!({
            "netWorth": view.totals.net_worth_cents,
            "income": view.totals.income_cents,
            "expense": view.totals.expense_cents,
            "net": view.totals.net_cents,
            "isExpected": view.totals.is_income_expected,
            "slices": slices.collect::<Vec<_>>(),
            "cashFlow": months.collect::<Vec<_>>(),
            "peak": view.cash_flow.peak_cents,
            "recurring": series(&view.recurring),
            "hidden": series(&view.hidden_series),
            "fixed": format!("{} {}", forecast.fixed_income_cents, forecast.fixed_expense_cents),
            "irregular": irregular(forecast),
            "projection": projection(forecast),
        })
    }

    fn series(&self, series: &SeriesView) -> String {
        let change = series.amount_change.map(|change| {
            let (previous, current) = (change.previous_cents, change.current_cents);
            format!("{previous}>{current}@{}", change.since)
        });
        let category = self.category_name(series.category_id.as_deref());
        [
            series.label.clone(),
            category.unwrap_or("null".to_owned()),
            series.cadence.name().to_owned(),
            series.amount_cents.to_string(),
            series.next_date.to_string(),
            series.last_date.to_string(),
            series.is_active.to_string(),
            change.unwrap_or("null".to_owned()),
        ]
        .join("|")
    }
}

fn import_numbers(review: &ImportReview, outcome: ImportOutcome) -> Value {
    assert_eq!(review.failures, []);
    let file = &review.files[0];
    let (rows, duplicates) = match &file.content {
        PreviewContent::Transactions { rows, duplicates } => (rows.len(), *duplicates),
        PreviewContent::Depot { positions, .. } => (positions.len(), 0),
    };
    json!({
        "ok": file.check == StatementCheck::Passed,
        "verifiable": file.check != StatementCheck::NotVerifiable,
        "rows": rows,
        "duplicates": duplicates,
        "warnings": file.warnings.len(),
        "stored": outcome.stored,
        "committed": outcome.classification.committed,
        "suggested": outcome.classification.suggested,
    })
}

fn irregular(forecast: &ForecastView) -> String {
    let irregular = forecast.irregular.unwrap();
    let (income, expense) = (irregular.income_cents, irregular.expense_cents);
    let deviation = irregular.std_dev_cents.unwrap();
    format!("{income} {expense} {deviation} {}", irregular.sample_months)
}

fn projection(forecast: &ForecastView) -> Vec<String> {
    let points = forecast.projection.as_ref().unwrap().points.iter();
    points
        .map(|point| {
            let (low, high) = (point.low_cents, point.high_cents);
            format!("{} {} {low} {high}", point.month, point.expected_cents)
        })
        .collect()
}

const fn verdict_name(verdict: MergeVerdict) -> &'static str {
    match verdict {
        MergeVerdict::Nothing => "NOTHING",
        MergeVerdict::OnlyStatistical => "ONLY_STATISTICAL",
        MergeVerdict::OnlyEmbedding => "ONLY_EMBEDDING",
        MergeVerdict::Agreed => "AGREED",
        MergeVerdict::StatisticalStronger => "STATISTICAL_STRONGER",
        MergeVerdict::EmbeddingStronger => "EMBEDDING_STRONGER",
    }
}

fn golden_period(name: &str) -> Option<Period> {
    let month = |text: &str| Period::Month(text.parse::<CalendarMonth>().unwrap());
    Some(match name {
        "initial" => return None,
        "all" => Period::AllTime,
        "last3" => Period::Last3Months,
        "last12" => Period::Last12Months,
        "yearToDate" => Period::YearToDate,
        "2025" => Period::Year(2025),
        other => month(other),
    })
}

#[test]
fn the_household_ends_up_as_recorded() {
    let mut household = Household::new("engine.json", NoopEmbedder);
    household.compare_steps();
    household.compare_explanations();
    household.compare_match_counts();
    household.change_series();
    household.compare_dashboards();
}

/// Only decisions are compared: the reference comes from another version of ONNX Runtime, which
/// rounds differently.
#[cfg(feature = "bundled-model")]
#[test]
fn the_household_ends_up_as_recorded_with_the_embedding_model() {
    let embedder = vault_classification::BundledEmbedder;
    let mut household = Household::new("engine_embeddings.json", embedder);
    household.compare_steps();
    household.compare_explanations();
}
