//! The transactions behind a slice of the spending.

use super::spending::NamedSlice;
use crate::api::{self, CallError};
use crate::components::button::{Button, ButtonKind};
use crate::components::dialog::{DialogActions, Modal};
use crate::components::virtual_list::VirtualList;
use crate::format;
use crate::i18n::{common, dashboard as texts, errors, use_language};
use crate::state::localized;
use crate::vault_data::VaultData;
use leptos::prelude::*;
use leptos::task::spawn_local;
use vault_protocol::{Period, TransactionRow};

const ROW_HEIGHT: u32 = 48;
/// The dialog is only as high as its rows, up to this many.
const MOST_ROWS_IN_VIEW: usize = 8;

/// Shows the transactions of `slice` while it is set.
#[component]
pub(super) fn SpendingDetails(
    period: Memo<Period>,
    slice: RwSignal<Option<NamedSlice>>,
) -> impl IntoView {
    let title = move || slice.with(|slice| slice.as_ref().map(|slice| slice.name.clone()));
    view! {
        <Modal
            open=Signal::derive(move || slice.with(Option::is_some))
            on_close=move || slice.set(None)
            title=move || title().unwrap_or_default()
            wide=true
        >
            {move || slice.get().map(|slice| view! { <Details period=period.get_untracked() slice /> })}
            <DialogActions>
                <Button kind=ButtonKind::Primary on_click=move || slice.set(None)>
                    {localized(common::done)}
                </Button>
            </DialogActions>
        </Modal>
    }
}

#[component]
fn Details(period: Period, slice: NamedSlice) -> impl IntoView {
    let vault = expect_context::<VaultData>();
    let language = use_language();
    let rows = RwSignal::new(None::<Result<Vec<TransactionRow>, CallError>>);
    let is_other = slice.slice.is_other();
    let color = slice.color;
    let amount = format::money(slice.slice.amount_cents);
    let category_ids = slice.slice.category_ids;
    let profile = vault.profile.get_untracked();
    spawn_local(async move {
        let answer = api::spending_details(profile.as_deref(), period, &category_ids).await;
        // The dialog may be closed by now.
        let _ = rows.try_set(Some(answer));
    });
    let subtitle = move || {
        let label = texts::period_label(language.get(), period);
        rows.with(|rows| match rows {
            Some(Ok(rows)) => texts::category_detail_subtitle(language.get(), &label, rows.len()),
            _ => label,
        })
    };
    let content = move || match rows.get() {
        None => view! { <div class="spending-rows" aria-busy="true" /> }.into_any(),
        Some(Err(error)) => {
            let text = move || errors::call_error(language.get(), &error);
            view! { <p class="form-error" role="alert">{text}</p> }.into_any()
        }
        Some(Ok(rows)) if rows.is_empty() => {
            view! { <p class="secondary">{localized(texts::no_transactions_in_period)}</p> }
                .into_any()
        }
        Some(Ok(rows)) => view! { <Rows rows with_category=is_other /> }.into_any(),
    };
    view! {
        <div class="spending-summary">
            <span class="legend-key" style=("--mark-color", color) aria-hidden="true" />
            <span class="secondary">{subtitle}</span>
            <strong class="tabular">{amount}</strong>
        </div>
        {content}
    }
}

#[component]
fn Rows(rows: Vec<TransactionRow>, with_category: bool) -> impl IntoView {
    let height = rows.len().min(MOST_ROWS_IN_VIEW) * ROW_HEIGHT as usize;
    view! {
        <div class="spending-rows" style:height=format!("{height}px")>
            <VirtualList
                label=localized(texts::transactions)
                items=Signal::stored(rows)
                row_height=ROW_HEIGHT
                key=|row: &TransactionRow| row.id.clone()
                row=move |row| view! { <SpendingRow row with_category /> }
            />
        </div>
    }
}

/// `with_category` names the category, where the rows are of several.
#[component]
fn SpendingRow(row: TransactionRow, with_category: bool) -> impl IntoView {
    let vault = expect_context::<VaultData>();
    let language = use_language();
    let category = with_category
        .then(|| {
            vault.overview.with_untracked(|overview| {
                let category = overview.as_ref()?.category(row.category_id.as_deref()?)?;
                Some(category.name.clone())
            })
        })
        .flatten();
    let details: Vec<String> = [
        Some(format::date(row.booking_date)),
        category,
        Some(row.purpose),
    ]
    .into_iter()
    .flatten()
    .filter(|text| !text.trim().is_empty())
    .collect();
    let counterparty = row.counterparty.filter(|name| !name.trim().is_empty());
    let name = move || {
        let unknown = || texts::unknown_counterparty(language.get()).to_owned();
        counterparty.clone().unwrap_or_else(unknown)
    };
    view! {
        <span class="two-lines">
            <span class="ellipsis">{name}</span>
            <span class="ellipsis secondary">{details.join(" · ")}</span>
        </span>
        // Without a minus, like every amount of the spending.
        <span class="tabular amount">{format::money(row.amount_cents.saturating_neg())}</span>
    }
}
