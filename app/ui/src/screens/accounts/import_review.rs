//! What importing the chosen files would do, before anything is stored.

use super::import::item_count;
use crate::components::button::{Button, ButtonKind};
use crate::components::chip::{Badge, BadgeKind};
use crate::components::dialog::DialogActions;
use crate::components::icon::Icon;
use crate::components::virtual_list::VirtualList;
use crate::format;
use crate::i18n::import_service as texts;
use crate::i18n::{Language, account_detail, common, dialogs, use_language};
use crate::state::localized;
use leptos::prelude::*;
use vault_protocol::{
    FileFailure, FilePreview, ImportReview, ImportWarning, PreviewContent, StatementCheck,
};

const ROW_HEIGHT: u32 = 30;
/// Longer lists scroll.
const VISIBLE_ROWS: usize = 9;

#[component]
pub(super) fn ReviewContent(
    review: ImportReview,
    on_close: Callback<()>,
    #[prop(into)] on_confirm: Callback<()>,
) -> impl IntoView {
    let language = use_language();
    let new_items = item_count(&review);
    let ImportReview {
        files, failures, ..
    } = review;
    let count = files.len();
    let summary = (count > 1).then(|| {
        let items = files.iter().map(row_count).sum();
        view! { <p>{move || dialogs::items_across_files(language.get(), items, count)}</p> }
    });
    let previews = files
        .into_iter()
        .map(|file| view! { <FileReview file is_only=count == 1 /> })
        .collect_view();
    let failed = (!failures.is_empty()).then(|| view! { <Failures failures /> });
    let confirm = move || {
        let text = if count > 1 {
            common::import_all
        } else {
            common::import_action
        };
        text(language.get())
    };
    view! {
        <div class="import-files">{summary} {failed} {previews}</div>
        <DialogActions>
            <Button on_click=move || on_close.run(())>
                {localized(if count == 0 { account_detail::close } else { common::cancel })}
            </Button>
            <Show when=move || count != 0>
                <Button
                    kind=ButtonKind::Primary
                    disabled=new_items == 0
                    on_click=move || on_confirm.run(())
                >
                    {confirm}
                </Button>
            </Show>
        </DialogActions>
    }
}

fn row_count(file: &FilePreview) -> usize {
    match &file.content {
        PreviewContent::Transactions { rows, .. } => rows.len(),
        PreviewContent::Depot { positions, .. } => positions.len(),
    }
}

/// The files that cannot be imported, with the reasons.
#[component]
fn Failures(failures: Vec<FileFailure>) -> impl IntoView {
    let language = use_language();
    let rows = failures
        .into_iter()
        .map(
            |FileFailure {
                 source_name,
                 reason,
             }| {
                view! {
                    <li>
                        <strong class="file-name">{source_name}</strong>
                        <p>{move || texts::failure(language.get(), &reason)}</p>
                    </li>
                }
            },
        )
        .collect_view();
    view! {
        <section class="import-failures" role="alert">
            <Icon icon=icondata::LuFileX />
            <div>
                <h3>{localized(dialogs::files_left_out)}</h3>
                <ul>{rows}</ul>
            </div>
        </section>
    }
}

/// One file: its check, its warnings and its rows, which start folded if there are more files.
#[component]
fn FileReview(file: FilePreview, is_only: bool) -> impl IntoView {
    let language = use_language();
    let summary = content_summary(&file.content);
    let count = row_count(&file);
    let FilePreview {
        source_name,
        check,
        warnings,
        content,
    } = file;
    let note = match check {
        StatementCheck::Passed => None,
        StatementCheck::Failed => Some(dialogs::does_not_reconcile_importable as fn(Language) -> _),
        StatementCheck::NotVerifiable => Some(dialogs::balance_not_verifiable as fn(Language) -> _),
    };
    let note = note.map(|note| {
        let class = if check == StatementCheck::Failed {
            "import-warning"
        } else {
            "secondary"
        };
        view! { <p class=class>{localized(note)}</p> }
    });
    view! {
        <section class="import-file">
            <div class="file-head">
                <h3 class="file-name">{source_name.clone()}</h3>
                <CheckBadge check=Some(check) />
            </div>
            <p class="secondary">{move || summary(language.get())}</p>
            <Warnings warnings />
            {note}
            <details open=is_only>
                <summary>
                    <Icon icon=icondata::LuChevronRight />
                    {move || account_detail::entry_count(language.get(), count)}
                </summary>
                <PreviewRows source_name content />
            </details>
        </section>
    }
}

