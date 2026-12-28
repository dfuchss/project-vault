//! Adding an account. Only what can be imported is on offer: first the bank, then its products.

use super::owners::OwnerChoice;
use crate::api;
use crate::components::button::{Button, ButtonKind};
use crate::components::dialog::{DialogActions, Modal};
use crate::components::fields::TextInput;
use crate::components::segmented::Segmented;
use crate::components::submission::{DialogForm, Submission, SubmissionError};
use crate::i18n::dialogs::{self, account_type_label};
use crate::i18n::{common, use_language};
use crate::screens::{Navigation, Screen};
use crate::state::{Shell, localized};
use crate::vault_data::VaultData;
use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos::text_prop::TextProp;
use vault_protocol::{AccountOffer, AccountType, Bank, NewAccountInput};

#[component]
pub(super) fn AddAccountDialog(open: RwSignal<bool>) -> impl IntoView {
    let shell = expect_context::<Shell>();
    let offers = RwSignal::new(Vec::new());
    spawn_local(async move {
        if let Some(offered) = shell.report(api::account_offers().await) {
            offers.set(offered);
        }
    });
    let added = RwSignal::new(None);
    open_once_listed(added);
    view! {
        <Modal
            open
            on_close=move || open.set(false)
            title=localized(dialogs::add_account_title)
        >
            {move || {
                let offers = offers.get();
                let first = offers.first()?;
                let choice = AccountChoice::new(first.bank, *first.account_types.first()?);
                Some(view! { <AddAccountForm offers choice open added /> })
            }}
        </Modal>
    }
}

/// Opens the screen of the account `added` as soon as the sidebar lists it. Until then, the
/// navigation would take it for a deleted one.
fn open_once_listed(added: RwSignal<Option<String>>) {
    let data = expect_context::<VaultData>();
    let navigation = expect_context::<Navigation>();
    Effect::new(move |_| {
        let Some(id) = added.get() else {
            return;
        };
        let owners = data.overview.with(|overview| {
            let account = overview.as_ref()?.account(&id);
            account.map(|account| account.owner_ids.clone())
        });
        let Some(owners) = owners else {
            return;
        };
        added.set(None);
        // It may belong to someone else than the profile that is shown.
        let is_hidden = data
            .profile
            .with_untracked(|profile| profile.as_ref().is_some_and(|id| !owners.contains(id)));
        if is_hidden {
            data.profile.set(None);
        }
        navigation.screen.set(Screen::Account(id));
    });
}

/// The bank and the kind of account.
#[derive(Clone, Copy)]
struct AccountChoice {
    bank: RwSignal<Bank>,
    account_type: RwSignal<AccountType>,
}

impl AccountChoice {
    fn new(bank: Bank, account_type: AccountType) -> Self {
        Self {
            bank: RwSignal::new(bank),
            account_type: RwSignal::new(account_type),
        }
    }
}

#[component]
fn AddAccountForm(
    offers: Vec<AccountOffer>,
    choice: AccountChoice,
    open: RwSignal<bool>,
    added: RwSignal<Option<String>>,
) -> impl IntoView {
    let data = expect_context::<VaultData>();
    let submission = Submission::new();
    let name = RwSignal::new(String::new());
    let iban = RwSignal::new(String::new());
    // Most likely the account is for the profile that is shown.
    let owner_ids = RwSignal::new(Vec::from_iter(data.profile.get_untracked()));
    let is_blank = move || name.with(|name| name.trim().is_empty());
    let add = move || {
        if is_blank() {
            return;
        }
        let input = NewAccountInput {
            name: name.get_untracked(),
            bank: choice.bank.get_untracked(),
            account_type: choice.account_type.get_untracked(),
            iban: iban.get_untracked(),
            owner_ids: owner_ids.get_untracked(),
        };
        submission.run(async move { api::add_account(&input).await }, move |id| {
            open.set(false);
            added.set(Some(id));
            data.changed();
        });
    };
    let has_profiles = data.overview.with_untracked(|overview| {
        let overview = overview.as_ref();
        overview.is_some_and(|overview| !overview.profiles.is_empty())
    });
    let owners = has_profiles.then(|| {
        view! { <OwnerChoice label=localized(dialogs::owners_joint) chosen=owner_ids /> }
    });
    view! {
        <DialogForm on_submit=add>
            <TextInput label=localized(common::name) value=name />
            <ProductChoice offers choice />
            <TextInput label=localized(dialogs::iban_optional) value=iban />
            {owners}
            <SubmissionError submission />
            <DialogActions>
                <Button on_click=move || open.set(false)>{localized(common::cancel)}</Button>
                <Button
                    kind=ButtonKind::Primary
                    disabled=Signal::derive(move || is_blank() || submission.busy.get())
                    on_click=add
                >
                    {localized(common::add)}
                </Button>
            </DialogActions>
        </DialogForm>
    }
}

/// The bank, the products it offers, and what can be imported then.
#[component]
fn ProductChoice(offers: Vec<AccountOffer>, choice: AccountChoice) -> impl IntoView {
    let language = use_language();
    let AccountChoice { bank, account_type } = choice;
    let banks: Vec<(Bank, TextProp)> = offers
        .iter()
        .map(|offer| (offer.bank, offer.bank.display_name().into()))
        .collect();
    let types = Memo::new(move |_| {
        let offer = offers.iter().find(|offer| offer.bank == bank.get());
        offer.map_or_else(Vec::new, |offer| offer.account_types.clone())
    });
    // Another bank may not offer the chosen product.
    Effect::new(move |_| {
        types.with(|types| {
            let is_offered = types.contains(&account_type.get_untracked());
            if let Some(first) = types.first().filter(|_| !is_offered) {
                account_type.set(*first);
            }
        });
    });
    let type_options = move || -> Vec<(AccountType, TextProp)> {
        let types = types.get().into_iter();
        types
            .map(|offered| (offered, account_type_label(offered).into()))
            .collect()
    };
    view! {
        <div class="field">
            <span class="field-caption" aria-hidden="true">
                {localized(dialogs::bank_prefix)}
            </span>
            <div>
                <Segmented label=localized(dialogs::bank_prefix) options=banks value=bank />
            </div>
        </div>
        <div class="field">
            <span class="field-caption" aria-hidden="true">
                {localized(dialogs::type_prefix)}
            </span>
            <div>
                {move || {
                    view! {
                        <Segmented
                            label=localized(dialogs::type_prefix)
                            options=type_options()
                            value=account_type
                        />
                    }
                }}
            </div>
            <p class="field-hint">
                {move || dialogs::import_hint(language.get(), bank.get(), account_type.get())}
            </p>
        </div>
    }
}
