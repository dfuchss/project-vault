//! Adding, editing and deleting a keyword rule.

use super::labels::{category_choices, category_name};
use crate::api;
use crate::components::button::{Button, ButtonKind};
use crate::components::confirm::ConfirmDialog;
use crate::components::dialog::{DialogActions, Modal};
use crate::components::fields::TextInput;
use crate::components::select::SelectPill;
use crate::components::submission::{DialogForm, Submission, SubmissionError};
use crate::i18n::{classification as texts, common, use_language};
use crate::state::localized;
use crate::vault_data::VaultData;
use leptos::prelude::*;
use vault_protocol::{RuleInput, RuleSource, RuleView, USER_RULE_PRIORITY, is_valid_keyword};

#[derive(Debug, Clone)]
pub(super) enum RuleTarget {
    New,
    Existing(RuleView),
}

/// Open while there is a `target`.
#[component]
pub(super) fn RuleDialog(target: RwSignal<Option<RuleTarget>>) -> impl IntoView {
    let language = use_language();
    let title = move || match target.get() {
        Some(RuleTarget::Existing(_)) => texts::edit_rule_title(language.get()),
        _ => texts::add_rule_title(language.get()),
    };
    view! {
        <Modal
            open=Signal::derive(move || target.with(Option::is_some))
            on_close=move || target.set(None)
            title
        >
            {move || target.get().map(|edited| view! { <Fields edited target /> })}
        </Modal>
    }
}

/// What is typed in.
#[derive(Clone, Copy)]
struct Draft {
    keyword: RwSignal<String>,
    category_id: RwSignal<Option<String>>,
    priority: RwSignal<String>,
}

impl Draft {
    /// The rule to save, if everything is filled in.
    fn input(self) -> Option<RuleInput> {
        let keyword = self.keyword.get();
        Some(RuleInput {
            keyword: is_valid_keyword(&keyword).then(|| keyword.trim().to_owned())?,
            category_id: self.category_id.get()?,
            priority: self.priority()?,
        })
    }

    fn priority(self) -> Option<i32> {
        self.priority.with(|text| text.trim().parse().ok())
    }

    /// Something is typed in, but it is no usable keyword.
    fn keyword_is_wrong(self) -> bool {
        self.keyword
            .with(|text| !text.trim().is_empty() && !is_valid_keyword(text))
    }

    fn priority_is_wrong(self) -> bool {
        self.priority.with(|text| !text.trim().is_empty()) && self.priority().is_none()
    }
}

#[component]
fn Fields(edited: RuleTarget, target: RwSignal<Option<RuleTarget>>) -> impl IntoView {
    let data = expect_context::<VaultData>();
    let submission = Submission::new();
    let rule = match edited {
        RuleTarget::New => None,
        RuleTarget::Existing(rule) => Some(rule),
    };
    let is_new = rule.is_none();
    let is_built_in = rule
        .as_ref()
        .is_some_and(|rule| rule.source == RuleSource::Seed);
    let priority = rule
        .as_ref()
        .map_or(USER_RULE_PRIORITY, |rule| rule.priority);
    let draft = Draft {
        keyword: RwSignal::new(rule.as_ref().map_or_default(|rule| rule.keyword.clone())),
        category_id: RwSignal::new(rule.as_ref().map(|rule| rule.category_id.clone())),
        priority: RwSignal::new(priority.to_string()),
    };
    let id = rule.map(|rule| rule.id);
    let save = move || {
        let Some(input) = untrack(|| draft.input()) else {
            return;
        };
        let id = id.clone();
        submission.run(
            async move {
                match id {
                    Some(id) => api::update_rule(&id, &input).await,
                    None => api::add_rule(&input).await,
                }
            },
            move |()| {
                target.set(None);
                data.changed();
            },
        );
    };
    let submit = save.clone();
    view! {
        <DialogForm on_submit=submit>
            <DraftFields draft />
        </DialogForm>
        {is_built_in
            .then(|| view! { <p class="takeover-note">{localized(texts::edit_seed_rule_note)}</p> })}
        <SubmissionError submission />
        <DialogActions>
            <Button on_click=move || target.set(None)>{localized(common::cancel)}</Button>
            <Button
                kind=ButtonKind::Primary
                disabled=Signal::derive(move || submission.busy.get() || draft.input().is_none())
                on_click=save
            >
                {localized(if is_new { common::add } else { common::save })}
            </Button>
        </DialogActions>
    }
}

#[component]
fn DraftFields(draft: Draft) -> impl IntoView {
    let data = expect_context::<VaultData>();
    view! {
        <div>
            <TextInput label=localized(texts::keyword_label) value=draft.keyword />
            <FieldNote
                wrong=Signal::derive(move || draft.keyword_is_wrong())
                mistake=texts::keyword_too_short
                help=texts::keyword_rule_help
            />
        </div>
        <div>
            <SelectPill
                label=localized(texts::column_category)
                placeholder=localized(common::none)
                choices=Signal::derive(move || {
                    draft.category_id.with(|chosen| category_choices(data, chosen.as_deref()))
                })
                value=draft.category_id
                on_select=move |chosen| draft.category_id.set(Some(chosen))
            />
        </div>
        <div>
            <TextInput label=localized(texts::priority_label) value=draft.priority />
            <FieldNote
                wrong=Signal::derive(move || draft.priority_is_wrong())
                mistake=texts::not_a_whole_number
                help=texts::priority_help
            />
        </div>
    }
}

/// The help below a field, or what is wrong with it.
#[component]
fn FieldNote(
    wrong: Signal<bool>,
    mistake: fn(crate::i18n::Language) -> &'static str,
    help: fn(crate::i18n::Language) -> &'static str,
) -> impl IntoView {
    let language = use_language();
    view! {
        <p class="field-help" class:field-error=wrong aria-live="polite">
            {move || if wrong.get() { mistake(language.get()) } else { help(language.get()) }}
        </p>
    }
}

/// Asks before the `rule` goes. Open while there is one.
#[component]
pub(super) fn DeleteRuleDialog(rule: RwSignal<Option<RuleView>>) -> impl IntoView {
    let data = expect_context::<VaultData>();
    let language = use_language();
    let body = move || {
        let rule = rule.get()?;
        let language = language.get();
        let category = category_name(data, &rule.category_id)
            .unwrap_or_else(|| texts::unknown_category(language).to_owned());
        let consequence = texts::delete_rule_body(language, &rule.keyword, &category);
        Some(match rule.source {
            // It is remembered as removed, or the next opening would bring it back.
            RuleSource::Seed => {
                format!(
                    "{consequence}\n\n{}",
                    texts::delete_seed_rule_note(language)
                )
            }
            RuleSource::User => consequence,
        })
    };
    let delete = move |submission: Submission| {
        let Some(id) = rule.with_untracked(|rule| rule.as_ref().map(|rule| rule.id.clone())) else {
            return;
        };
        submission.run(async move { api::delete_rule(&id).await }, move |()| {
            rule.set(None);
            data.changed();
        });
    };
    view! {
        <ConfirmDialog
            open=Signal::derive(move || rule.with(Option::is_some))
            on_close=move |()| rule.set(None)
            title=localized(texts::delete_rule_title)
            body=move || body().unwrap_or_default()
            confirm=localized(common::delete)
            on_confirm=delete
        />
    }
}
