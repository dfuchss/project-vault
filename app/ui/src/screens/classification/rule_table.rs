//! The list of the keyword rules, of which there are hundreds.

use super::labels::CategoryTag;
use super::rule_dialog::RuleTarget;
use crate::components::button::IconButton;
use crate::components::empty_state::EmptyState;
use crate::components::virtual_list::VirtualList;
use crate::format;
use crate::i18n::{classification as texts, use_language};
use crate::state::localized;
use leptos::prelude::*;
use std::collections::HashMap;
use vault_protocol::RuleView;

const ROW_HEIGHT: u32 = 48;

/// Counts by keyword, once they are there.
type Counts = RwSignal<Option<HashMap<String, usize>>>;

#[component]
pub(super) fn RuleTable(
    rules: Memo<Vec<RuleView>>,
    counts: Counts,
    editing: RwSignal<Option<RuleTarget>>,
    deleting: RwSignal<Option<RuleView>>,
) -> impl IntoView {
    let key = |rule: &RuleView| {
        (
            rule.id.clone(),
            rule.keyword.clone(),
            rule.category_id.clone(),
            rule.priority,
        )
    };
    view! {
        <Show
            when=move || rules.with(|rules| !rules.is_empty())
            fallback=|| {
                view! {
                    <EmptyState
                        icon=icondata::LuSearchX
                        title=localized(texts::no_rules_match_filter)
                    />
                }
            }
        >
            // Every row names its values for screen readers, so the captions are for the eye.
            <div class="rule-captions rule-columns" aria-hidden="true">
                <span>{localized(texts::column_keyword)}</span>
                <span>{localized(texts::column_category)}</span>
                <span class="number">{localized(texts::column_priority)}</span>
                <span class="number">{localized(texts::column_matches)}</span>
            </div>
            <div class="rule-list">
                <VirtualList
                    label=localized(texts::tab_rules)
                    items=rules
                    row_height=ROW_HEIGHT
                    key=key
                    row=move |rule| view! { <RuleRow rule counts editing deleting /> }
                />
            </div>
        </Show>
    }
}

/// A click anywhere edits the rule, as in the Kotlin app; the button is for the keyboard.
#[component]
fn RuleRow(
    rule: RuleView,
    counts: Counts,
    editing: RwSignal<Option<RuleTarget>>,
    deleting: RwSignal<Option<RuleView>>,
) -> impl IntoView {
    let language = use_language();
    let source = rule.source;
    let edited = StoredValue::new(rule.clone());
    let deleted = rule.clone();
    let edit = move || editing.set(Some(RuleTarget::Existing(edited.get_value())));
    let edit_name = rule.keyword.clone();
    let delete_name = rule.keyword.clone();
    view! {
        <div class="rule-row rule-columns" on:click=move |_| edit()>
            <span class="rule-keyword">
                <span class="ellipsis">{rule.keyword.clone()}</span>
                <span class="secondary">
                    {move || texts::rule_source_label(language.get(), source)}
                </span>
            </span>
            <span class="rule-category">
                <CategoryTag id=rule.category_id />
            </span>
            <span class="number tabular">
                <span class="visually-hidden">{localized(texts::column_priority)} " "</span>
                {rule.priority}
            </span>
            <MatchCount keyword=rule.keyword counts />
            // Not a click on the row as well.
            <span class="rule-actions" on:click=|event| event.stop_propagation()>
                <IconButton
                    icon=icondata::LuPencil
                    label=move || texts::edit_item(language.get(), &edit_name)
                    on_click=edit
                />
                <IconButton
                    icon=icondata::LuTrash2
                    label=move || texts::delete_item(language.get(), &delete_name)
                    on_click=move || deleting.set(Some(deleted.clone()))
                />
            </span>
        </div>
    }
}

/// A dash until the transactions are counted.
#[component]
fn MatchCount(keyword: String, counts: Counts) -> impl IntoView {
    let count = Memo::new(move |_| counts.with(|counts| counts.as_ref()?.get(&keyword).copied()));
    let text = move || match count.get() {
        Some(count) => format::count(count).into_any(),
        None => view! {
            <span aria-hidden="true">"–"</span>
            <span class="visually-hidden">{localized(texts::counting)}</span>
        }
        .into_any(),
    };
    view! {
        <span class="number tabular rule-matches" class:none=move || count.get() == Some(0)>
            <span class="visually-hidden">{localized(texts::column_matches)} " "</span>
            {text}
        </span>
    }
}
