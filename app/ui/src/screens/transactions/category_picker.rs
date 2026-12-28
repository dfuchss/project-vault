//! Choosing a category for one or several transactions.

use super::state::ListState;
use crate::components::search_select::{ChoiceGroup, ExtraEntry, SearchSelect};
use crate::components::select::Choice;
use crate::i18n::{Language, account_detail, dialogs, transactions, use_language};
use crate::state::localized;
use crate::vault_data::VaultData;
use leptos::prelude::*;
use leptos::text_prop::TextProp;
use vault_protocol::{CategoryKind, CategoryView, assignable_categories, is_mixed_sign};

/// Offers the categories that fit the sign of every amount, by their kind.
#[component]
pub(super) fn CategoryPicker(
    #[prop(into)] amounts_cents: Signal<Vec<i64>>,
    #[prop(into)] value: Signal<Option<String>>,
    open: RwSignal<bool>,
    #[prop(into)] label: TextProp,
    #[prop(into)] placeholder: TextProp,
    #[prop(optional)] bare: bool,
    #[prop(into)] active: Signal<bool>,
    #[prop(into)] on_select: Callback<String>,
) -> impl IntoView {
    let data = expect_context::<VaultData>();
    let manager_open = expect_context::<ListState>().manager_open;
    let language = use_language();
    let groups = Signal::derive(move || {
        let language = language.get();
        data.overview.with(|overview| {
            let categories = overview
                .as_ref()
                .map(|overview| overview.categories.as_slice());
            amounts_cents
                .with(|amounts| groups_for(language, categories.unwrap_or_default(), amounts))
        })
    });
    // A short list is explained, not left to wonder about.
    let note = Signal::derive(move || {
        let note = if groups.with(Vec::is_empty) {
            transactions::no_common_category
        } else if amounts_cents.with(|amounts| is_mixed_sign(amounts)) {
            transactions::mixed_sign_note
        } else {
            return None;
        };
        Some(note(language.get()).to_owned())
    });
    let manage = ExtraEntry {
        label: localized(account_detail::manage_categories_menu).into(),
        run: Callback::new(move |()| manager_open.set(true)),
    };
    view! {
        <SearchSelect open label groups value on_select placeholder active bare note extra=manage />
    }
}

fn groups_for(
    language: Language,
    categories: &[CategoryView],
    amounts_cents: &[i64],
) -> Vec<ChoiceGroup<String>> {
    let assignable = assignable_categories(categories, amounts_cents);
    CategoryKind::ALL
        .iter()
        .map(|&kind| ChoiceGroup {
            label: dialogs::kind_label(language, kind).to_owned(),
            choices: assignable
                .iter()
                .filter(|category| category.kind == kind)
                .map(|category| Choice {
                    value: category.id.clone(),
                    label: category.name.clone(),
                    color: category.color.clone(),
                })
                .collect(),
        })
        .filter(|group| !group.choices.is_empty())
        .collect()
}
