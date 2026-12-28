//! What the two models made of a text, with their numbers.

use super::explain_step::{Bar, Column, PlainStep, Step, signed};
use super::explanation::VerdictBadge;
use super::labels::{CategoryName, category_name};
use crate::format;
use crate::i18n::{Language, classification as texts, use_language};
use crate::state::localized;
use crate::vault_data::VaultData;
use leptos::prelude::*;
use vault_protocol::{
    EmbeddingDetails, EmbeddingStep, ModelState, RuleVerdict, SimilarCategory, StatisticalDetails,
    StatisticalScore, StatisticalStep, WordEvidence,
};

/// So many words and categories at most; the rest only counts.
const MAX_ROWS: usize = 12;

/// Why a model did not run.
fn not_run(state: ModelState) -> fn(Language) -> &'static str {
    match state {
        ModelState::SwitchedOff => texts::explain_tier_switched_off,
        ModelState::Missing => texts::explain_tier_model_missing,
        ModelState::Untrained | ModelState::Ran => texts::explain_tier_untrained,
    }
}

/// "+3 more" below a table that shows only the first rows.
#[component]
fn MoreRows(total: usize) -> impl IntoView {
    let language = use_language();
    (total > MAX_ROWS).then(|| {
        view! {
            <p class="secondary classification-hint">
                {move || texts::explain_more_rows(language.get(), total - MAX_ROWS)}
            </p>
        }
    })
}

#[component]
pub(super) fn StatisticalPart(step: StatisticalStep, open: RwSignal<bool>) -> impl IntoView {
    let title = texts::explain_statistical_header;
    let Some(details) = step.details else {
        return view! { <PlainStep title finding=not_run(step.state) /> }.into_any();
    };
    let finding = statistical_finding(&details, step.threshold).into_any();
    let StatisticalDetails {
        decision,
        scores,
        words,
        unknown_words,
        ..
    } = details;
    let nothing_known = words.is_empty();
    view! {
        <Step title open finding>
            <WordTable words />
            <UnknownWords unknown_words nothing_known />
            <ScoreTable scores decision />
        </Step>
    }
    .into_any()
}

fn statistical_finding(
    details: &StatisticalDetails,
    threshold: f64,
) -> impl Fn() -> String + use<> {
    let data = expect_context::<VaultData>();
    let language = use_language();
    let decision = details.decision.clone();
    let has_scores = details.scores.iter().any(|score| score.is_admissible);
    let confidence = format::decimal(details.confidence, 3);
    let threshold = format::decimal(threshold, 2);
    move || {
        let language = language.get();
        match &decision {
            Some(id) => {
                let category = category_name(data, id);
                let category = category.as_ref().unwrap_or(id);
                texts::explain_stat_decision(language, category, &confidence, &threshold)
            }
            None if !has_scores => texts::explain_stat_no_vocabulary(language).to_owned(),
            None => texts::explain_stat_no_decision(language, &confidence, &threshold),
        }
    }
}

/// The words by lift: how far each pushed the winner ahead of the runner-up.
#[component]
fn WordTable(words: Vec<WordEvidence>) -> impl IntoView {
    if words.is_empty() {
        return ().into_any();
    }
    let total = words.len();
    let most = words
        .iter()
        .map(|word| word.lift.abs())
        .fold(f64::MIN_POSITIVE, f64::max);
    let rows = words
        .into_iter()
        .take(MAX_ROWS)
        .map(|word| {
            view! {
                <tr>
                    <td>
                        <span class="ellipsis">{word.word}</span>
                    </td>
                    <td class="number">{format::decimal(word.weight, 3)}</td>
                    <td class="number">{signed(word.toward_winner, 3)}</td>
                    <td class="number">{signed(word.lift, 3)}</td>
                    <td>
                        <Bar fraction=word.lift.abs() / most negative=word.lift < 0.0 />
                    </td>
                </tr>
            }
        })
        .collect_view();
    view! {
        <h4>{localized(texts::explain_token_evidence)}</h4>
        <p class="secondary classification-hint">
            {localized(texts::explain_token_evidence_hint)}
        </p>
        <table class="explain-table words">
            <thead>
                <tr>
                    <Column title=texts::column_token />
                    <Column title=texts::column_weight number=true />
                    <Column title=texts::column_toward number=true />
                    <Column title=texts::column_lift number=true />
                    <td />
                </tr>
            </thead>
            <tbody>{rows}</tbody>
        </table>
        <MoreRows total />
    }
    .into_any()
}

#[component]
fn UnknownWords(unknown_words: Vec<String>, nothing_known: bool) -> impl IntoView {
    let language = use_language();
    let count = unknown_words.len();
    if count == 0 {
        return ().into_any();
    }
    let mut listed = unknown_words
        .into_iter()
        .take(MAX_ROWS)
        .collect::<Vec<_>>()
        .join(" · ");
    if count > MAX_ROWS {
        listed.push_str(" …");
    }
    view! {
        <p class="secondary">
            {move || texts::explain_unknown_tokens(language.get(), count)} ": " {listed}
        </p>
        {nothing_known.then(|| view! { <p>{localized(texts::explain_all_unknown)}</p> })}
    }
    .into_any()
}

