//! The review inbox: what still needs a category, across the shown accounts.

use super::pane::Pane;
use crate::api;
use crate::components::button::Button;
use crate::components::card::Card;
use crate::components::empty_state::EmptyState;
use crate::components::segmented::Segmented;
use crate::i18n::{account_detail, review, use_language};
use crate::screens::Navigation;
use crate::state::{Shell, localized};
use crate::vault_data::VaultData;
use leptos::prelude::*;
use leptos::task::spawn_local;
use vault_protocol::TransactionRow;

/// Which transactions the screen lists.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Scope {
    /// Those without a category.
    #[default]
    ToFile,
    /// All of the shown accounts, to search across them.
    Everything,
}

/// The uncategorized transactions of every shown account. The screen stays open when none
/// is left.
#[component]
pub(crate) fn ReviewScreen() -> impl IntoView {
    let pending = expect_context::<Navigation>().review_pending;
    let language = use_language();
    let scope = RwSignal::new(Scope::default());
    let inbox = Inbox::fetch(scope);
    view! {
        <div class="review">
            <Card class="review-head">
                <div class="review-title">
                    <h1>{localized(review::review)}</h1>
                    <span class="badge accent">
                        {move || review::review_pending(language.get(), pending.get())}
                    </span>
                    <Segmented
                        label=localized(review::scope)
                        options=vec![
                            (Scope::ToFile, localized(review::scope_to_file).into()),
                            (Scope::Everything, localized(review::scope_everything).into()),
                        ]
                        value=scope
                    />
                </div>
                <p class="secondary">{localized(review::review_subtitle)}</p>
            </Card>
            <InboxList inbox scope />
        </div>
    }
}

#[component]
fn InboxList(inbox: Inbox, scope: RwSignal<Scope>) -> impl IntoView {
    let has_rows = Memo::new(move |_| inbox.rows.with(Option::is_some));
    let is_inbox = Signal::derive(move || scope.get() == Scope::ToFile);
    move || {
        if has_rows.get() {
            let rows = Signal::derive(move || inbox.rows.get().unwrap_or_default());
            view! { <Pane rows show_accounts=true is_inbox /> }.into_any()
        } else if inbox.failed.get() {
            view! {
                <EmptyState icon=icondata::LuCircleAlert title=localized(review::not_loaded)>
                    <Button on_click=move || {
                        inbox.retry.update(|count| *count += 1);
                    }>{localized(account_detail::try_again)}</Button>
                </EmptyState>
            }
            .into_any()
        } else {
            ().into_any()
        }
    }
}

#[derive(Clone, Copy)]
struct Inbox {
    /// None until the first answer.
    rows: RwSignal<Option<Vec<TransactionRow>>>,
    /// Whether the last request failed, which a toast has said.
    failed: RwSignal<bool>,
    retry: RwSignal<u32>,
}

impl Inbox {
    /// Fetches the rows now and after every change. The old ones stay until the new are there.
    fn fetch(scope: RwSignal<Scope>) -> Self {
        let shell = expect_context::<Shell>();
        let data = expect_context::<VaultData>();
        let inbox = Self {
            rows: RwSignal::new(None),
            failed: RwSignal::new(false),
            retry: RwSignal::new(0),
        };
        let latest = StoredValue::new(0_u32);
        Effect::new(move |_| {
            data.version.track();
            inbox.retry.track();
            let profile = data.profile.get();
            let scope = scope.get();
            latest.update_value(|latest| *latest += 1);
            let request = latest.get_value();
            spawn_local(async move {
                let answer = match scope {
                    Scope::ToFile => api::review_inbox(profile.as_deref()).await,
                    Scope::Everything => api::transactions(profile.as_deref()).await,
                };
                if latest.try_get_value() != Some(request) {
                    return;
                }
                let rows = shell.report(answer);
                inbox.failed.set(rows.is_none());
                if rows.is_some() {
                    inbox.rows.set(rows);
                }
            });
        });
        inbox
    }
}
