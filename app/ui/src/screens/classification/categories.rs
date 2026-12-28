//! The category manager, as a tab and as a dialog.

use super::category_form::{CategoryForm, FormTarget};
use super::labels::color_of;
use super::load::{Loaded, Placeholder};
use crate::api;
use crate::components::button::{Button, ButtonKind, IconButton};
use crate::components::chip::{Badge, Dot};
use crate::components::confirm::ConfirmDialog;
use crate::components::dialog::{DialogActions, Modal};
use crate::components::icon::Icon;
use crate::components::submission::{Submission, SubmissionError};
use crate::i18n::{Language, classification as texts, common, dialogs, use_language};
use crate::state::{Shell, localized};
use crate::vault_data::VaultData;
use leptos::prelude::*;
use vault_protocol::{CategoryKind, ManagedCategory};

/// The category manager in a dialog, for the category pickers of other screens.
#[component]
pub(crate) fn ManageCategories(open: RwSignal<bool>) -> impl IntoView {
    view! {
        <Modal
            open
            on_close=move || open.set(false)
            title=localized(dialogs::manage_categories_title)
            wide=true
        >
            <CategoryManager />
            <DialogActions>
                <Button kind=ButtonKind::Primary on_click=move || open.set(false)>
                    {localized(common::done)}
                </Button>
            </DialogActions>
        </Modal>
    }
}

/// What the rows of the manager do.
#[derive(Clone, Copy)]
struct Actions {
    data: VaultData,
    form: RwSignal<Option<FormTarget>>,
    deleting: RwSignal<Option<ManagedCategory>>,
    disabling: RwSignal<Option<ManagedCategory>>,
    /// For what happens without a dialog.
    submission: Submission,
}

impl Actions {
    /// Disabling moves transactions, so it asks first if there are any.
    fn toggle(self, entry: ManagedCategory) {
        if entry.category.enabled && entry.transaction_count > 0 {
            self.disabling.set(Some(entry));
        } else {
            self.set_enabled(entry.category.id, !entry.category.enabled, self.submission);
        }
    }

    fn set_enabled(self, id: String, enabled: bool, submission: Submission) {
        submission.run(
            async move { api::set_category_enabled(&id, enabled).await },
            move |()| {
                self.disabling.set(None);
                self.data.changed();
            },
        );
    }

    fn delete(self, id: String, submission: Submission) {
        submission.run(async move { api::delete_category(&id).await }, move |()| {
            self.deleting.set(None);
            self.data.changed();
        });
    }
}

/// Every category by kind, with what may be done to it.
#[component]
pub(super) fn CategoryManager() -> impl IntoView {
    let data = expect_context::<VaultData>();
    let managed = Loaded::<u32, Vec<ManagedCategory>>::new(expect_context::<Shell>());
    let fetch = move || managed.fetch(data.version.get(), api::managed_categories());
    Effect::new(move |_| fetch());
    let actions = Actions {
        data,
        form: RwSignal::new(None),
        deleting: RwSignal::new(None),
        disabling: RwSignal::new(None),
        submission: Submission::new(),
    };
    let retry = move || {
        managed.forget();
        untrack(fetch);
    };
    view! {
        <div class="category-manager">
            <div class="category-manager-head">
                <p class="secondary">{localized(dialogs::category_manager_help)}</p>
                <Button
                    kind=ButtonKind::Primary
                    on_click=move || actions.form.set(Some(FormTarget::New))
                >
                    <Icon icon=icondata::LuPlus />
                    {localized(dialogs::new_category_button)}
                </Button>
            </div>
            <SubmissionError submission=actions.submission />
            <Show
                when=move || managed.value.with(Option::is_some)
                fallback=move || view! { <Placeholder failed=managed.failed retry /> }
            >
                {CategoryKind::ALL
                    .iter()
                    .map(|&kind| view! { <KindSection kind managed=managed.value actions /> })
                    .collect_view()}
            </Show>
            <CategoryForm target=actions.form />
            <Confirmations actions />
        </div>
    }
}

/// The categories of one kind.
#[component]
fn KindSection(
    kind: CategoryKind,
    managed: RwSignal<Option<Vec<ManagedCategory>>>,
    actions: Actions,
) -> impl IntoView {
    let language = use_language();
    let ids = Memo::new(move |_| {
        managed.with(|managed| {
            managed
                .iter()
                .flatten()
                .filter(|entry| entry.category.kind == kind)
                .map(|entry| entry.category.id.clone())
                .collect::<Vec<_>>()
        })
    });
    view! {
        <Show when=move || ids.with(|ids| !ids.is_empty())>
            <section>
                <h3 class="overline">
                    {move || dialogs::kind_label(language.get(), kind)} " "
                    <span class="tabular">{move || ids.with(Vec::len)}</span>
                </h3>
                <ul class="managed-categories">
                    <For
                        each=move || ids.get()
                        key=Clone::clone
                        children=move |id| {
                            let entry = Memo::new(move |_| {
                                managed
                                    .with(|managed| {
                                        managed
                                            .iter()
                                            .flatten()
                                            .find(|entry| entry.category.id == id)
                                            .cloned()
                                    })
                            });
                            move || entry.get().map(|entry| view! { <Row entry actions /> })
                        }
                    />
                </ul>
            </section>
        </Show>
    }
}

