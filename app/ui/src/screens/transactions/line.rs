//! One transaction as two lines of text and its amount, in every list that shows some.

use crate::components::chip::{Badge, Chip};
use crate::format;
use crate::i18n::{account_detail, use_language};
use crate::vault_data::VaultData;
use leptos::prelude::*;
use vault_protocol::{CategoryView, TransactionRow, category_allowed_for_amount};

/// The dates, who and what for, the category or the suggestion, and the amount. `children` come
/// after the category, such as buttons for the suggestion.
#[component]
pub(super) fn TransactionLine(
    row: TransactionRow,
    /// Names the account, for lists across several.
    #[prop(optional)]
    show_account: bool,
    #[prop(optional)] children: Option<Children>,
) -> impl IntoView {
    let language = use_language();
    let data = expect_context::<VaultData>();
    let account_id = row.account_id;
    let account = move || {
        let name = data
            .overview
            .with(|overview| Some(overview.as_ref()?.account(&account_id)?.name.clone()));
        name.map(|name| view! { <Badge>{name}</Badge> })
    };
    let value_date = row
        .value_date
        .filter(|date| *date != row.booking_date)
        .map(|date| {
            let label = move || account_detail::value_date_short(language.get());
            view! { <span class="txn-value-date">{label} " " {format::date(date)}</span> }
        });
    let (title, note) = match row.counterparty {
        Some(counterparty) => (counterparty, Some(row.purpose)),
        None => (row.purpose, row.booking_type),
    };
    view! {
        <div class="txn-line">
            <span class="txn-dates tabular">
                <span>{format::date(row.booking_date)}</span>
                {value_date}
            </span>
            <span class="txn-text">
                <span class="txn-title ellipsis">{title}</span>
                <span class="txn-notes">
                    {show_account.then_some(account)}
                    <CategoryChip
                        category_id=row.category_id
                        suggestion_id=row.suggested_category_id
                    />
                    {children.map(|children| children())} <span class="ellipsis">{note}</span>
                </span>
            </span>
            <Amount cents=row.amount_cents />
        </div>
    }
}

/// An amount in the colour of its direction, which the minus sign tells, too.
#[component]
pub(super) fn Amount(cents: i64) -> impl IntoView {
    view! {
        <span class="txn-amount tabular" class:debit=move || cents < 0>
            {format::money(cents)}
        </span>
    }
}

/// The category, or else the suggestion as a dashed chip with a question mark.
#[component]
pub(super) fn CategoryChip(
    category_id: Option<String>,
    suggestion_id: Option<String>,
) -> impl IntoView {
    let data = expect_context::<VaultData>();
    let dashed = category_id.is_none();
    let shown_id = category_id.or(suggestion_id);
    let category = Memo::new(move |_| find_category(data, shown_id.as_deref()?));
    move || {
        category.get().map(|category| {
            let mark = if dashed { " ?" } else { "" };
            view! {
                <Chip color=category.color.unwrap_or_else(|| "var(--outline)".to_owned()) dashed>
                    {category.name}
                    {mark}
                </Chip>
            }
        })
    }
}

fn find_category(data: VaultData, id: &str) -> Option<CategoryView> {
    data.overview
        .with(|overview| overview.as_ref()?.category(id).cloned())
}

/// The suggestion of a row if the user may accept it. Older vaults hold some that the sign of the
/// amount rules out.
pub(super) fn acceptable_suggestion(data: VaultData, row: &TransactionRow) -> Option<String> {
    let id = row.suggested_category_id.as_ref()?;
    let category = find_category(data, id)?;
    let is_acceptable = row.category_id.is_none()
        && category.enabled
        && category_allowed_for_amount(row.amount_cents, category.kind);
    is_acceptable.then_some(category.id)
}
