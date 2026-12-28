//! The keyword rules: the list with its filters, the tester and the removed built-in rules.

use super::labels::{CategoryTag, category_choices, category_name};
use super::load::{Loaded, Placeholder};
use super::rule_dialog::{DeleteRuleDialog, RuleDialog, RuleTarget};
use super::rule_filter::RuleFilter;
use super::rule_table::RuleTable;
use crate::api;
use crate::components::button::{Button, ButtonKind};
use crate::components::card::Card;
use crate::components::fields::TextInput;
use crate::components::icon::Icon;
use crate::components::search_field::SearchField;
use crate::components::select::{Choice, SelectPill};
use crate::components::submission::{Submission, SubmissionError};
use crate::format;
use crate::i18n::{classification as texts, common, use_language};
use crate::state::{Shell, localized};
use crate::vault_data::VaultData;
use leptos::prelude::*;
use std::collections::HashMap;
use std::time::Duration;
use vault_protocol::{BuiltInRule, RuleSource, RuleView, RulesView, WinningRule};

/// While typing, only the text the user settles on is worth a question to the backend.
pub(super) const TYPING_PAUSE: Duration = Duration::from_millis(200);

#[derive(Clone, Copy)]
pub(super) struct RulesState {
    data: VaultData,
    /// There at once.
    list: Loaded<u32, RulesView>,
    /// How many transactions contain a keyword, by keyword. Takes a second in a big vault.
    counts: Loaded<u32, HashMap<String, usize>>,
    search: RwSignal<String>,
    category_id: RwSignal<Option<String>>,
    source: RwSignal<Option<RuleSource>>,
    sample: RwSignal<String>,
}

impl RulesState {
    pub(super) fn new() -> Self {
        let shell = expect_context();
        Self {
            data: expect_context(),
            list: Loaded::new(shell),
            counts: Loaded::new(shell),
            search: RwSignal::new(String::new()),
            category_id: RwSignal::new(None),
            source: RwSignal::new(None),
            sample: RwSignal::new(String::new()),
        }
    }

    /// Asks only if the vault changed since the last time.
    fn fetch(self) {
        let version = self.data.version.get();
        self.list.fetch(version, api::rules_without_counts());
        self.counts.fetch(version, async {
            let view = api::rules_view().await?;
            let counted = view
                .rules
                .into_iter()
                .filter_map(|rule| Some((rule.keyword, rule.match_count?)));
            Ok(counted.collect())
        });
    }

    fn retry(self) {
        self.list.forget();
        self.counts.forget();
        untrack(|| self.fetch());
    }

    fn filter(self) -> RuleFilter {
        RuleFilter {
            search: self.search.get(),
            category_id: self.category_id.get(),
            source: self.source.get(),
        }
    }
}

#[component]
pub(super) fn RulesTab() -> impl IntoView {
    let state = expect_context::<RulesState>();
    let language = use_language();
    Effect::new(move |_| state.fetch());
    let editing = RwSignal::new(None::<RuleTarget>);
    let deleting = RwSignal::new(None::<RuleView>);
    let shown = Memo::new(move |_| {
        let filter = state.filter();
        let language = language.get();
        let names = |rule: &RuleView| {
            [
                category_name(state.data, &rule.category_id).unwrap_or_default(),
                texts::rule_source_label(language, rule.source).to_owned(),
            ]
        };
        state.list.value.with(|view| {
            view.as_ref()
                .map_or_default(|view| filter.apply(&view.rules, names))
        })
    });
    let removed = Memo::new(move |_| {
        state.list.value.with(|view| {
            view.as_ref()
                .map_or_default(|view| view.removed_built_ins.clone())
        })
    });
    view! {
        <div class="rules-layout">
            <Card class="rules-card">
                <RulesHead state shown editing />
                <Show
                    when=move || state.list.value.with(Option::is_some)
                    fallback=move || {
                        view! {
                            <Placeholder failed=state.list.failed retry=move || state.retry() />
                        }
                    }
                >
                    <RuleTable rules=shown counts=state.counts.value editing deleting />
                </Show>
            </Card>
            <div class="rules-side">
                <RuleTester state />
                <RemovedBuiltIns removed />
            </div>
        </div>
        <RuleDialog target=editing />
        <DeleteRuleDialog rule=deleting />
    }
}

/// The title, the explanation and the filters above the list.
#[component]
fn RulesHead(
    state: RulesState,
    shown: Memo<Vec<RuleView>>,
    editing: RwSignal<Option<RuleTarget>>,
) -> impl IntoView {
    let language = use_language();
    let total = move || {
        state
            .list
            .value
            .with(|view| view.as_ref().map_or(0, |view| view.rules.len()))
    };
    let title = move || {
        texts::rules_header(
            language.get(),
            &format::count(shown.with(Vec::len)),
            &format::count(total()),
        )
    };
    view! {
        <div class="card-head">
            <h2>{title}</h2>
            <Button kind=ButtonKind::Primary on_click=move || editing.set(Some(RuleTarget::New))>
                <Icon icon=icondata::LuPlus />
                {localized(texts::add_rule_button)}
            </Button>
        </div>
        <p class="secondary classification-hint">
            {localized(texts::rules_intro)} " " {localized(texts::matches_hint)}
        </p>
        <div class="rule-filters">
            <SearchField label=localized(texts::search_rules_placeholder) value=state.search />
            <CategoryFilterPill state />
            <SourceFilterPill state />
        </div>
    }
}

