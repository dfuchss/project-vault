//! An explanation: the result first, then the steps in the order the classifier takes them.

use super::explain_step::{Column, OpenSteps, PlainStep, Step};
use super::explanation_models::{EmbeddingPart, StatisticalPart};
use super::labels::{CategoryName, CategoryTag, category_name};
use crate::components::chip::{Badge, BadgeKind};
use crate::components::icon::Icon;
use crate::format;
use crate::i18n::{Language, classification as texts, dialogs, use_language};
use crate::state::localized;
use crate::vault_data::VaultData;
use leptos::prelude::*;
use vault_protocol::{
    AccountDefault, CategoryKind, CategorySource, DecisionOutcome, ExplanationView, MatchingRule,
    MergeStep, MergeVerdict, Proposal, RuleVerdict,
};

#[component]
pub(super) fn ExplanationPanel(
    explanation: ExplanationView,
    open_steps: OpenSteps,
) -> impl IntoView {
    let language = use_language();
    let ExplanationView {
        text,
        amount_cents,
        allowed_kinds,
        account_default,
        rules,
        statistical,
        embedding,
        merge,
        outcome,
        category_count,
        example_count,
    } = explanation;
    let rule_decided =
        account_default.is_none() && matches!(outcome, DecisionOutcome::Committed { .. });
    let basis = move || {
        let language = language.get();
        format!(
            "{} {}",
            texts::explain_model_basis(
                language,
                &format::count(category_count),
                &format::count(example_count)
            ),
            texts::explain_now_note(language)
        )
    };
    view! {
        <Outcome text amount_cents outcome />
        {account_default.map(|default| view! { <AccountDefaultNote default /> })}
        <SignStep amount_cents allowed_kinds open=open_steps.sign />
        <RulesStep rules open=open_steps.rules />
        {rule_decided
            .then(|| {
                view! { <p class="explain-note">{localized(texts::explain_not_consulted)}</p> }
            })}
        <StatisticalPart step=statistical open=open_steps.statistical />
        <EmbeddingPart step=embedding open=open_steps.embedding />
        <MergePart merge open=open_steps.merge />
        <p class="secondary classification-hint">{basis}</p>
    }
}

/// What was asked, and what comes of it.
#[component]
fn Outcome(text: String, amount_cents: i64, outcome: DecisionOutcome) -> impl IntoView {
    let language = use_language();
    let (icon, tone, category_id) = match &outcome {
        DecisionOutcome::AccountDefault { category_id }
        | DecisionOutcome::Committed { category_id, .. } => {
            (icondata::LuCircleCheck, "committed", Some(category_id))
        }
        DecisionOutcome::Suggested { category_id } => {
            (icondata::LuCircleHelp, "suggested", Some(category_id))
        }
        DecisionOutcome::Nothing => (icondata::LuCircleDashed, "nothing", None),
    };
    let tag = category_id.map(|id| view! { <CategoryTag id=id.clone() /> });
    let sentence = move || outcome_text(language.get(), &outcome);
    view! {
        <section class=format!("card explain-outcome {tone}")>
            <h2>{localized(texts::explain_outcome_header)}</h2>
            <p class="explain-asked">
                <span class="ellipsis">{text}</span>
                <span class="tabular">{format::money(amount_cents)}</span>
            </p>
            <div class="explain-decision">
                <Icon icon />
                {tag}
                <span class="decision-text">{sentence}</span>
            </div>
        </section>
    }
}

fn outcome_text(language: Language, outcome: &DecisionOutcome) -> String {
    match outcome {
        DecisionOutcome::AccountDefault { .. } => {
            texts::explain_outcome_account_default(language).to_owned()
        }
        DecisionOutcome::Committed { source, .. } => {
            let source = match source {
                CategorySource::SeedRule => texts::built_in_rule(language),
                CategorySource::UserRule | CategorySource::Manual => texts::learned_rule(language),
            };
            texts::explain_outcome_committed(language, source)
        }
        DecisionOutcome::Suggested { .. } => texts::explain_outcome_suggested(language).to_owned(),
        DecisionOutcome::Nothing => texts::explain_outcome_nothing(language).to_owned(),
    }
}

