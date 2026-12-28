//! Explaining a decision by taking it again: the same rules, models and merge as an import, with
//! their working shown.

use vault_classification::{embedding, statistical};
use vault_protocol::{
    AccountDefault, AccountType, ClassifierSettings, DecisionOutcome, EmbeddingDetails,
    EmbeddingStep, ExplainRequest, ExplanationView, MatchingRule, MergeStep, ModelState,
    RuleVerdict, SimilarCategory, StatisticalDetails, StatisticalScore, StatisticalStep,
    WordEvidence, allowed_kinds_for_amount,
};
use vault_store::{Transaction, Vault};

use crate::{
    Engine, EngineResult,
    catalog::{Catalog, text_of},
    error::StepResult,
    lookup::{account, transaction},
    models::{TrainingData, embedding_proposal, merge, single, statistical_proposal},
    rules_pass::{account_default, category_source},
    settings::read_settings,
    vectors::Vectors,
};

struct Input {
    text: String,
    amount_cents: i64,
    /// `None` for a sample text.
    account_type: Option<AccountType>,
    catalog: Catalog,
    settings: ClassifierSettings,
    /// Learned from every account, while an import learns from its own account only.
    training: TrainingData,
}

/// What the two models say about the input.
struct ModelSteps {
    statistical: StatisticalStep,
    embedding: EmbeddingStep,
    merge: MergeStep,
}

impl Engine {
    /// Why a transaction or a sample text gets its category. The first call embeds the whole
    /// training data, which is slow; later ones only the new text.
    pub fn explain(&self, request: &ExplainRequest) -> EngineResult<ExplanationView> {
        let input = self.read(|vault| read_input(vault, request))?;
        let default = default_of(&input);
        let rules = matching_rules(&input);
        let models = model_steps(&input, &self.vectors);
        Ok(ExplanationView {
            allowed_kinds: allowed_kinds_for_amount(input.amount_cents).to_vec(),
            outcome: outcome(default.as_ref(), &rules, &models.merge),
            account_default: default,
            rules,
            statistical: models.statistical,
            embedding: models.embedding,
            merge: models.merge,
            category_count: input.training.category_count(),
            example_count: input.training.example_count(),
            text: input.text,
            amount_cents: input.amount_cents,
        })
    }
}

fn read_input(vault: &Vault, request: &ExplainRequest) -> StepResult<Input> {
    let (text, amount_cents, account_type) = match request {
        ExplainRequest::Transaction(id) => {
            let transaction = transaction(vault, id)?;
            let account = account(vault, &transaction.account_id)?;
            let text = text_of(&transaction);
            (text, transaction.amount_cents, Some(account.account_type))
        }
        ExplainRequest::Sample { text, amount_cents } => (text.clone(), *amount_cents, None),
    };
    let catalog = Catalog::read(vault)?;
    let mut transactions: Vec<Transaction> = Vec::new();
    for account in vault.accounts()? {
        transactions.extend(vault.transactions(&account.id)?);
    }
    Ok(Input {
        text,
        amount_cents,
        account_type,
        settings: read_settings(vault)?,
        training: TrainingData::new(&catalog, &transactions),
        catalog,
    })
}

fn default_of(input: &Input) -> Option<AccountDefault> {
    let account_type = input.account_type?;
    let category_id = account_default(account_type, &input.text, input.amount_cents)?;
    Some(AccountDefault {
        account_type,
        category_id: category_id.to_owned(),
    })
}

fn matching_rules(input: &Input) -> Vec<MatchingRule> {
    let Input {
        catalog,
        amount_cents,
        ..
    } = input;
    let accepts = |id: &str| catalog.is_enabled(id) && catalog.fits_amount(id, *amount_cents);
    let mut has_winner = false;
    catalog
        .all_rules()
        .explain(&input.text, accepts)
        .into_iter()
        .map(|candidate| {
            let rule = candidate.rule;
            let verdict = if candidate.accepted {
                let is_first = !std::mem::replace(&mut has_winner, true);
                if is_first {
                    RuleVerdict::Winner
                } else {
                    RuleVerdict::OutRanked
                }
            } else if catalog.is_enabled(&rule.category_id) {
                RuleVerdict::WrongSign
            } else {
                RuleVerdict::CategoryDisabled
            };
            MatchingRule {
                keyword: rule.keyword.clone(),
                category_id: rule.category_id.clone(),
                priority: rule.priority,
                source: rule.source,
                position: candidate.position,
                verdict,
            }
        })
        .collect()
}

