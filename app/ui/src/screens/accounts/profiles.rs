//! Adding, editing and deleting profiles.

use super::labels::profile_color;
use crate::api;
use crate::components::button::{Button, ButtonKind, IconButton};
use crate::components::chip::Dot;
use crate::components::color_picker::{ColorPicker, DEFAULT_COLOR};
use crate::components::confirm::ConfirmDialog;
use crate::components::dialog::{DialogActions, Modal};
use crate::components::fields::TextInput;
use crate::components::submission::{DialogForm, Submission, SubmissionError};
use crate::i18n::{common, dialogs, use_language};
use crate::state::localized;
use crate::vault_data::VaultData;
use leptos::prelude::*;
use vault_protocol::ProfileView;

#[component]
pub(super) fn AddProfileDialog(open: RwSignal<bool>) -> impl IntoView {
    view! {
        <Modal
            open
            on_close=move || open.set(false)
            title=localized(dialogs::add_profile_title)
        >
            <ProfileForm profile=None on_close=move |()| open.set(false) />
        </Modal>
    }
}

/// The name and the colour of a `profile`, or of a new one.
#[component]
fn ProfileForm(
    profile: Option<ProfileView>,
    #[prop(into)] on_close: Callback<()>,
) -> impl IntoView {
    let data = expect_context::<VaultData>();
    let submission = Submission::new();
    let (id, name, color) = match profile {
        Some(profile) => (Some(profile.id), profile.name, profile.color),
        None => (None, String::new(), None),
    };
    let action = if id.is_some() {
        common::save
    } else {
        common::add
    };
    let id = StoredValue::new(id);
    let name = RwSignal::new(name);
    let color = RwSignal::new(color.unwrap_or_else(|| DEFAULT_COLOR.to_owned()));
    let is_blank = move || name.with(|name| name.trim().is_empty());
    let save = move || {
        if is_blank() {
            return;
        }
        let (id, name, color) = (id.get_value(), name.get_untracked(), color.get_untracked());
        let call = async move {
            match id {
                Some(id) => api::update_profile(&id, &name, Some(&color)).await,
                None => api::add_profile(&name, Some(&color)).await.map(|_| ()),
            }
        };
        submission.run(call, move |()| {
            on_close.run(());
            data.changed();
        });
    };
    view! {
        <DialogForm on_submit=save>
            <TextInput label=localized(common::name) value=name />
            <ColorPicker label=localized(common::colour) value=color />
            <SubmissionError submission />
            <DialogActions>
                <Button on_click=move || on_close.run(())>{localized(common::cancel)}</Button>
                <Button
                    kind=ButtonKind::Primary
                    disabled=Signal::derive(move || is_blank() || submission.busy.get())
                    on_click=save
                >
                    {localized(action)}
                </Button>
            </DialogActions>
        </DialogForm>
    }
}

#[component]
pub(super) fn ManageProfilesDialog(open: RwSignal<bool>) -> impl IntoView {
    let deleting = RwSignal::new(None);
    view! {
        <Modal
            open
            on_close=move || open.set(false)
            title=localized(dialogs::manage_profiles_title)
        >
            <ProfileList deleting />
            <DialogActions>
                <Button kind=ButtonKind::Primary on_click=move || open.set(false)>
                    {localized(common::done)}
                </Button>
            </DialogActions>
        </Modal>
        <DeleteProfileDialog deleting />
    }
}

#[component]
fn ProfileList(deleting: RwSignal<Option<ProfileView>>) -> impl IntoView {
    let data = expect_context::<VaultData>();
    // The id of the profile whose form is open.
    let editing = RwSignal::new(None::<String>);
    let profiles = Memo::new(move |_| {
        data.overview.with(|overview| {
            let overview = overview.as_ref();
            overview.map_or_else(Vec::new, |overview| overview.profiles.clone())
        })
    });
    view! {
        <Show
            when=move || profiles.with(|profiles| !profiles.is_empty())
            fallback=|| view! { <p class="secondary">{localized(common::no_profiles_short)}</p> }
        >
            <ul class="profile-list">
                <For
                    each=move || profiles.get()
                    key=|profile| {
                        (profile.id.clone(), profile.name.clone(), profile.color.clone())
                    }
                    children=move |profile| view! { <ProfileRow profile editing deleting /> }
                />
            </ul>
        </Show>
    }
}

