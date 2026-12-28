//! The imports of an account. Each can be taken back.

use super::import_review::CheckBadge;
use crate::api;
use crate::components::button::{Button, ButtonKind, IconButton};
use crate::components::confirm::ConfirmDialog;
use crate::components::dialog::{DialogActions, Modal};
use crate::components::submission::Submission;
use crate::format::{self, LocalTime};
use crate::i18n::account_detail as texts;
use crate::i18n::{Language, common, import_service, main_screen, use_language};
use crate::state::{Shell, localized};
use crate::vault_data::VaultData;
use leptos::prelude::*;
use vault_protocol::ImportBatchView;

#[component]
pub(super) fn HistoryDialog(
    open: RwSignal<bool>,
    imports: RwSignal<Vec<ImportBatchView>>,
) -> impl IntoView {
    let removing = RwSignal::new(None);
    view! {
        <Modal
            open
            on_close=move || open.set(false)
            title=localized(texts::import_history_title)
            wide=true
        >
            <Show
                when=move || imports.with(|imports| !imports.is_empty())
                fallback=|| {
                    view! { <p class="secondary">{localized(texts::nothing_imported_yet)}</p> }
                }
            >
                <ul class="import-history">
                    <For
                        each=move || imports.get()
                        key=|batch| batch.id.clone()
                        children=move |batch| view! { <BatchRow batch removing /> }
                    />
                </ul>
            </Show>
            <DialogActions>
                <Button kind=ButtonKind::Primary on_click=move || open.set(false)>
                    {localized(common::done)}
                </Button>
            </DialogActions>
        </Modal>
        <RemoveImportDialog removing />
    }
}

#[component]
fn BatchRow(batch: ImportBatchView, removing: RwSignal<Option<ImportBatchView>>) -> impl IntoView {
    let language = use_language();
    let source = batch.source_name.clone();
    let details = {
        let batch = batch.clone();
        move || batch_details(language.get(), &batch)
    };
    view! {
        <li class="import-batch">
            <div class="batch-text">
                <span class="file-name">{batch.source_name.clone()}</span>
                <span class="secondary">{details}</span>
            </div>
            <CheckBadge check=batch.check />
            <IconButton
                icon=icondata::LuUndo2
                label=move || texts::undo_import_of(language.get(), &source)
                on_click=move || removing.set(Some(batch.clone()))
            />
        </li>
    }
}

/// Which statement it was, what it brought and when it was imported.
fn batch_details(language: Language, batch: &ImportBatchView) -> String {
    let number = batch.statement_number.as_deref();
    let days = match (batch.period_start, batch.period_end) {
        (Some(first), Some(last)) => {
            let (first, last) = (format::date(first), format::date(last));
            Some(import_service::period(language, &first, &last))
        }
        (first, last) => first.or(last).or(batch.valuation_date).map(format::date),
    };
    let imported_at = LocalTime::from_millis(batch.imported_at);
    let imported_at = imported_at.map_or_else(|| "—".to_owned(), format::date_time);
    let parts = [
        number.map(|number| texts::statement_number(language, number)),
        days,
        Some(texts::entry_count(language, batch.item_count as usize)),
        Some(texts::imported_at(language, &imported_at)),
    ];
    parts.into_iter().flatten().collect::<Vec<_>>().join(" · ")
}

#[component]
fn RemoveImportDialog(removing: RwSignal<Option<ImportBatchView>>) -> impl IntoView {
    let data = expect_context::<VaultData>();
    let shell = expect_context::<Shell>();
    let language = use_language();
    let body = move || {
        removing.with(|batch| {
            let batch = batch.as_ref();
            batch.map_or_else(String::new, |batch| {
                let items = batch.item_count as usize;
                main_screen::undo_import_body(language.get(), &batch.source_name, items)
            })
        })
    };
    let remove = move |submission: Submission| {
        let Some(ImportBatchView {
            id, source_name, ..
        }) = removing.get_untracked()
        else {
            return;
        };
        submission.run(async move { api::delete_import(&id).await }, move |()| {
            removing.set(None);
            let text = main_screen::removed_import(language.get_untracked(), &source_name);
            shell.toasts.success(text);
            data.changed();
        });
    };
    view! {
        <ConfirmDialog
            open=Signal::derive(move || removing.with(Option::is_some))
            on_close=move |()| removing.set(None)
            title=localized(main_screen::undo_import_title)
            body
            confirm=localized(common::remove)
            on_confirm=remove
        />
    }
}
