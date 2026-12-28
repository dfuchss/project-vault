//! The panel with everything about the open row: its category and where it came from. In a wide
//! window it has a column of its own, also while it is empty; in a narrow one it lies over the
//! list. Either way the list keeps its width.

use super::category_picker::CategoryPicker;
use super::correction::Corrections;
use super::line::{Amount, CategoryChip, acceptable_suggestion};
use super::state::ListState;
use crate::api::{self, CallError};
use crate::components::button::{Button, IconButton};
use crate::format;
use crate::i18n::{Language, account_detail, common, transactions, use_language};
use crate::state::{Shell, localized};
use crate::vault_data::VaultData;
use leptos::prelude::*;
use leptos::task::spawn_local;
use vault_protocol::{
    CategorySource, CommandError, ImportBatchView, StatementCheck, TransactionDetails,
    TransactionRow,
};

#[component]
pub(super) fn Inspector(show_account: bool) -> impl IntoView {
    let state = expect_context::<ListState>();
    let details = fetch_details(state);
    view! {
        <aside
            class="txn-inspector"
            class:open=move || state.opened_row.with(Option::is_some)
            aria-label=localized(account_detail::transaction)
            on:keydown=move |event| {
                if event.key() == "Escape" {
                    state.close_inspector();
                }
            }
        >
            {move || match state.opened_row.get() {
                Some(row) => view! { <InspectorCard row details show_account /> }.into_any(),
                None => view! { <Hint /> }.into_any(),
            }}
        </aside>
    }
}

/// What the empty panel is for, and the keys of the list.
#[component]
fn Hint() -> impl IntoView {
    let keys = [
        (
            "↑ ↓",
            transactions::key_move as fn(Language) -> &'static str,
        ),
        ("↵", transactions::key_category),
        ("A", transactions::accept_suggestion),
        ("X", transactions::dismiss_suggestion),
        ("␣", transactions::key_pick),
    ];
    let entries = keys
        .map(|(key, meaning)| {
            view! {
                <dt>
                    <kbd>{key}</kbd>
                </dt>
                <dd>{localized(meaning)}</dd>
            }
        })
        .collect_view();
    view! {
        <div class="txn-hint">
            <p>{localized(transactions::select_transaction_hint)}</p>
            <dl>{entries}</dl>
        </div>
    }
}

/// The details of the open row, fetched again after every change. Those of another row are not
/// shown, see [`Origin`].
fn fetch_details(state: ListState) -> RwSignal<Option<TransactionDetails>> {
    let shell = expect_context::<Shell>();
    let data = expect_context::<VaultData>();
    let details = RwSignal::new(None::<TransactionDetails>);
    let opened_id = Memo::new(move |_| {
        state
            .opened_row
            .with(|row| row.as_ref().map(|row| row.id.clone()))
    });
    Effect::new(move |_| {
        data.version.track();
        let Some(id) = opened_id.get() else {
            return;
        };
        spawn_local(async move {
            let answer = api::transaction_details(&id).await;
            // Late answers are dropped. So is a row that has just gone: the list follows.
            let is_current = opened_id.try_get_untracked().flatten().as_ref() == Some(&id);
            let is_gone = matches!(
                answer,
                Err(CallError::Command(CommandError::Missing { .. }))
            );
            if is_current
                && !is_gone
                && let Some(answer) = shell.report(answer)
            {
                details.set(Some(answer));
            }
        });
    });
    details
}

#[component]
fn InspectorCard(
    row: TransactionRow,
    details: RwSignal<Option<TransactionDetails>>,
    show_account: bool,
) -> impl IntoView {
    let state = expect_context::<ListState>();
    let id = row.id.clone();
    let own_details = Memo::new(move |_| {
        details.with(|details| {
            let own = |details: &&TransactionDetails| details.transaction.id == id;
            details.as_ref().filter(own).cloned()
        })
    });
    let title = row.counterparty.clone();
    let purpose = row.purpose.clone();
    view! {
        <div class="card txn-card">
            <div class="txn-card-head">
                <h2>{localized(account_detail::transaction)}</h2>
                <IconButton
                    icon=icondata::LuX
                    label=localized(account_detail::close)
                    on_click=move || state.close_inspector()
                />
            </div>
            <div class="txn-summary">
                {title.map(|title| view! { <p class="txn-card-title">{title}</p> })}
                <Amount cents=row.amount_cents />
            </div>
            <CategorySection row=row.clone() details=own_details />
            <Facts row show_account />
            <h3 class="overline">{localized(account_detail::purpose)}</h3>
            <p class="txn-purpose">{purpose}</p>
            <h3 class="overline">{localized(account_detail::origin)}</h3>
            {move || own_details.get().map(|details| view! { <Origin origin=details.origin /> })}
        </div>
    }
}

