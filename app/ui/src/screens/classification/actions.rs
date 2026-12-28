//! Running the classification again.

use super::load::{Loaded, Placeholder};
use crate::api;
use crate::components::button::{Button, ButtonKind};
use crate::components::card::Card;
use crate::components::confirm::ConfirmDialog;
use crate::components::empty_state::EmptyState;
use crate::format;
use crate::i18n::dialogs::category_transactions;
use crate::i18n::{Language, classification as texts, use_language};
use crate::state::{Shell, localized};
use crate::vault_data::VaultData;
use leptos::prelude::*;
use leptos::task::spawn_local;
use vault_protocol::{ProgressStage, RerunCounts, RerunOutcome, RerunScope};

/// The re-run of the open vault. It takes a while and goes on when the user looks at another
/// screen, so it belongs to the frame and not to this one.
#[derive(Clone, Copy)]
pub(crate) struct Rerun {
    running: RwSignal<Option<RerunScope>>,
    outcome: RwSignal<Option<RerunOutcome>>,
    data: VaultData,
    shell: Shell,
}

impl Rerun {
    /// Provides it as a context.
    pub(crate) fn provide(data: VaultData) {
        provide_context(Self {
            running: RwSignal::new(None),
            outcome: RwSignal::new(None),
            data,
            shell: expect_context(),
        });
    }

    fn start(self, scope: RerunScope) {
        if self.running.get_untracked().is_some() {
            return;
        }
        self.running.set(Some(scope));
        self.outcome.set(None);
        self.shell.progress.set(None);
        spawn_local(async move {
            let outcome = self.shell.report(api::rerun_classification(scope).await);
            self.shell.progress.set(None);
            // The vault may be closed by now.
            if self.running.is_disposed() {
                return;
            }
            self.running.set(None);
            // Even a failed run may have applied the rules.
            self.data.changed();
            if let Some(outcome) = outcome {
                self.outcome.set(Some(outcome));
                let language = self
                    .shell
                    .settings
                    .with_untracked(|settings| settings.language);
                self.shell.toasts.success(summary(language, &outcome));
            }
        });
    }
}

fn summary(language: Language, outcome: &RerunOutcome) -> String {
    texts::reclassify_result(
        language,
        &format::count(outcome.cleared),
        &format::count(outcome.classification.committed),
        &format::count(outcome.classification.suggested),
    )
}

#[component]
pub(super) fn ActionsTab() -> impl IntoView {
    let data = expect_context::<VaultData>();
    let has_accounts = Memo::new(move |_| {
        data.overview.with(|overview| {
            overview
                .as_ref()
                .is_none_or(|overview| !overview.accounts.is_empty())
        })
    });
    view! {
        <div class="classification-scroll">
            <Card>
                <h2>{localized(texts::reclassify_header)}</h2>
                <p class="secondary">{localized(texts::reclassify_intro)}</p>
                <Show
                    when=move || has_accounts.get()
                    fallback=|| {
                        view! {
                            <EmptyState
                                icon=icondata::LuTags
                                title=localized(texts::no_accounts_to_classify)
                            />
                        }
                    }
                >
                    <Scopes />
                </Show>
            </Card>
        </div>
    }
}

