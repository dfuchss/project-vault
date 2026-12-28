//! The four totals at the top.

use crate::components::chip::{Badge, BadgeKind};
use crate::format;
use crate::i18n::Language;
use crate::i18n::dashboard as texts;
use crate::state::localized;
use leptos::prelude::*;
use vault_protocol::PeriodTotals;

#[component]
pub(super) fn Totals(totals: Memo<PeriodTotals>) -> impl IntoView {
    let amount = move |of: fn(PeriodTotals) -> i64| Signal::derive(move || of(totals.get()));
    let is_expected = Signal::derive(move || totals.get().is_income_expected);
    view! {
        <dl class="totals">
            <Total name=texts::net_worth cents=amount(|totals| totals.net_worth_cents) />
            <Total
                name=texts::income
                class="positive"
                cents=amount(|totals| totals.income_cents)
                expected=is_expected
                note=texts::expected_income_note
            />
            <Total
                name=texts::expense
                class="negative"
                cents=amount(|totals| totals.expense_cents)
            />
            <Total
                name=texts::net
                cents=amount(|totals| totals.net_cents)
                expected=is_expected
                note=texts::expected_net_note
            />
        </dl>
    }
}

/// An amount with its name. An `expected` one never looks like a booked one: it has a badge, a
/// "≈" and the `note` that says where it comes from.
#[component]
fn Total(
    name: fn(Language) -> &'static str,
    #[prop(optional)] class: &'static str,
    cents: Signal<i64>,
    #[prop(into, optional)] expected: Signal<bool>,
    #[prop(optional)] note: Option<fn(Language) -> &'static str>,
) -> impl IntoView {
    let text = move || {
        let amount = format::money(cents.get());
        if expected.get() {
            format!("≈ {amount}")
        } else {
            amount
        }
    };
    view! {
        <div class=format!("card total {class}") class:expected=expected>
            <dt>
                <span class="overline">{localized(name)}</span>
                <Show when=move || expected.get()>
                    <Badge kind=BadgeKind::Accent>{localized(texts::est_tag)}</Badge>
                </Show>
            </dt>
            <dd>
                <span class="total-amount">{text}</span>
                {move || {
                    note.filter(|_| expected.get())
                        .map(|note| view! { <span class="total-note">{localized(note)}</span> })
                }}
            </dd>
        </div>
    }
}