fn model_steps(input: &Input, vectors: &Vectors) -> ModelSteps {
    let settings = &input.settings;
    let is_untrained = input.training.category_count() + input.training.example_count() == 0;
    let by_words = explain_by_words(input).filter(|_| !is_untrained);
    let by_meaning = if settings.embedding_enabled && !is_untrained {
        explain_by_meaning(input, vectors)
    } else {
        None
    };
    let state = |enabled: bool, ran: bool| match (enabled, is_untrained, ran) {
        (false, _, _) => ModelState::SwitchedOff,
        (true, _, true) => ModelState::Ran,
        (true, true, false) => ModelState::Untrained,
        (true, false, false) => ModelState::Missing,
    };
    let merge = merge(
        by_words
            .as_ref()
            .and_then(|explanation| explanation.decision.clone())
            .map(|decision| statistical_proposal(decision, settings)),
        by_meaning
            .as_ref()
            .and_then(|explanation| explanation.decision.clone())
            .map(|decision| embedding_proposal(decision, settings)),
    );
    ModelSteps {
        statistical: StatisticalStep {
            state: state(settings.statistical_enabled, by_words.is_some()),
            threshold: settings.statistical_threshold,
            details: by_words.map(statistical_details),
        },
        embedding: EmbeddingStep {
            state: state(settings.embedding_enabled, by_meaning.is_some()),
            min_margin: settings.embedding_margin,
            details: by_meaning.map(embedding_details),
        },
        merge,
    }
}

fn explain_by_words(input: &Input) -> Option<statistical::Explanation> {
    let settings = &input.settings;
    settings.statistical_enabled.then(|| {
        let model = input.training.statistical(settings.statistical_threshold);
        model.explain(&input.text, |id| {
            input.catalog.fits_amount(id, input.amount_cents)
        })
    })
}

/// `None` if there is no working model.
fn explain_by_meaning(input: &Input, vectors: &Vectors) -> Option<embedding::Explanation> {
    if !vectors.available() {
        return None;
    }
    let labeled = input.training.embedded_texts();
    let texts: Vec<&str> = labeled
        .iter()
        .map(|example| example.text.as_str())
        .collect();
    vectors.learn(&texts, &|_, _| ()).ok()?;
    let margin = single(input.settings.embedding_margin);
    let model = input.training.embedding(vectors, margin).ok()?;
    let query = vectors.of(&input.text).ok()?;
    Some(model.explain(&query, |id| {
        input.catalog.fits_amount(id, input.amount_cents)
    }))
}

fn statistical_details(explanation: statistical::Explanation) -> StatisticalDetails {
    StatisticalDetails {
        decision: explanation
            .decision
            .as_ref()
            .map(|decision| decision.category_id.clone()),
        confidence: confidence(&explanation.scores),
        scores: explanation
            .scores
            .into_iter()
            .map(|score| StatisticalScore {
                category_id: score.category_id,
                log_score: score.log_score,
                share: score.share,
                is_admissible: score.admissible,
            })
            .collect(),
        words: explanation
            .tokens
            .into_iter()
            .map(|token| WordEvidence {
                word: token.token,
                weight: token.weight,
                toward_winner: token.toward_winner,
                lift: token.lift,
            })
            .collect(),
        unknown_words: explanation.unknown_tokens,
    }
}

/// The confidence in the best admissible category: its softmax against the runner-up, as the model
/// computes it for a decision.
fn confidence(scores: &[statistical::ClassScore]) -> f64 {
    let mut best = scores.iter().filter(|score| score.admissible);
    match (best.next(), best.next()) {
        (None, _) => 0.0,
        (Some(_), None) => 1.0,
        (Some(winner), Some(runner_up)) => {
            1.0 / (1.0 + (runner_up.log_score - winner.log_score).exp())
        }
    }
}

fn embedding_details(explanation: embedding::Explanation) -> EmbeddingDetails {
    let scores: Vec<SimilarCategory> = explanation
        .scores
        .into_iter()
        .map(|score| SimilarCategory {
            category_id: score.category_id,
            similarity: score.similarity,
            is_admissible: score.admissible,
        })
        .collect();
    let find = |id: Option<String>| {
        let id = id?;
        scores.iter().find(|score| score.category_id == id).cloned()
    };
    EmbeddingDetails {
        decision: explanation.decision.map(|decision| decision.category_id),
        winner: find(explanation.winner),
        runner_up: find(explanation.runner_up),
        margin: explanation.margin,
        scores,
    }
}

fn outcome(
    default: Option<&AccountDefault>,
    rules: &[MatchingRule],
    merge: &MergeStep,
) -> DecisionOutcome {
    if let Some(default) = default {
        return DecisionOutcome::AccountDefault {
            category_id: default.category_id.clone(),
        };
    }
    if let Some(winner) = rules
        .iter()
        .find(|rule| rule.verdict == RuleVerdict::Winner)
    {
        return DecisionOutcome::Committed {
            category_id: winner.category_id.clone(),
            source: category_source(winner.source),
        };
    }
    match &merge.category_id {
        Some(category_id) => DecisionOutcome::Suggested {
            category_id: category_id.clone(),
        },
        None => DecisionOutcome::Nothing,
    }
}
