//! Who owns an account.

use super::labels::profile_color;
use super::profiles::AddProfileDialog;
use crate::api;
use crate::components::button::{Button, ButtonKind};
use crate::components::chip::Dot;
use crate::components::dialog::{DialogActions, Modal};
use crate::components::submission::{DialogForm, Submission, SubmissionError};
use crate::i18n::{common, dialogs, use_language};
use crate::state::localized;
use crate::vault_data::VaultData;
use leptos::prelude::*;
use leptos::text_prop::TextProp;
use vault_protocol::{AccountSummary, ProfileView};

/// A checkbox for every profile; `chosen` holds the ids of the ticked ones.
#[component]
pub(super) fn OwnerChoice(
    #[prop(into)] label: TextProp,
    chosen: RwSignal<Vec<String>>,
) -> impl IntoView {
    let data = expect_context::<VaultData>();
    let profiles = move || {
        data.overview.with(|overview| {
            let overview = overview.as_ref();
            overview.map_or_else(Vec::new, |overview| overview.profiles.clone())
        })
    };
    view! {
        <fieldset class="owner-choice">
            <legend>{move || label.get().to_string()}</legend>
            <For
                each=profiles
                key=|profile| profile.id.clone()
                children=move |profile| view! { <OwnerCheckbox profile chosen /> }
            />
        </fieldset>
    }
}

#[component]
fn OwnerCheckbox(profile: ProfileView, chosen: RwSignal<Vec<String>>) -> impl IntoView {
    let id = profile.id.clone();
    let is_chosen = Memo::new(move |_| chosen.with(|chosen| chosen.contains(&id)));
    let id = profile.id.clone();
    let toggle = move |event| {
        let is_checked = event_target_checked(&event);
        chosen.update(|chosen| {
            chosen.retain(|chosen| *chosen != id);
            if is_checked {
                chosen.push(id.clone());
            }
        });
    };
    view! {
        <label class="check-row">
            <input type="checkbox" prop:checked=is_chosen on:change=toggle />
            <Dot color=profile_color(&profile) />
            <span class="ellipsis">{profile.name}</span>
        </label>
    }
}

#[component]
pub(super) fn OwnersDialog(
    open: RwSignal<bool>,
    account: Memo<Option<AccountSummary>>,
) -> impl IntoView {
    let data = expect_context::<VaultData>();
    let language = use_language();
    let adding_profile = RwSignal::new(false);
    let title = move || {
        account.with(|account| {
            let name = account.as_ref().map_or("", |account| &account.name);
            dialogs::owners_of_title(language.get(), name)
        })
    };
    let has_profiles = Memo::new(move |_| {
        data.overview.with(|overview| {
            let overview = overview.as_ref();
            overview.is_some_and(|overview| !overview.profiles.is_empty())
        })
    });
    view! {
        <Modal open on_close=move || open.set(false) title>
            <Show
                when=move || has_profiles.get()
                fallback=move || view! { <NoProfilesYet open adding_profile /> }
            >
                <OwnersForm open account />
            </Show>
        </Modal>
        <AddProfileDialog open=adding_profile />
    }
}

#[component]
fn NoProfilesYet(open: RwSignal<bool>, adding_profile: RwSignal<bool>) -> impl IntoView {
    view! {
        <p>{localized(dialogs::no_profiles_add_first)}</p>
        <DialogActions>
            <Button on_click=move || open.set(false)>{localized(common::cancel)}</Button>
            <Button kind=ButtonKind::Primary on_click=move || adding_profile.set(true)>
                {localized(common::add_profile_action)}
            </Button>
        </DialogActions>
    }
}

#[component]
fn OwnersForm(open: RwSignal<bool>, account: Memo<Option<AccountSummary>>) -> impl IntoView {
    let data = expect_context::<VaultData>();
    let submission = Submission::new();
    let owner_ids = account.with_untracked(|account| {
        let account = account.as_ref();
        account.map_or_else(Vec::new, |account| account.owner_ids.clone())
    });
    let chosen = RwSignal::new(owner_ids);
    let save = move || {
        let Some(account) = account.get_untracked() else {
            return;
        };
        let owner_ids = chosen.get_untracked();
        let call = async move { api::set_account_owners(&account.id, &owner_ids).await };
        submission.run(call, move |()| {
            open.set(false);
            data.changed();
        });
    };
    view! {
        <DialogForm on_submit=save>
            <OwnerChoice label=localized(dialogs::tick_owners) chosen />
            <SubmissionError submission />
            <DialogActions>
                <Button on_click=move || open.set(false)>{localized(common::cancel)}</Button>
                <Button kind=ButtonKind::Primary disabled=submission.busy on_click=save>
                    {localized(common::save)}
                </Button>
            </DialogActions>
        </DialogForm>
    }
}