#[component]
fn Scopes() -> impl IntoView {
    let data = expect_context::<VaultData>();
    let rerun = expect_context::<Rerun>();
    let language = use_language();
    let counts = Loaded::<u32, RerunCounts>::new(rerun.shell);
    let fetch = move || counts.fetch(data.version.get(), api::rerun_counts());
    Effect::new(move |_| fetch());
    let retry = move || {
        counts.forget();
        untrack(fetch);
    };
    let asking = RwSignal::new(false);
    let uncategorized =
        Signal::derive(move || counts.value.get().map(|counts| counts.uncategorized));
    let all = Signal::derive(move || counts.value.get().map(|counts| counts.all_except_manual));
    let question = move || {
        let language = language.get();
        let affected = category_transactions(language, all.get().unwrap_or_default());
        texts::reclassify_confirm_body(language, &affected, texts::scope_all_title(language))
    };
    view! {
        <Show
            when=move || !counts.failed.get()
            fallback=move || view! { <Placeholder failed=counts.failed retry /> }
        >
            <div class="scopes">
                <ScopeRow
                    title=texts::scope_uncategorized_title
                    description=texts::scope_uncategorized_desc
                    affected=uncategorized
                    // Does no more than an import, so there is nothing to ask.
                    on_run=move || rerun.start(RerunScope::Uncategorized)
                />
                <ScopeRow
                    title=texts::scope_all_title
                    description=texts::scope_all_desc
                    affected=all
                    on_run=move || asking.set(true)
                />
            </div>
        </Show>
        <p class="secondary classification-hint">{localized(texts::manual_always_respected)}</p>
        <RunState rerun />
        <ConfirmDialog
            open=asking
            on_close=move |()| asking.set(false)
            title=localized(texts::reclassify_confirm_title)
            body=question
            confirm=localized(texts::reclassify_confirm)
            kind=ButtonKind::Primary
            on_confirm=move |_| {
                asking.set(false);
                rerun.start(RerunScope::AllExceptManual);
            }
        />
    }
}

/// What a scope does, how many transactions it reaches and its button.
#[component]
fn ScopeRow(
    title: fn(Language) -> &'static str,
    description: fn(Language) -> &'static str,
    /// None while it is counted.
    affected: Signal<Option<usize>>,
    on_run: impl Fn() + Send + Sync + 'static,
) -> impl IntoView {
    let rerun = expect_context::<Rerun>();
    let language = use_language();
    let reach = move || match affected.get() {
        Some(count) => {
            let language = language.get();
            texts::scope_affects(language, &category_transactions(language, count))
        }
        None => texts::loading(language.get()).to_owned(),
    };
    let blocked =
        move || rerun.running.get().is_some() || affected.get().is_none_or(|count| count == 0);
    view! {
        <section class="scope">
            <div class="scope-text">
                <h3>{localized(title)}</h3>
                <p class="secondary">{localized(description)}</p>
                <p class="scope-reach tabular">{reach}</p>
            </div>
            <Button
                kind=ButtonKind::Primary
                disabled=Signal::derive(blocked)
                on_click=on_run
            >
                {localized(texts::reclassify_confirm)}
                <span class="visually-hidden">": " {localized(title)}</span>
            </Button>
        </section>
    }
}

/// The progress of the run, and afterwards what it did.
#[component]
fn RunState(rerun: Rerun) -> impl IntoView {
    let language = use_language();
    // Only the embedding model takes long enough to report how far it is.
    let embedding = move || {
        let progress = rerun.shell.progress.get()?;
        (progress.stage == ProgressStage::Suggesting && progress.total > 0).then_some(progress)
    };
    let running_text = move || match embedding() {
        Some(progress) => texts::reclassify_embedding(
            language.get(),
            &format::count(progress.done),
            &format::count(progress.total),
        ),
        None => texts::reclassify_running(language.get()).to_owned(),
    };
    let result = move || {
        let outcome = rerun.outcome.get()?;
        let language = language.get();
        let failed = outcome
            .classification
            .embedding_failed
            .then(|| view! { <p>{texts::reclassify_embedding_failed(language)}</p> });
        Some(view! {
            <div class="run-result">
                <p>{summary(language, &outcome)}</p>
                {failed}
            </div>
        })
    };
    view! {
        <Show when=move || rerun.running.get().is_some()>
            <div class="run-progress">
                <span class="tabular">{running_text}</span>
                <progress
                    aria-label=localized(texts::reclassify_running)
                    max=move || embedding().map(|progress| progress.total)
                    value=move || embedding().map(|progress| progress.done)
                />
            </div>
        </Show>
        <div role="status">{result}</div>
    }
}
