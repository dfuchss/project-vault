//! The accounts: the sidebar with the profiles, and the screen of one account with its imports
//! and its Depot.

mod add_account;
mod depot;
mod header;
mod history;
mod import;
mod import_review;
mod labels;
mod owners;
mod profiles;
mod sidebar;

pub(crate) use sidebar::SidebarSections;

use crate::api;
use crate::components::button::Button;
use crate::components::empty_state::EmptyState;
use crate::components::icon::Icon;
use crate::i18n::account_detail as texts;
use crate::i18n::use_language;
use crate::screens::transactions::TransactionPane;
use crate::state::{FileDrag, Shell, localized};
use crate::vault_data::VaultData;
use depot::DepotPane;
use header::AccountHeader;
use import::{ImportDialog, StatementImport};
use leptos::prelude::*;
use leptos::task::spawn_local;
use vault_protocol::{AccountSummary, AccountView, DepotView, ImportBatchView, TransactionRow};

/// Tells the answer to the latest request from those that come late.
#[derive(Clone, Copy)]
struct Requests(StoredValue<u32>);

impl Requests {
    fn new() -> Self {
        Self(StoredValue::new(0))
    }

    fn next(self) -> u32 {
        self.0.update_value(|latest| *latest += 1);
        self.0.get_value()
    }

    /// False, too, once the screen is gone.
    fn is_latest(self, request: u32) -> bool {
        self.0.try_get_value() == Some(request)
    }
}

/// The first answer decides what the screen shows; after it, a failed update keeps the old data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LoadState {
    Loading,
    Failed,
    Ready,
}

/// What the screen of an account shows.
#[derive(Clone, Copy)]
struct AccountData {
    id: StoredValue<String>,
    /// From the overview, so it is there at once.
    summary: Memo<Option<AccountSummary>>,
    state: RwSignal<LoadState>,
    transactions: RwSignal<Vec<TransactionRow>>,
    imports: RwSignal<Vec<ImportBatchView>>,
    /// Only of a Depot.
    depot: RwSignal<Option<DepotView>>,
    requests: Requests,
}

impl AccountData {
    /// Fetches the account now and after every change of the vault.
    fn new(account_id: String) -> Self {
        let data = expect_context::<VaultData>();
        let id = StoredValue::new(account_id);
        let summary = Memo::new(move |_| {
            data.overview.with(|overview| {
                let overview = overview.as_ref()?;
                id.with_value(|id| overview.account(id).cloned())
            })
        });
        let account = Self {
            id,
            summary,
            state: RwSignal::new(LoadState::Loading),
            transactions: RwSignal::new(Vec::new()),
            imports: RwSignal::new(Vec::new()),
            depot: RwSignal::new(None),
            requests: Requests::new(),
        };
        let shell = expect_context::<Shell>();
        Effect::new(move |_| {
            data.version.track();
            account.fetch(shell);
        });
        account
    }

    fn fetch(self, shell: Shell) {
        let request = self.requests.next();
        let account_id = self.id.get_value();
        spawn_local(async move {
            let result = api::account_view(&account_id).await;
            if !self.requests.is_latest(request) {
                return;
            }
            match shell.report(result) {
                Some(view) => self.show(view),
                None if self.state.get_untracked() != LoadState::Ready => {
                    self.state.set(LoadState::Failed);
                }
                None => {}
            }
        });
    }

    fn show(self, view: AccountView) {
        self.transactions.set(view.transactions);
        self.imports.set(view.imports);
        self.depot.set(view.depot);
        self.state.set(LoadState::Ready);
    }
}

#[component]
pub(crate) fn AccountScreen(account_id: String) -> impl IntoView {
    let account = AccountData::new(account_id);
    let import = StatementImport::new(account.id);
    view! {
        <div class="account-screen">
            <AccountHeader account=account.summary imports=account.imports import />
            <AccountContent account import />
        </div>
        <DropTarget account import />
        <ImportDialog import />
    }
}

/// What the account holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Content {
    Loading,
    Failed,
    Empty { is_depot: bool },
    Transactions,
    Depot,
}

#[component]
fn AccountContent(account: AccountData, import: StatementImport) -> impl IntoView {
    let shell = expect_context::<Shell>();
    // A Memo, so that new data does not build the pane anew and lose its place.
    let content = Memo::new(move |_| match account.state.get() {
        LoadState::Loading => Content::Loading,
        LoadState::Failed => Content::Failed,
        LoadState::Ready => account.depot.with(|depot| match depot {
            Some(depot) if depot.newest.is_some() => Content::Depot,
            Some(_) => Content::Empty { is_depot: true },
            None if account.transactions.with(Vec::is_empty) => Content::Empty { is_depot: false },
            None => Content::Transactions,
        }),
    });
    let view_of = move || match content.get() {
        Content::Loading => view! { <div class="account-loading" aria-busy="true" /> }.into_any(),
        Content::Failed => view! {
            <EmptyState icon=icondata::LuCircleAlert title=localized(texts::account_not_loaded)>
                <Button on_click=move || account.fetch(shell)>{localized(texts::try_again)}</Button>
            </EmptyState>
        }
        .into_any(),
        Content::Empty { is_depot } => {
            view! { <NothingImported account import is_depot /> }.into_any()
        }
        Content::Transactions => view! { <TransactionPane rows=account.transactions /> }.into_any(),
        Content::Depot => view! { <DepotPane account /> }.into_any(),
    };
    view! { <div class="account-content">{view_of}</div> }
}

#[component]
fn NothingImported(account: AccountData, import: StatementImport, is_depot: bool) -> impl IntoView {
    let title = if is_depot {
        texts::no_holdings_import
    } else {
        texts::no_transactions_import
    };
    let can_import = move || {
        account
            .summary
            .with(|account| account.as_ref().is_some_and(|account| account.can_import))
    };
    view! {
        <EmptyState icon=icondata::LuFileInput title=localized(title)>
            <Show when=can_import>
                <Button disabled=import.busy on_click=move || import.choose()>
                    {localized(texts::import_statement_button)}
                </Button>
            </Show>
        </EmptyState>
    }
}

/// Imports files that are dropped on the window, and says so while they hover over it.
#[component]
fn DropTarget(account: AccountData, import: StatementImport) -> impl IntoView {
    let shell = expect_context::<Shell>();
    let language = use_language();
    let importable_name = move || {
        account.summary.with(|account| {
            let account = account.as_ref().filter(|account| account.can_import)?;
            Some(account.name.clone())
        })
    };
    // Not at once: files dropped before this screen opened were not meant for it.
    Effect::watch(
        move || shell.file_drag.get(),
        move |drag, _, _| {
            if let Some(FileDrag::Dropped(paths)) = drag {
                shell.file_drag.set(None);
                if importable_name().is_some() {
                    import.review_dropped(paths.clone());
                }
            }
        },
        false,
    );
    move || {
        let is_hovering = shell
            .file_drag
            .with(|drag| *drag == Some(FileDrag::Hovering));
        let name = importable_name().filter(|_| is_hovering && !import.busy.get())?;
        let text = texts::drop_statements_here(language.get(), &name);
        Some(view! {
            <div class="drop-hint">
                <Icon icon=icondata::LuFileInput />
                <p>{text}</p>
            </div>
        })
    }
}