#[component]
fn Row(entry: ManagedCategory, actions: Actions) -> impl IntoView {
    let language = use_language();
    let count = entry.transaction_count;
    let name = entry.category.name.clone();
    let enabled = entry.category.enabled;
    let is_fixed = !entry.can_be_disabled && !entry.is_own;
    let badge = match (enabled, is_fixed) {
        (false, _) => Some(dialogs::status_disabled as fn(_) -> _),
        (true, true) => Some(dialogs::status_built_in as fn(_) -> _),
        (true, false) => None,
    };
    let toggle = entry.can_be_disabled.then(|| {
        let entry = entry.clone();
        let text = if enabled {
            common::disable
        } else {
            common::enable
        };
        view! {
            <Button
                kind=ButtonKind::Quiet
                disabled=actions.submission.busy
                on_click=move || actions.toggle(entry.clone())
            >
                {localized(text)}
                <span class="visually-hidden">{name.clone()}</span>
            </Button>
        }
    });
    view! {
        <li class="managed-category" class:disabled=!enabled>
            <Dot color=color_of(&entry.category) />
            <span class="managed-name">{entry.category.name.clone()}</span>
            {badge.map(|text| view! { <Badge>{localized(text)}</Badge> })}
            <span class="managed-count secondary tabular">
                {move || dialogs::category_transactions(language.get(), count)}
            </span>
            <span class="managed-actions">{toggle} <OwnActions entry actions /></span>
        </li>
    }
}

/// Editing and deleting, only for categories the user added.
#[component]
fn OwnActions(entry: ManagedCategory, actions: Actions) -> impl IntoView {
    let language = use_language();
    entry.is_own.then(|| {
        let edited = entry.clone();
        let edit_name = entry.category.name.clone();
        let delete_name = edit_name.clone();
        view! {
            <IconButton
                icon=icondata::LuPencil
                label=move || texts::edit_item(language.get(), &edit_name)
                on_click=move || actions.form.set(Some(FormTarget::Existing(edited.clone())))
            />
            <IconButton
                icon=icondata::LuTrash2
                label=move || texts::delete_item(language.get(), &delete_name)
                on_click=move || actions.deleting.set(Some(entry.clone()))
            />
        }
    })
}

#[component]
fn Confirmations(actions: Actions) -> impl IntoView {
    let language = use_language();
    let Actions {
        deleting,
        disabling,
        ..
    } = actions;
    // A text about the entry a dialog is open for.
    let about = move |subject: RwSignal<Option<ManagedCategory>>,
                      text: fn(Language, &ManagedCategory) -> String| {
        move || {
            subject.with(|subject| {
                subject
                    .as_ref()
                    .map_or_default(|entry| text(language.get(), entry))
            })
        }
    };
    view! {
        <ConfirmDialog
            open=Signal::derive(move || deleting.with(Option::is_some))
            on_close=move |()| deleting.set(None)
            title=about(
                deleting,
                |language, entry| dialogs::delete_category_title(language, &entry.category.name),
            )
            body=about(deleting, delete_body)
            confirm=localized(common::delete)
            on_confirm=move |submission| {
                if let Some(entry) = deleting.get_untracked() {
                    actions.delete(entry.category.id, submission);
                }
            }
        />
        <ConfirmDialog
            open=Signal::derive(move || disabling.with(Option::is_some))
            on_close=move |()| disabling.set(None)
            title=about(
                disabling,
                |language, entry| dialogs::disable_category_title(language, &entry.category.name),
            )
            body=about(
                disabling,
                |language, entry| dialogs::disable_category_body(language, entry.transaction_count),
            )
            confirm=localized(common::disable)
            kind=ButtonKind::Primary
            on_confirm=move |submission| {
                if let Some(entry) = disabling.get_untracked() {
                    actions.set_enabled(entry.category.id, false, submission);
                }
            }
        />
    }
}

/// The warning of the Kotlin app, with how much is affected.
fn delete_body(language: Language, entry: &ManagedCategory) -> String {
    let count = dialogs::category_transactions(language, entry.transaction_count);
    let affected = dialogs::affected(language, &count);
    format!("{}\n\n{affected}", dialogs::delete_category_body(language))
}
