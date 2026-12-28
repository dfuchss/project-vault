//! Writing the shown rows to a CSV file.

use super::state::ListState;
use crate::api;
use crate::components::button::{Button, ButtonKind};
use crate::components::icon::Icon;
use crate::i18n::{Language, transactions, use_language};
use crate::state::{Shell, localized};
use leptos::prelude::*;
use leptos::task::spawn_local;

const FILE_NAME: &str = "transactions.csv";

#[component]
pub(super) fn ExportButton() -> impl IntoView {
    let state = expect_context::<ListState>();
    let shell = expect_context::<Shell>();
    let language = use_language();
    let export = move || {
        let language = language.get_untracked();
        // Taken now: the list may change while the user chooses the file.
        let ids: Vec<String> =
            state.with_visible_ids(|ids| ids.iter().map(|&id| id.to_owned()).collect());
        spawn_local(export_rows(shell, language, ids));
    };
    view! {
        <Button
            kind=ButtonKind::Quiet
            disabled=Signal::derive(move || state.visible.with(Vec::is_empty))
            on_click=export
        >
            <Icon icon=icondata::LuDownload />
            {localized(transactions::export_csv_button)}
        </Button>
    }
}

async fn export_rows(shell: Shell, language: Language, ids: Vec<String>) {
    let title = transactions::export_csv_dialog_title(language);
    let target = shell.report(api::choose_export_target(title, FILE_NAME).await);
    let Some(path) = target.flatten() else {
        return;
    };
    let columns = transactions::export_columns(language).map(str::to_owned);
    let answer = api::export_transactions(&path, &ids, &columns).await;
    if shell.report(answer).is_some() {
        let file = path.rsplit(['/', '\\']).next().unwrap_or_default();
        shell
            .toasts
            .success(transactions::exported_rows(language, ids.len(), file));
    }
}