/// The picker and, while there is no category, the suggestion.
#[component]
fn CategorySection(
    row: TransactionRow,
    details: Memo<Option<TransactionDetails>>,
) -> impl IntoView {
    let state = expect_context::<ListState>();
    let corrections = expect_context::<Corrections>();
    let language = use_language();
    let id = StoredValue::new(row.id.clone());
    let has_category = row.category_id.is_some();
    let source = move || {
        let source = details.with(|details| details.as_ref()?.category_source)?;
        Some(category_source(language.get(), source))
    };
    view! {
        <div class="txn-category">
            <CategoryPicker
                amounts_cents=Signal::stored(vec![row.amount_cents])
                value=Signal::stored(row.category_id.clone())
                open=state.picker_open
                label=localized(account_detail::category)
                bare=true
                placeholder=localized(account_detail::uncategorized)
                active=Signal::stored(has_category)
                on_select=Callback::new(move |category_id| {
                    corrections.propose(id.get_value(), category_id);
                })
            />
            {has_category
                .then(|| view! { <span class="secondary txn-source">{source}</span> })}
        </div>
        <Suggestion row />
    }
}

fn category_source(language: Language, source: CategorySource) -> &'static str {
    match source {
        CategorySource::Manual => transactions::source_manual(language),
        CategorySource::UserRule => transactions::source_user_rule(language),
        CategorySource::SeedRule => transactions::source_seed_rule(language),
    }
}

#[component]
fn Suggestion(row: TransactionRow) -> impl IntoView {
    let corrections = expect_context::<Corrections>();
    let data = expect_context::<VaultData>();
    let row = StoredValue::new(row);
    let acceptable = Memo::new(move |_| row.with_value(|row| acceptable_suggestion(data, row)));
    move || {
        acceptable.get().map(|category_id| {
            let suggestion_id = category_id.clone();
            let accept = move || {
                corrections.propose(row.with_value(|row| row.id.clone()), category_id.clone());
            };
            view! {
                <div class="txn-proposal">
                    <span class="secondary">{localized(account_detail::suggested)}</span>
                    <CategoryChip category_id=None suggestion_id=Some(suggestion_id) />
                    <div class="txn-proposal-actions">
                        <Button on_click=accept>{localized(common::accept)}</Button>
                        <Button on_click=move || row.with_value(|row| corrections.dismiss(row))>
                            {localized(common::dismiss)}
                        </Button>
                    </div>
                </div>
            }
        })
    }
}

#[component]
fn Fact(label: fn(Language) -> &'static str, value: String) -> impl IntoView {
    view! {
        <dt>{localized(label)}</dt>
        <dd>{value}</dd>
    }
}

#[component]
fn Facts(row: TransactionRow, show_account: bool) -> impl IntoView {
    let data = expect_context::<VaultData>();
    let account = show_account
        .then(|| {
            data.overview.with_untracked(|overview| {
                Some(overview.as_ref()?.account(&row.account_id)?.name.clone())
            })
        })
        .flatten();
    let value_date = row.value_date.map_or_else(|| "—".to_owned(), format::date);
    view! {
        <dl class="txn-facts">
            {account
                .map(|name| view! { <Fact label=account_detail::account_label value=name /> })}
            <Fact label=account_detail::booking_date value=format::date(row.booking_date) />
            <Fact label=account_detail::value_date value=value_date />
            {row
                .booking_type
                .map(|name| view! { <Fact label=account_detail::transaction_type value=name /> })}
        </dl>
    }
}

/// The import a transaction came from.
#[component]
fn Origin(origin: Option<ImportBatchView>) -> impl IntoView {
    let language = use_language();
    let Some(origin) = origin else {
        return view! { <p>"—"</p> }.into_any();
    };
    let period = origin
        .period_start
        .zip(origin.period_end)
        .map(|(start, end)| format!("{} – {}", format::date(start), format::date(end)));
    let imported = format::LocalTime::from_millis(origin.imported_at)
        .map_or_else(|| "—".to_owned(), format::date_time);
    let check = origin.check;
    let answer = move || match check {
        Some(StatementCheck::Passed) => account_detail::check_passed(language.get()),
        Some(StatementCheck::Failed) => account_detail::check_failed(language.get()),
        // Such as a CSV export, which does not state its totals.
        Some(StatementCheck::NotVerifiable) | None => {
            account_detail::check_not_verifiable(language.get())
        }
    };
    view! {
        <dl class="txn-facts">
            <Fact label=account_detail::source value=origin.source_name />
            {origin
                .statement_number
                .map(|number| view! { <Fact label=account_detail::statement value=number /> })}
            {period.map(|period| view! { <Fact label=account_detail::period value=period /> })}
            <Fact label=account_detail::imported value=imported />
            <dt>{localized(account_detail::balance_check)}</dt>
            <dd>{answer}</dd>
        </dl>
    }
    .into_any()
}