#[component]
fn ProfileRow(
    profile: ProfileView,
    editing: RwSignal<Option<String>>,
    deleting: RwSignal<Option<ProfileView>>,
) -> impl IntoView {
    let id = profile.id.clone();
    let is_edited = Memo::new(move |_| editing.with(|editing| editing.as_ref() == Some(&id)));
    let profile = StoredValue::new(profile);
    view! {
        <li class="profile-row">
            <Show
                when=move || is_edited.get()
                fallback=move || {
                    view! { <ProfileSummary profile=profile.get_value() editing deleting /> }
                }
            >
                <ProfileForm
                    profile=Some(profile.get_value())
                    on_close=move |()| editing.set(None)
                />
            </Show>
        </li>
    }
}

#[component]
fn ProfileSummary(
    profile: ProfileView,
    editing: RwSignal<Option<String>>,
    deleting: RwSignal<Option<ProfileView>>,
) -> impl IntoView {
    let data = expect_context::<VaultData>();
    let language = use_language();
    let id = profile.id.clone();
    let accounts = move || dialogs::accounts_owned(language.get(), account_count(data, &id));
    let (edited, name, deleted_name) = (
        profile.id.clone(),
        profile.name.clone(),
        profile.name.clone(),
    );
    view! {
        <div class="profile-summary">
            <Dot color=profile_color(&profile) />
            <span class="profile-name ellipsis">{profile.name.clone()}</span>
            <span class="secondary">{accounts}</span>
            <IconButton
                icon=icondata::LuPencil
                label=move || dialogs::edit_profile(language.get(), &name)
                on_click=move || editing.set(Some(edited.clone()))
            />
            <IconButton
                icon=icondata::LuTrash2
                label=move || dialogs::delete_profile(language.get(), &deleted_name)
                on_click=move || deleting.set(Some(profile.clone()))
            />
        </div>
    }
}

fn account_count(data: VaultData, profile_id: &str) -> usize {
    data.overview.with(|overview| {
        let overview = overview.as_ref();
        overview.map_or(0, |overview| overview.accounts_of(Some(profile_id)).count())
    })
}

#[component]
fn DeleteProfileDialog(deleting: RwSignal<Option<ProfileView>>) -> impl IntoView {
    let data = expect_context::<VaultData>();
    let language = use_language();
    let title = move || {
        deleting.with(|profile| {
            let name = profile.as_ref().map_or("", |profile| &profile.name);
            dialogs::delete_profile_title(language.get(), name)
        })
    };
    let body = move || {
        let count = deleting.with(|profile| {
            let profile = profile.as_ref();
            profile.map_or(0, |profile| account_count(data, &profile.id))
        });
        match count {
            0 => dialogs::delete_profile_no_accounts(language.get()).to_owned(),
            _ => dialogs::delete_profile_body(language.get(), count),
        }
    };
    let delete = move |submission: Submission| {
        let Some(ProfileView { id, .. }) = deleting.get_untracked() else {
            return;
        };
        let deleted = id.clone();
        submission.run(async move { api::delete_profile(&id).await }, move |()| {
            deleting.set(None);
            if data
                .profile
                .with_untracked(|chosen| *chosen == Some(deleted))
            {
                data.profile.set(None);
            }
            data.changed();
        });
    };
    view! {
        <ConfirmDialog
            open=Signal::derive(move || deleting.with(Option::is_some))
            on_close=move |()| deleting.set(None)
            title
            body
            confirm=localized(common::delete)
            on_confirm=delete
        />
    }
}
