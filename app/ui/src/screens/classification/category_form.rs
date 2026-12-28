//! The dialog to add a category or to change one the user added.

use crate::api;
use crate::components::button::{Button, ButtonKind};
use crate::components::color_picker::{ColorPicker, DEFAULT_COLOR};
use crate::components::dialog::{DialogActions, Modal};
use crate::components::fields::TextInput;
use crate::components::select::{Choice, SelectPill};
use crate::components::submission::{DialogForm, Submission, SubmissionError};
use crate::i18n::{common, dialogs, use_language};
use crate::state::localized;
use crate::vault_data::VaultData;
use leptos::prelude::*;
use vault_protocol::{CategoryInput, CategoryKind, ManagedCategory, parse_keywords};

#[derive(Debug, Clone)]
pub(super) enum FormTarget {
    New,
    Existing(ManagedCategory),
}

/// Open while there is a `target`.
#[component]
pub(super) fn CategoryForm(target: RwSignal<Option<FormTarget>>) -> impl IntoView {
    let is_new = move || matches!(target.get(), Some(FormTarget::New));
    let title = move || {
        if is_new() {
            dialogs::new_category_title
        } else {
            dialogs::edit_category_title
        }
    };
    let language = use_language();
    view! {
        <Modal
            open=Signal::derive(move || target.with(Option::is_some))
            on_close=move || target.set(None)
            title=move || title()(language.get())
        >
            {move || target.get().map(|edited| view! { <Fields edited target /> })}
        </Modal>
    }
}

/// What is typed in.
#[derive(Clone, Copy)]
struct Draft {
    name: RwSignal<String>,
    kind: RwSignal<CategoryKind>,
    color: RwSignal<String>,
    keywords: RwSignal<String>,
}

impl Draft {
    fn of(target: &FormTarget) -> Self {
        let (name, kind, color, keywords) = match target {
            FormTarget::New => (String::new(), CategoryKind::Expense, None, String::new()),
            FormTarget::Existing(entry) => (
                entry.category.name.clone(),
                entry.category.kind,
                entry.category.color.clone(),
                entry.keywords.join(", "),
            ),
        };
        Self {
            name: RwSignal::new(name),
            kind: RwSignal::new(kind),
            color: RwSignal::new(color.unwrap_or_else(|| DEFAULT_COLOR.to_owned())),
            keywords: RwSignal::new(keywords),
        }
    }

    fn is_complete(self) -> bool {
        self.name.with(|name| !name.trim().is_empty())
    }

    fn input(self) -> CategoryInput {
        CategoryInput {
            name: self.name.with_untracked(|name| name.trim().to_owned()),
            kind: self.kind.get_untracked(),
            color: self.color.get_untracked(),
            keywords: self.keywords.with_untracked(|text| parse_keywords(text)),
        }
    }
}

#[component]
fn Fields(edited: FormTarget, target: RwSignal<Option<FormTarget>>) -> impl IntoView {
    let data = expect_context::<VaultData>();
    let submission = Submission::new();
    let draft = Draft::of(&edited);
    let id = match edited {
        FormTarget::New => None,
        FormTarget::Existing(entry) => Some(entry.category.id),
    };
    let is_new = id.is_none();
    let save = move || {
        if !draft.is_complete() {
            return;
        }
        let id = id.clone();
        let input = draft.input();
        submission.run(
            async move {
                match id {
                    Some(id) => api::update_category(&id, &input).await,
                    None => api::add_category(&input).await.map(|_| ()),
                }
            },
            move |()| {
                target.set(None);
                data.changed();
            },
        );
    };
    let submit = save.clone();
    let (keywords_label, keywords_help) = if is_new {
        (
            dialogs::keywords_optional as fn(_) -> _,
            dialogs::keywords_add_help as fn(_) -> _,
        )
    } else {
        (
            dialogs::keywords as fn(_) -> _,
            dialogs::keywords_edit_help as fn(_) -> _,
        )
    };
    view! {
        <DialogForm on_submit=submit>
            <TextInput label=localized(common::name) value=draft.name />
            // The kind decides which transactions may have the category, so it is fixed later.
            {is_new.then(|| view! { <KindPill kind=draft.kind /> })}
            <label class="field">
                <span class="field-caption">{localized(keywords_label)}</span>
                <textarea rows="3" bind:value=draft.keywords />
                <span class="field-help">{localized(keywords_help)}</span>
            </label>
            <ColorPicker label=localized(common::colour) value=draft.color />
        </DialogForm>
        <SubmissionError submission />
        <DialogActions>
            <Button on_click=move || target.set(None)>{localized(common::cancel)}</Button>
            <Button
                kind=ButtonKind::Primary
                disabled=Signal::derive(move || submission.busy.get() || !draft.is_complete())
                on_click=save
            >
                {localized(if is_new { common::add } else { common::save })}
            </Button>
        </DialogActions>
    }
}

#[component]
fn KindPill(kind: RwSignal<CategoryKind>) -> impl IntoView {
    let language = use_language();
    let kinds = Signal::derive(move || {
        CategoryKind::ALL
            .iter()
            .map(|&kind| Choice::new(kind, dialogs::kind_label(language.get(), kind)))
            .collect::<Vec<_>>()
    });
    view! {
        <div>
            <SelectPill
                label=localized(dialogs::kind_prefix)
                choices=kinds
                value=Signal::derive(move || Some(kind.get()))
                on_select=move |chosen| kind.set(chosen)
            />
        </div>
    }
}
