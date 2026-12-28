//! The control room of the automatic categorization: rules, models, explanations, re-runs and
//! categories.

mod actions;
mod categories;
mod category_form;
mod explain;
mod explain_step;
mod explanation;
mod explanation_models;
mod labels;
mod load;
mod models;
mod rule_dialog;
mod rule_filter;
mod rule_table;
mod rules;

pub(crate) use actions::Rerun;
pub(crate) use categories::ManageCategories;

use self::actions::ActionsTab;
use self::categories::CategoryManager;
use self::explain::{ExplainState, ExplainTab};
use self::models::ModelsTab;
use self::rules::{RulesState, RulesTab};
use crate::components::card::Card;
use crate::components::segmented::Segmented;
use crate::i18n::classification as texts;
use crate::state::localized;
use leptos::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Rules,
    Models,
    Explain,
    Actions,
    Categories,
}

#[component]
pub(crate) fn ClassificationScreen() -> impl IntoView {
    let tab = RwSignal::new(Tab::Rules);
    // Kept above the tabs, so that a look at another one costs neither data nor input.
    provide_context(RulesState::new());
    provide_context(ExplainState::new());
    let tabs = vec![
        (Tab::Rules, localized(texts::tab_rules).into()),
        (Tab::Models, localized(texts::tab_models).into()),
        (Tab::Explain, localized(texts::tab_explain).into()),
        (Tab::Actions, localized(texts::tab_actions).into()),
        (Tab::Categories, localized(texts::tab_categories).into()),
    ];
    view! {
        <div class="classification">
            <header class="classification-head">
                <h1>{localized(texts::classification)}</h1>
                <p class="secondary">{localized(texts::classification_subtitle)}</p>
                <Segmented label=localized(texts::classification) options=tabs value=tab />
            </header>
            <div class="classification-body">
                {move || match tab.get() {
                    Tab::Rules => view! { <RulesTab /> }.into_any(),
                    Tab::Models => view! { <ModelsTab /> }.into_any(),
                    Tab::Explain => view! { <ExplainTab /> }.into_any(),
                    Tab::Actions => view! { <ActionsTab /> }.into_any(),
                    Tab::Categories => {
                        view! {
                            <div class="classification-scroll">
                                <Card>
                                    <CategoryManager />
                                </Card>
                            </div>
                        }
                            .into_any()
                    }
                }}
            </div>
        </div>
    }
}
