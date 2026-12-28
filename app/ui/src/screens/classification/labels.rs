//! Categories by their id, as the overview knows them.

use crate::components::chip::{Chip, Dot};
use crate::components::select::Choice;
use crate::i18n::{classification as texts, use_language};
use crate::vault_data::VaultData;
use leptos::prelude::*;
use vault_protocol::CategoryView;

/// The dot of a category without a colour of its own.
const NO_COLOR: &str = "var(--text-secondary)";

pub(super) fn color_of(category: &CategoryView) -> String {
    category.color.clone().unwrap_or_else(|| NO_COLOR.into())
}

fn find(id: String) -> Memo<Option<CategoryView>> {
    let data = expect_context::<VaultData>();
    Memo::new(move |_| {
        data.overview
            .with(|overview| overview.as_ref()?.category(&id).cloned())
    })
}

/// Its name, or that nobody knows it any more.
pub(super) fn category_name(data: VaultData, id: &str) -> Option<String> {
    data.overview
        .with(|overview| Some(overview.as_ref()?.category(id)?.name.clone()))
}

/// The chip of a category.
#[component]
pub(super) fn CategoryTag(id: String) -> impl IntoView {
    let language = use_language();
    let category = find(id);
    move || match category.get() {
        Some(category) => {
            view! { <Chip color=color_of(&category)>{category.name}</Chip> }.into_any()
        }
        None => view! {
            <span class="unknown-category">{texts::unknown_category(language.get())}</span>
        }
        .into_any(),
    }
}

/// The name of a category with its dot, for tables.
#[component]
pub(super) fn CategoryName(id: String) -> impl IntoView {
    let language = use_language();
    let category = find(id);
    move || {
        let (color, name) = match category.get() {
            Some(category) => (color_of(&category), category.name),
            None => (
                NO_COLOR.to_owned(),
                texts::unknown_category(language.get()).to_owned(),
            ),
        };
        view! {
            <span class="category-name">
                <Dot color />
                <span class="ellipsis">{name}</span>
            </span>
        }
    }
}

/// The enabled categories to choose from, and the one with the id `keep` in any case.
pub(super) fn category_choices(data: VaultData, keep: Option<&str>) -> Vec<Choice<String>> {
    data.overview.with(|overview| {
        overview
            .iter()
            .flat_map(|overview| &overview.categories)
            .filter(|category| category.enabled || Some(category.id.as_str()) == keep)
            .map(|category| {
                Choice::new(category.id.clone(), category.name.clone())
                    .with_color(color_of(category))
            })
            .collect()
    })
}