/// The type of the account decided, so everything below only might have happened.
#[component]
fn AccountDefaultNote(default: AccountDefault) -> impl IntoView {
    let data = expect_context::<VaultData>();
    let language = use_language();
    let text = move || {
        let category = category_name(data, &default.category_id);
        texts::explain_account_default(
            language.get(),
            dialogs::account_type_label(default.account_type),
            category.as_ref().unwrap_or(&default.category_id),
        )
    };
    view! { <p class="explain-note">{text}</p> }
}

/// Which kinds of categories the sign of the amount allows.
#[component]
fn SignStep(
    amount_cents: i64,
    allowed_kinds: Vec<CategoryKind>,
    open: RwSignal<bool>,
) -> impl IntoView {
    let data = expect_context::<VaultData>();
    let language = use_language();
    let intro = move || {
        if amount_cents == 0 {
            texts::explain_sign_zero(language.get()).to_owned()
        } else {
            texts::explain_sign_intro(language.get(), &format::money(amount_cents))
        }
    };
    let kinds = CategoryKind::ALL
        .iter()
        .map(|&kind| view! { <KindMark kind allowed=allowed_kinds.contains(&kind) /> })
        .collect_view();
    let ruled_out = Memo::new(move |_| {
        data.overview.with(|overview| {
            let enabled = overview
                .iter()
                .flat_map(|overview| &overview.categories)
                .filter(|category| category.enabled);
            let (allowed, others): (Vec<_>, Vec<_>) =
                enabled.partition(|category| allowed_kinds.contains(&category.kind));
            let names: Vec<_> = others
                .iter()
                .map(|category| category.name.clone())
                .collect();
            (allowed.len(), names)
        })
    });
    let counts = move || {
        let (allowed, others) = ruled_out.get();
        let language = language.get();
        format!(
            "{} · {}",
            texts::explain_admissible(language, allowed),
            texts::explain_ruled_out(language, others.len())
        )
    };
    view! {
        <Step
            title=texts::explain_sign_header
            open
            finding=view! { <span class="kind-marks">{kinds}</span> }.into_any()
        >
            <p>{intro}</p>
            <p class="secondary">{counts}</p>
            <Show when=move || ruled_out.with(|(_, others)| !others.is_empty())>
                // By name: a rule that should have won usually leads to one of these.
                <p>{move || ruled_out.with(|(_, others)| others.join(" · "))}</p>
                <p class="secondary classification-hint">
                    {localized(texts::explain_ruled_out_hint)}
                </p>
            </Show>
        </Step>
    }
}

#[component]
fn KindMark(kind: CategoryKind, allowed: bool) -> impl IntoView {
    let language = use_language();
    let (icon, state) = if allowed {
        (icondata::LuCheck, texts::explain_kind_allowed as fn(_) -> _)
    } else {
        (icondata::LuX, texts::explain_kind_excluded as fn(_) -> _)
    };
    view! {
        <span class="kind-mark" class:allowed=allowed>
            <Icon icon />
            {move || dialogs::kind_label(language.get(), kind)}
            <span class="visually-hidden">" " {localized(state)}</span>
        </span>
    }
}

/// Every rule whose keyword occurs, those that lost included.
#[component]
fn RulesStep(rules: Vec<MatchingRule>, open: RwSignal<bool>) -> impl IntoView {
    if rules.is_empty() {
        return view! {
            <PlainStep
                title=texts::explain_rules_header
                finding=texts::explain_no_rule_matches
            />
        }
        .into_any();
    }
    let language = use_language();
    let winner = rules
        .iter()
        .find(|rule| rule.verdict == RuleVerdict::Winner)
        .map(|rule| rule.keyword.clone());
    let finding = move || match &winner {
        Some(keyword) => texts::explain_rule_wins(language.get(), keyword),
        None => texts::explain_no_rule_admissible(language.get()).to_owned(),
    };
    let rows = rules
        .into_iter()
        .map(|rule| view! { <MatchingRuleRow rule /> })
        .collect_view();
    view! {
        <Step title=texts::explain_rules_header open finding=finding.into_any()>
            <p class="secondary classification-hint">{localized(texts::explain_rules_intro)}</p>
            <table class="explain-table rules">
                <thead>
                    <tr>
                        <Column title=texts::column_keyword />
                        <Column title=texts::column_category />
                        <Column title=texts::column_priority number=true />
                        <Column title=texts::column_position number=true />
                        <Column title=texts::column_verdict />
                    </tr>
                </thead>
                <tbody>{rows}</tbody>
            </table>
        </Step>
    }
    .into_any()
}