/// Where every category the sign allows came out.
#[component]
fn ScoreTable(scores: Vec<StatisticalScore>, decision: Option<String>) -> impl IntoView {
    let scores: Vec<_> = scores
        .into_iter()
        .filter(|score| score.is_admissible)
        .collect();
    if scores.is_empty() {
        return ().into_any();
    }
    let total = scores.len();
    let rows = scores
        .into_iter()
        .take(MAX_ROWS)
        .map(|score| {
            let won = decision.as_ref() == Some(&score.category_id);
            view! {
                <tr class:winner=won>
                    <td>
                        <CategoryName id=score.category_id />
                    </td>
                    <td class="number">{format::decimal(score.log_score, 3)}</td>
                    <td class="number">{format::decimal(score.share * 100.0, 1)} "\u{a0}%"</td>
                    <td>
                        <Bar fraction=score.share />
                    </td>
                </tr>
            }
        })
        .collect_view();
    view! {
        <h4>{localized(texts::explain_class_scores)}</h4>
        <p class="secondary classification-hint">{localized(texts::explain_share_hint)}</p>
        <table class="explain-table scores">
            <thead>
                <tr>
                    <Column title=texts::column_category />
                    <Column title=texts::column_log_score number=true />
                    <Column title=texts::column_share number=true />
                    <td />
                </tr>
            </thead>
            <tbody>{rows}</tbody>
        </table>
        <MoreRows total />
    }
    .into_any()
}

#[component]
pub(super) fn EmbeddingPart(step: EmbeddingStep, open: RwSignal<bool>) -> impl IntoView {
    let title = texts::explain_embedding_header;
    let Some(details) = step.details else {
        return view! { <PlainStep title finding=not_run(step.state) /> }.into_any();
    };
    let Some(finding) = embedding_finding(&details, step.min_margin) else {
        return view! { <PlainStep title finding=texts::explain_emb_no_candidates /> }.into_any();
    };
    let winner = details.winner.map(|winner| winner.category_id);
    view! {
        <Step title open finding=finding.into_any()>
            <p class="secondary classification-hint">{localized(texts::explain_cosine_hint)}</p>
            <CosineTable scores=details.scores winner />
        </Step>
    }
    .into_any()
}

/// The lead that decided; None without a category to compare.
fn embedding_finding(
    details: &EmbeddingDetails,
    min_margin: f64,
) -> Option<impl Fn() -> String + use<>> {
    let language = use_language();
    let similarity = |category: &Option<SimilarCategory>| {
        let similarity = category.as_ref().map_or(0.0, |found| found.similarity);
        format::decimal(similarity.into(), 4)
    };
    details.winner.as_ref()?;
    let winner = similarity(&details.winner);
    let runner_up = similarity(&details.runner_up);
    let margin = format::decimal(details.margin?.into(), 4);
    let bar = format::decimal(min_margin, 3);
    let is_enough = details.decision.is_some();
    Some(move || {
        let language = language.get();
        let verdict = if is_enough {
            texts::explain_margin_cleared(language, &bar)
        } else {
            texts::explain_margin_missed(language, &bar)
        };
        let line = texts::explain_margin_line(language, &winner, &runner_up, &margin);
        format!("{line}, {verdict}")
    })
}

#[component]
fn CosineTable(scores: Vec<SimilarCategory>, winner: Option<String>) -> impl IntoView {
    let total = scores.len();
    let shown: Vec<_> = scores.into_iter().take(MAX_ROWS).collect();
    // All cosines are close together, so the bars show the differences and not the values.
    let similarities = || shown.iter().map(|score| f64::from(score.similarity));
    let lowest = similarities().fold(f64::INFINITY, f64::min);
    let highest = similarities().fold(f64::NEG_INFINITY, f64::max);
    let span = (highest - lowest).max(f64::MIN_POSITIVE);
    let rows = shown
        .into_iter()
        .map(|score| {
            let won = winner.as_ref() == Some(&score.category_id);
            let similarity = f64::from(score.similarity);
            view! {
                <tr class:winner=won class:ruled-out=!score.is_admissible>
                    <td>
                        <span class="proposal">
                            <CategoryName id=score.category_id />
                            {(!score.is_admissible)
                                .then(|| view! { <VerdictBadge verdict=RuleVerdict::WrongSign /> })}
                        </span>
                    </td>
                    <td class="number">{format::decimal(similarity, 4)}</td>
                    <td>
                        <Bar fraction=(similarity - lowest) / span />
                    </td>
                </tr>
            }
        })
        .collect_view();
    view! {
        <table class="explain-table cosines">
            <thead>
                <tr>
                    <Column title=texts::column_category />
                    <Column title=texts::column_cosine number=true />
                    <td />
                </tr>
            </thead>
            <tbody>{rows}</tbody>
        </table>
        <MoreRows total />
    }
    .into_any()
}