/// The counts and the days of a file.
fn content_summary(content: &PreviewContent) -> impl Fn(Language) -> String + use<> {
    let (count, duplicates, days) = match content {
        PreviewContent::Transactions { rows, duplicates } => {
            let dates = || rows.iter().map(|row| row.booking_date);
            (
                rows.len(),
                Some(*duplicates),
                dates().min().zip(dates().max()),
            )
        }
        PreviewContent::Depot {
            valuation_date,
            positions,
        } => (positions.len(), None, valuation_date.zip(*valuation_date)),
    };
    move |language| {
        let mut parts = vec![match duplicates {
            Some(_) => texts::transactions_count(language, count),
            None => texts::holdings_count(language, count),
        }];
        if let Some(duplicates) = duplicates.filter(|duplicates| *duplicates > 0) {
            parts.push(texts::new_vs_imported(
                language,
                count - duplicates,
                duplicates,
            ));
        }
        if let Some((first, last)) = days {
            parts.push(if first == last {
                format::date(first)
            } else {
                texts::period(language, &format::date(first), &format::date(last))
            });
        }
        parts.join(" · ")
    }
}

#[component]
fn Warnings(warnings: Vec<ImportWarning>) -> impl IntoView {
    let language = use_language();
    warnings
        .into_iter()
        .map(|warning| {
            view! {
                <p class="import-warning">
                    <Icon icon=icondata::LuTriangleAlert />
                    <span>{move || texts::warning(language.get(), &warning)}</span>
                </p>
            }
        })
        .collect_view()
}

/// The outcome of a balance check; None stands for live prices, which have none.
#[component]
pub(super) fn CheckBadge(check: Option<StatementCheck>) -> impl IntoView {
    let (kind, text): (_, fn(Language) -> &'static str) = match check {
        Some(StatementCheck::Passed) => (BadgeKind::Success, account_detail::check_passed),
        Some(StatementCheck::Failed) => (BadgeKind::Danger, account_detail::check_failed),
        Some(StatementCheck::NotVerifiable) => {
            (BadgeKind::Neutral, account_detail::check_not_verifiable)
        }
        None => (BadgeKind::Accent, account_detail::live_prices),
    };
    view! { <Badge kind>{localized(text)}</Badge> }
}

/// A row of a file, of either kind.
#[derive(Clone)]
struct PreviewRow {
    /// Only of a transaction.
    date: Option<String>,
    text: String,
    amount_cents: i64,
    is_duplicate: bool,
}

fn preview_rows(content: PreviewContent) -> Vec<PreviewRow> {
    match content {
        PreviewContent::Transactions { rows, .. } => rows
            .into_iter()
            .map(|row| PreviewRow {
                date: Some(format::date(row.booking_date)),
                text: row.counterparty.unwrap_or(row.purpose),
                amount_cents: row.amount_cents,
                is_duplicate: row.is_duplicate,
            })
            .collect(),
        PreviewContent::Depot { positions, .. } => positions
            .into_iter()
            .map(|position| PreviewRow {
                date: None,
                text: position.name,
                amount_cents: position.market_value_cents,
                is_duplicate: false,
            })
            .collect(),
    }
}

#[component]
fn PreviewRows(source_name: String, content: PreviewContent) -> impl IntoView {
    let is_money_flow = matches!(content, PreviewContent::Transactions { .. });
    let rows = preview_rows(content);
    let height = rows.len().min(VISIBLE_ROWS) * ROW_HEIGHT as usize;
    // The rows never change, so their place identifies them.
    let rows: Vec<(usize, PreviewRow)> = rows.into_iter().enumerate().collect();
    view! {
        <div class="preview-rows" style:height=format!("{height}px")>
            <VirtualList
                label=source_name
                items=Signal::stored(rows)
                row_height=ROW_HEIGHT
                key=|(index, _)| *index
                row=move |(_, row)| view! { <PreviewRowView row is_money_flow /> }
            />
        </div>
    }
}

#[component]
fn PreviewRowView(row: PreviewRow, is_money_flow: bool) -> impl IntoView {
    let class = match row.amount_cents.signum() {
        1 if is_money_flow => "amount tabular positive",
        -1 if is_money_flow => "amount tabular negative",
        _ => "amount tabular",
    };
    let duplicate = row
        .is_duplicate
        .then(|| view! { <Badge>{localized(texts::already_imported)}</Badge> });
    view! {
        {row.date.map(|date| view! { <span class="tabular secondary">{date}</span> })}
        <span class="preview-text ellipsis">{row.text}</span>
        {duplicate}
        <span class=class>{format::money(row.amount_cents)}</span>
    }
}