#[component]
fn MatchingRuleRow(rule: MatchingRule) -> impl IntoView {
    let language = use_language();
    let source = rule.source;
    view! {
        <tr class:winner=rule.verdict == RuleVerdict::Winner>
            <td>
                <span class="rule-keyword">
                    <span class="ellipsis">{rule.keyword}</span>
                    <span class="secondary">
                        {move || texts::rule_source_label(language.get(), source)}
                    </span>
                </span>
            </td>
            <td>
                <CategoryName id=rule.category_id />
            </td>
            <td class="number">{rule.priority}</td>
            <td class="number">{rule.position}</td>
            <td>
                <VerdictBadge verdict=rule.verdict />
            </td>
        </tr>
    }
}

#[component]
pub(super) fn VerdictBadge(verdict: RuleVerdict) -> impl IntoView {
    let (kind, text) = match verdict {
        RuleVerdict::Winner => (BadgeKind::Success, texts::verdict_winner as fn(_) -> _),
        RuleVerdict::OutRanked => (BadgeKind::Neutral, texts::verdict_outranked as fn(_) -> _),
        RuleVerdict::WrongSign => (
            BadgeKind::Danger,
            texts::verdict_sign_rejected as fn(_) -> _,
        ),
        RuleVerdict::CategoryDisabled => (BadgeKind::Accent, texts::verdict_disabled as fn(_) -> _),
    };
    view! { <Badge kind>{localized(text)}</Badge> }
}

/// How the suggestions of the two models become one.
#[component]
fn MergePart(merge: MergeStep, open: RwSignal<bool>) -> impl IntoView {
    let finding = match merge.verdict {
        MergeVerdict::Nothing => texts::explain_merge_nothing,
        MergeVerdict::Agreed => texts::explain_merge_agreed,
        MergeVerdict::OnlyStatistical => texts::explain_merge_only_stat,
        MergeVerdict::OnlyEmbedding => texts::explain_merge_only_emb,
        MergeVerdict::StatisticalStronger => texts::explain_merge_stat_stronger,
        MergeVerdict::EmbeddingStronger => texts::explain_merge_emb_stronger,
    };
    if merge.verdict == MergeVerdict::Nothing {
        return view! { <PlainStep title=texts::explain_merge_header finding /> }.into_any();
    }
    let merged = merge.category_id;
    view! {
        <Step title=texts::explain_merge_header open finding=localized(finding).into_any()>
            <p class="secondary classification-hint">{localized(texts::explain_merge_intro)}</p>
            <table class="explain-table merge">
                <thead>
                    <tr>
                        <Column title=texts::tab_models />
                        <Column title=texts::column_category />
                        <Column title=texts::column_strength number=true />
                    </tr>
                </thead>
                <tbody>
                    <ProposalRow
                        model=texts::statistical_model_name
                        proposal=merge.statistical
                        merged=merged.clone()
                    />
                    <ProposalRow
                        model=texts::embedding_model_name
                        proposal=merge.embedding
                        merged
                    />
                </tbody>
            </table>
        </Step>
    }
    .into_any()
}

#[component]
fn ProposalRow(
    model: fn(Language) -> &'static str,
    proposal: Option<Proposal>,
    merged: Option<String>,
) -> impl IntoView {
    let won = proposal
        .as_ref()
        .is_some_and(|proposal| merged.as_ref() == Some(&proposal.category_id));
    let strength = proposal.as_ref().map_or_else(
        || "–".to_owned(),
        |proposal| format::decimal(proposal.strength.into(), 3),
    );
    view! {
        <tr class:winner=won>
            <td>{localized(model)}</td>
            <td>
                {match proposal {
                    Some(proposal) => {
                        view! {
                            <span class="proposal">
                                <CategoryName id=proposal.category_id />
                                {won.then(|| view! { <VerdictBadge verdict=RuleVerdict::Winner /> })}
                            </span>
                        }
                            .into_any()
                    }
                    None => "–".into_any(),
                }}
            </td>
            <td class="number">{strength}</td>
        </tr>
    }
}
