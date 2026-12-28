//! The head of an account: what it is, whose it is, its balance and what can be done with it.

use super::history::HistoryDialog;
use super::import::StatementImport;
use super::labels::{OwnerNames, account_icon, iban};
use super::owners::OwnersDialog;
use crate::api;
use crate::components::button::{Button, ButtonKind, IconButton};
use crate::components::card::Card;
use crate::components::confirm::ConfirmDialog;
use crate::components::icon::Icon;
use crate::components::submission::Submission;
use crate::format;
use crate::i18n::account_detail as texts;
use crate::i18n::dialogs::account_type_label;
use crate::i18n::{common, main_screen, use_language};
use crate::screens::{Navigation, Screen};
use crate::state::localized;
use crate::vault_data::VaultData;
use leptos::prelude::*;
use vault_protocol::{AccountSummary, AccountType, ImportBatchView};

#[component]
pub(super) fn AccountHeader(
    account: Memo<Option<AccountSummary>>,
    imports: RwSignal<Vec<ImportBatchView>>,
    import: StatementImport,
) -> impl IntoView {
    let editing_owners = RwSignal::new(false);
    view! {
        <Card class="account-header">
            <div class="account-identity">
                <h1>
                    {move || account.with(|account| Some(account.as_ref()?.name.clone()))}
                </h1>
                <div class="account-facts">
                    <AccountFacts account />
                    <OwnersButton account on_click=move |()| editing_owners.set(true) />
                </div>
            </div>
            <Balance account />
            <Actions account imports import />
        </Card>
        <OwnersDialog open=editing_owners account />
    }
}

/// The kind, the bank and the IBAN.
#[component]
fn AccountFacts(account: Memo<Option<AccountSummary>>) -> impl IntoView {
    move || {
        account.get().map(|account| {
            let kind = account_type_label(account.account_type);
            let facts = [
                Some(kind.to_owned()),
                account.institution,
                account.iban.as_deref().map(iban),
            ];
            let facts: Vec<String> = facts.into_iter().flatten().collect();
            view! {
                <Icon icon=account_icon(account.account_type) />
                <span class="account-fact">{facts.join(" · ")}</span>
            }
        })
    }
}

/// The owners; a click edits them.
#[component]
fn OwnersButton(
    account: Memo<Option<AccountSummary>>,
    #[prop(into)] on_click: Callback<()>,
) -> impl IntoView {
    let has_owners = Memo::new(move |_| {
        account.with(|account| {
            let account = account.as_ref();
            account.is_some_and(|account| !account.owner_ids.is_empty())
        })
    });
    view! {
        <button
            type="button"
            class="owners-button"
            data-tooltip=localized(texts::edit_owners)
            on:click=move |_| on_click.run(())
        >
            <Show
                when=move || has_owners.get()
                fallback=|| view! { <span>{localized(texts::assign_owner)}</span> }
            >
                <OwnerNames account />
                <Icon icon=icondata::LuPencil />
                <span class="visually-hidden">{localized(texts::edit_owners)}</span>
            </Show>
        </button>
    }
}

#[component]
fn Balance(account: Memo<Option<AccountSummary>>) -> impl IntoView {
    let language = use_language();
    let label = move || {
        let is_depot = account.with(|account| {
            let account = account.as_ref();
            account.is_some_and(|account| account.account_type == AccountType::Depot)
        });
        if is_depot {
            texts::portfolio_value_label(language.get())
        } else {
            texts::balance_label(language.get())
        }
    };
    let balance = move || {
        let cents = account.with(|account| account.as_ref()?.balance_cents);
        cents.map_or_else(|| "—".to_owned(), format::money)
    };
    view! {
        <div class="header-balance">
            <span class="secondary">{label}</span>
            <span class="header-amount tabular">{balance}</span>
        </div>
    }
}

#[component]
fn Actions(
    account: Memo<Option<AccountSummary>>,
    imports: RwSignal<Vec<ImportBatchView>>,
    import: StatementImport,
) -> impl IntoView {
    let language = use_language();
    let showing_history = RwSignal::new(false);
    let deleting = RwSignal::new(false);
    let can_import = Memo::new(move |_| {
        account.with(|account| account.as_ref().is_some_and(|account| account.can_import))
    });
    let import_count = Memo::new(move |_| imports.with(Vec::len));
    view! {
        <div class="header-actions">
            <Show when=move || can_import.get()>
                <Button
                    kind=ButtonKind::Primary
                    disabled=import.busy
                    on_click=move || import.choose()
                >
                    <Icon icon=icondata::LuFileInput />
                    {localized(texts::import_statement_button)}
                </Button>
            </Show>
            <Show when=move || import_count.get() != 0>
                <Button on_click=move || showing_history.set(true)>
                    <Icon icon=icondata::LuHistory />
                    {move || texts::history_button(language.get(), import_count.get())}
                </Button>
            </Show>
            <IconButton
                icon=icondata::LuTrash2
                label=localized(texts::delete_account)
                on_click=move || deleting.set(true)
            />
        </div>
        <HistoryDialog open=showing_history imports />
        <DeleteAccountDialog open=deleting account />
    }
}

#[component]
fn DeleteAccountDialog(
    open: RwSignal<bool>,
    account: Memo<Option<AccountSummary>>,
) -> impl IntoView {
    let data = expect_context::<VaultData>();
    let navigation = expect_context::<Navigation>();
    let language = use_language();
    let body = move || {
        account.with(|account| {
            let name = account.as_ref().map_or("", |account| &account.name);
            main_screen::delete_account_body(language.get(), name)
        })
    };
    let delete = move |submission: Submission| {
        let Some(AccountSummary { id, .. }) = account.get_untracked() else {
            return;
        };
        submission.run(async move { api::delete_account(&id).await }, move |()| {
            open.set(false);
            // First, so that this screen does not ask for an account that is gone.
            navigation.screen.set(Screen::Overview);
            data.changed();
        });
    };
    view! {
        <ConfirmDialog
            open
            on_close=move |()| open.set(false)
            title=localized(main_screen::delete_account_title)
            body
            confirm=localized(common::delete)
            on_confirm=delete
        />
    }
}