#[component]
fn CategoryFilterPill(state: RulesState) -> impl IntoView {
    let language = use_language();
    let choices = Signal::derive(move || {
        let all = Choice::new(None, common::all(language.get()));
        let categories = category_choices(state.data, None)
            .into_iter()
            .map(|choice| Choice {
                value: Some(choice.value),
                label: choice.label,
                color: choice.color,
            });
        std::iter::once(all).chain(categories).collect::<Vec<_>>()
    });
    view! {
        <SelectPill
            label=localized(texts::column_category)
            choices
            value=Signal::derive(move || Some(state.category_id.get()))
            active=Signal::derive(move || state.category_id.with(Option::is_some))
            on_select=move |chosen| state.category_id.set(chosen)
        />
    }
}

#[component]
fn SourceFilterPill(state: RulesState) -> impl IntoView {
    let language = use_language();
    let choices = Signal::derive(move || {
        let language = language.get();
        let sources = RuleSource::ALL
            .iter()
            .map(|&source| Choice::new(Some(source), texts::rule_source_label(language, source)));
        std::iter::once(Choice::new(None, texts::source_any(language)))
            .chain(sources)
            .collect::<Vec<_>>()
    });
    view! {
        <SelectPill
            label=localized(texts::source_prefix)
            choices
            value=Signal::derive(move || Some(state.source.get()))
            active=Signal::derive(move || state.source.get().is_some())
            on_select=move |chosen| state.source.set(chosen)
        />
    }
}

/// Which rule wins for a sample text. Only the rules: the whole decision is the Explain tab.
#[component]
fn RuleTester(state: RulesState) -> impl IntoView {
    let winner = Loaded::<(String, u32), Option<WinningRule>>::new(expect_context::<Shell>());
    let ask = leptos::leptos_dom::helpers::debounce(TYPING_PAUSE, move |key: (String, u32)| {
        let text = key.0.clone();
        winner.fetch(key, async move { api::test_rule(&text).await });
    });
    let ask = StoredValue::new_local(ask);
    Effect::new(move |_| {
        let key = (state.sample.get(), state.data.version.get());
        if key.0.trim().is_empty() {
            winner.clear();
        } else {
            ask.update_value(|ask| ask(key));
        }
    });
    let is_blank = Memo::new(move |_| state.sample.with(|text| text.trim().is_empty()));
    view! {
        <Card>
            <h2>{localized(texts::test_rule_header)}</h2>
            <p class="secondary classification-hint">{localized(texts::test_rule_intro)}</p>
            <TextInput
                label=localized(texts::explain_text_label)
                placeholder=localized(texts::test_rule_placeholder)
                value=state.sample
            />
            <div class="tester-result" role="status">
                {move || {
                    winner
                        .value
                        .get()
                        .filter(|_| !is_blank.get())
                        .map(|rule| view! { <TesterResult rule /> })
                }}
            </div>
            <p class="secondary classification-hint">{localized(texts::test_rule_see_explain)}</p>
        </Card>
    }
}

#[component]
fn TesterResult(rule: Option<WinningRule>) -> impl IntoView {
    let language = use_language();
    let Some(rule) = rule else {
        return view! { <p>{localized(texts::test_rule_no_match)}</p> }.into_any();
    };
    let WinningRule {
        keyword,
        category_id,
        source,
    } = rule;
    let sentence = move || {
        let language = language.get();
        let source = texts::rule_source_label(language, source);
        texts::test_rule_winner(language, &keyword, source)
    };
    view! {
        <p>{sentence}</p>
        <p class="tester-category">
            <span class="secondary">{localized(texts::test_rule_commits)}</span>
            <CategoryTag id=category_id />
        </p>
    }
    .into_any()
}

/// The built-in rules the user removed or took over, so that a removal can be seen and undone.
#[component]
fn RemovedBuiltIns(removed: Memo<Vec<BuiltInRule>>) -> impl IntoView {
    let language = use_language();
    let submission = Submission::new();
    let title = move || texts::removed_builtins_header(language.get(), removed.with(Vec::len));
    view! {
        <Show when=move || removed.with(|removed| !removed.is_empty())>
            <Card>
                <h2>{title}</h2>
                <SubmissionError submission />
                <ul class="removed-rules">
                    <For
                        each=move || removed.get()
                        key=|rule| (rule.keyword.clone(), rule.category_id.clone())
                        children=move |rule| view! { <RemovedRow rule submission /> }
                    />
                </ul>
            </Card>
        </Show>
    }
}

#[component]
fn RemovedRow(rule: BuiltInRule, submission: Submission) -> impl IntoView {
    let data = expect_context::<VaultData>();
    let keyword = rule.keyword.clone();
    let category_id = rule.category_id.clone();
    let hidden_name = keyword.clone();
    let restore = move || {
        let rule = rule.clone();
        submission.run(async move { api::restore_rule(&rule).await }, move |()| {
            data.changed();
        });
    };
    view! {
        <li class="removed-rule">
            <span class="removed-text">
                <span class="ellipsis">{keyword}</span>
                <span class="secondary ellipsis">
                    {move || category_name(data, &category_id)}
                </span>
            </span>
            <Button kind=ButtonKind::Quiet disabled=submission.busy on_click=restore>
                {localized(texts::restore)}
                <span class="visually-hidden">" "{hidden_name}</span>
            </Button>
        </li>
    }
}
