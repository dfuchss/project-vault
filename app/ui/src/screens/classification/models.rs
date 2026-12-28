//! The two models that suggest categories: whether they run, and how sure they must be.

use super::explain::ExplainState;
use super::load::{Loaded, Placeholder};
use crate::api;
use crate::components::button::Button;
use crate::components::card::Card;
use crate::components::switch::Switch;
use crate::format;
use crate::i18n::{Language, classification as texts, use_language};
use crate::state::{Shell, localized};
use leptos::prelude::*;
use leptos::task::spawn_local;
use vault_protocol::ClassifierSettings;

#[derive(Clone, Copy)]
struct Editor {
    settings: Loaded<(), ClassifierSettings>,
    explain: ExplainState,
    shell: Shell,
}

impl Editor {
    fn fetch(self) {
        self.settings.fetch((), api::classifier_settings());
    }

    fn retry(self) {
        self.settings.forget();
        self.fetch();
    }

    fn current(self) -> ClassifierSettings {
        self.settings.value.get().unwrap_or_default()
    }

    /// Shows a change, such as while a slider moves, without saving it.
    fn show(self, change: impl FnOnce(&mut ClassifierSettings)) {
        self.settings
            .value
            .update(|settings| change(settings.get_or_insert_default()));
    }

    /// Saves what is shown. No other screen shows anything that depends on it, so the vault does
    /// not count as changed; only the explanations do.
    fn save(self) {
        let settings = untrack(|| self.current());
        spawn_local(async move {
            let saved = api::save_classifier_settings(settings).await;
            if self.shell.report(saved).is_some() {
                self.explain.settings_changed();
            } else if !self.settings.value.is_disposed() {
                // Back to what the vault has.
                self.retry();
            }
        });
    }

    fn change(self, change: impl FnOnce(&mut ClassifierSettings)) {
        self.show(change);
        self.save();
    }
}

#[component]
pub(super) fn ModelsTab() -> impl IntoView {
    let shell = expect_context::<Shell>();
    let editor = Editor {
        settings: Loaded::new(shell),
        explain: expect_context(),
        shell,
    };
    editor.fetch();
    let is_default = move || editor.current() == ClassifierSettings::default();
    let both_off = move || {
        let settings = editor.current();
        !settings.statistical_enabled && !settings.embedding_enabled
    };
    view! {
        <div class="classification-scroll">
            <div class="models-head">
                <p class="secondary">{localized(texts::models_intro)}</p>
                <Button
                    disabled=Signal::derive(is_default)
                    on_click=move || {
                        editor.change(|settings| *settings = ClassifierSettings::default());
                    }
                >
                    {localized(texts::reset_to_defaults)}
                </Button>
            </div>
            <Show
                when=move || editor.settings.value.with(Option::is_some)
                fallback=move || {
                    view! {
                        <Placeholder failed=editor.settings.failed retry=move || editor.retry() />
                    }
                }
            >
                <div role="status">
                    {move || {
                        both_off()
                            .then(|| {
                                view! {
                                    <p class="warning-note">
                                        {localized(texts::both_models_off_warning)}
                                    </p>
                                }
                            })
                    }}
                </div>
                <div class="models">
                    <StatisticalCard editor />
                    <EmbeddingCard editor />
                </div>
            </Show>
            <p class="secondary classification-hint">
                {localized(texts::settings_apply_note)} " " {localized(texts::settings_scope_note)}
            </p>
        </div>
    }
}

/// Whether a model can run in this build.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Status {
    AlwaysOn,
    Checking,
    Loaded,
    Missing,
}

impl Status {
    const fn text(self, language: Language) -> &'static str {
        match self {
            Self::AlwaysOn => texts::model_status_always_on(language),
            Self::Checking => texts::model_status_checking(language),
            Self::Loaded => texts::model_status_loaded(language),
            Self::Missing => texts::model_status_missing(language),
        }
    }

    const fn icon(self) -> icondata::Icon {
        match self {
            Self::AlwaysOn | Self::Loaded => icondata::LuCircleCheck,
            Self::Checking => icondata::LuLoaderCircle,
            Self::Missing => icondata::LuCircleOff,
        }
    }
}

#[component]
fn StatisticalCard(editor: Editor) -> impl IntoView {
    let enabled = Signal::derive(move || editor.current().statistical_enabled);
    let threshold = Signal::derive(move || editor.current().statistical_threshold);
    view! {
        <Card>
            <ModelHead
                name=texts::statistical_model_name
                description=texts::statistical_model_desc
                status=Signal::stored(Status::AlwaysOn)
                enabled
                on_change=move |on| editor.change(|settings| settings.statistical_enabled = on)
            />
            <Threshold
                scale=Scale {
                    label: texts::threshold_confidence,
                    help: texts::threshold_help,
                    range: ClassifierSettings::THRESHOLD_RANGE,
                    step: 0.01,
                    decimals: 2,
                    default: ClassifierSettings::default().statistical_threshold,
                }
                value=threshold
                disabled=Signal::derive(move || !enabled.get())
                on_move=move |value| editor.show(|settings| settings.statistical_threshold = value)
                on_settle=move || editor.save()
            />
        </Card>
    }
}

#[component]
fn EmbeddingCard(editor: Editor) -> impl IntoView {
    let status = Signal::derive(move || match editor.shell.embedder_available.get() {
        None => Status::Checking,
        Some(true) => Status::Loaded,
        Some(false) => Status::Missing,
    });
    let available = move || status.get() == Status::Loaded;
    let enabled = Signal::derive(move || editor.current().embedding_enabled);
    let margin = Signal::derive(move || editor.current().embedding_margin);
    view! {
        <Card>
            <ModelHead
                name=texts::embedding_model_name
                description=texts::embedding_model_desc
                status
                enabled
                on_change=move |on| editor.change(|settings| settings.embedding_enabled = on)
            />
            <Threshold
                scale=Scale {
                    label: texts::threshold_margin,
                    help: texts::margin_help,
                    range: ClassifierSettings::MARGIN_RANGE,
                    step: 0.005,
                    decimals: 3,
                    default: ClassifierSettings::default().embedding_margin,
                }
                value=margin
                disabled=Signal::derive(move || !enabled.get() || !available())
                on_move=move |value| editor.show(|settings| settings.embedding_margin = value)
                on_settle=move || editor.save()
            />
        </Card>
    }
}

/// The name, the status and the switch of a model. A model that cannot run has its switch off
/// and locked, whatever the vault says.
#[component]
fn ModelHead(
    name: fn(Language) -> &'static str,
    description: fn(Language) -> &'static str,
    status: Signal<Status>,
    enabled: Signal<bool>,
    on_change: impl Fn(bool) + 'static,
) -> impl IntoView {
    let language = use_language();
    let can_run = move || matches!(status.get(), Status::AlwaysOn | Status::Loaded);
    view! {
        <div class="card-head">
            <h2>{localized(name)}</h2>
            <Switch
                label=localized(name)
                checked=Signal::derive(move || enabled.get() && can_run())
                disabled=Signal::derive(move || !can_run())
                on_change
            />
        </div>
        <p class="model-status" class:ready=can_run role="status">
            <crate::components::icon::Icon icon=Signal::derive(move || status.get().icon()) />
            {move || status.get().text(language.get())}
        </p>
        <p class="secondary">{localized(description)}</p>
        <Show when=move || status.get() == Status::Missing>
            <p class="warning-note">{localized(texts::model_missing_hint)}</p>
        </Show>
    }
}

/// What a threshold means and which values make sense.
#[derive(Clone, Copy)]
struct Scale {
    label: fn(Language) -> &'static str,
    help: fn(Language) -> &'static str,
    range: (f64, f64),
    step: f64,
    decimals: usize,
    default: f64,
}

/// A slider. `on_move` runs with every step of it, `on_settle` when it is let go.
#[component]
fn Threshold(
    scale: Scale,
    value: Signal<f64>,
    disabled: Signal<bool>,
    on_move: impl Fn(f64) + 'static,
    on_settle: impl Fn() + 'static,
) -> impl IntoView {
    let language = use_language();
    let id = format!("threshold-{}", scale.decimals);
    let help_id = format!("{id}-help");
    let written = move || format::decimal(value.get(), scale.decimals);
    let default = format::decimal(scale.default, scale.decimals);
    view! {
        <div class="threshold">
            <div class="threshold-head">
                <label for=id.clone()>{localized(scale.label)}</label>
                <output class="tabular" for=id.clone()>
                    {written}
                </output>
                <span class="secondary tabular">
                    {move || texts::default_value(language.get(), &default)}
                </span>
            </div>
            <input
                id=id
                type="range"
                min=scale.range.0
                max=scale.range.1
                step=scale.step
                disabled=disabled
                aria-valuetext=written
                aria-describedby=help_id.clone()
                prop:value=move || value.get().to_string()
                on:input=move |event| {
                    if let Ok(value) = event_target_value(&event).parse() {
                        on_move(value);
                    }
                }
                on:change=move |_| on_settle()
            />
            <p class="secondary classification-hint" id=help_id>
                {localized(scale.help)}
            </p>
        </div>
    }
}
