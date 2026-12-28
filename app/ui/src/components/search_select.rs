//! A select pill for long lists: its values come in groups and are found by typing. The focus
//! stays in the search field; the arrow keys move the highlight, Enter picks, Escape and Tab close.

use super::chip::Dot;
use super::icon::Icon;
use super::menu::{OpenMenu, close_on_moving_on, place};
use super::select::{Choice, Pill};
use super::unique_id;
use crate::i18n::{shell, use_language};
use leptos::html;
use leptos::prelude::*;
use leptos::text_prop::TextProp;
use web_sys::{KeyboardEvent, ScrollIntoViewOptions, ScrollLogicalPosition};

/// Values under a common heading.
#[derive(Debug, Clone, PartialEq)]
pub struct ChoiceGroup<T> {
    pub label: String,
    pub choices: Vec<Choice<T>>,
}

/// The last entry of the popup, which opens something else, such as "Manage categories…".
#[derive(Clone)]
pub struct ExtraEntry {
    pub label: TextProp,
    pub run: Callback<()>,
}

/// Like [`SelectPill`](super::select::SelectPill). `open` can be set from outside; `note` explains
/// the list above the values.
#[component]
pub fn SearchSelect<T>(
    open: RwSignal<bool>,
    #[prop(into)] label: TextProp,
    #[prop(into)] groups: Signal<Vec<ChoiceGroup<T>>>,
    #[prop(into)] value: Signal<Option<T>>,
    #[prop(into)] on_select: Callback<T>,
    #[prop(into)] placeholder: TextProp,
    #[prop(into, optional)] active: Signal<bool>,
    #[prop(optional)] bare: bool,
    #[prop(into, optional)] note: Signal<Option<String>>,
    #[prop(optional)] extra: Option<ExtraEntry>,
) -> impl IntoView
where
    T: Clone + PartialEq + Send + Sync + 'static,
{
    let button = NodeRef::<html::Button>::new();
    let current = Memo::new(move |_| {
        let value = value.get()?;
        groups.with(|groups| {
            all_choices(groups)
                .find(|choice| choice.value == value)
                .cloned()
        })
    });
    let text = move || {
        let label = current.with(|current| Some(current.as_ref()?.label.clone()));
        label.unwrap_or_else(|| placeholder.get().to_string())
    };
    let color = move || current.with(|current| current.as_ref()?.color.clone());
    let popup_label = StoredValue::new(label.clone());
    let extra = StoredValue::new(extra);
    view! {
        <Pill
            open
            button
            popup="listbox"
            label
            bare
            active
            text=Signal::derive(text)
            color=Signal::derive(color)
        />
        <Show when=move || open.get()>
            <Popup
                menu=OpenMenu { open, button }
                label=popup_label.get_value()
                groups
                value
                on_select
                note
                extra=extra.get_value()
            />
        </Show>
    }
}

fn all_choices<T>(groups: &[ChoiceGroup<T>]) -> impl Iterator<Item = &Choice<T>> {
    groups.iter().flat_map(|group| &group.choices)
}

/// The groups with the choices that contain `typed`, without the empty ones.
fn matching<T: Clone>(groups: &[ChoiceGroup<T>], typed: &str) -> Vec<ChoiceGroup<T>> {
    let needle = typed.trim().to_lowercase();
    let found = |choice: &&Choice<T>| choice.label.to_lowercase().contains(&needle);
    groups
        .iter()
        .map(|group| ChoiceGroup {
            label: group.label.clone(),
            choices: group.choices.iter().filter(found).cloned().collect(),
        })
        .filter(|group| !group.choices.is_empty())
        .collect()
}

/// Where an arrow key leads from the highlighted entry among `count`, around the ends.
fn step(key: &str, highlighted: Option<usize>, count: usize) -> Option<usize> {
    let last = count.checked_sub(1)?;
    Some(match (key, highlighted) {
        ("ArrowDown", Some(index)) if index < last => index + 1,
        ("ArrowUp", Some(index)) if index > 0 => index - 1,
        ("ArrowUp", _) => last,
        _ => 0,
    })
}

/// The entries by their index: the shown values in order, then the extra entry.
#[derive(Clone, Copy)]
struct Entries {
    /// The start of the ids of the entries.
    list_id: StoredValue<String>,
    /// The number of shown values.
    values: Signal<usize>,
    highlighted: RwSignal<Option<usize>>,
    pick: Callback<usize>,
}

impl Entries {
    fn id(self, index: usize) -> String {
        self.list_id.with_value(|list| format!("{list}-{index}"))
    }

    /// Handles a key in the search field. None reaches the page behind the popup.
    fn handle_key(self, event: &KeyboardEvent, menu: OpenMenu, has_extra: bool) {
        event.stop_propagation();
        match event.key().as_str() {
            "Escape" | "Tab" => menu.close(),
            "Enter" => {
                if let Some(index) = self.highlighted.get_untracked() {
                    self.pick.run(index);
                }
            }
            key @ ("ArrowDown" | "ArrowUp") => {
                let count = self.values.get_untracked() + usize::from(has_extra);
                self.highlighted
                    .update(|index| *index = step(key, *index, count));
            }
            _ => return,
        }
        event.prevent_default();
    }
}

#[component]
fn Popup<T>(
    menu: OpenMenu,
    label: TextProp,
    groups: Signal<Vec<ChoiceGroup<T>>>,
    value: Signal<Option<T>>,
    on_select: Callback<T>,
    note: Signal<Option<String>>,
    extra: Option<ExtraEntry>,
) -> impl IntoView
where
    T: Clone + PartialEq + Send + Sync + 'static,
{
    let language = use_language();
    let panel = NodeRef::<html::Div>::new();
    let typed = RwSignal::new(String::new());
    let shown =
        Memo::new(move |_| groups.with(|groups| typed.with(|typed| matching(groups, typed))));
    let values = Signal::derive(move || shown.with(|groups| all_choices(groups).count()));
    let current = shown.with_untracked(|groups| {
        let value = value.get_untracked()?;
        all_choices(groups).position(|choice| choice.value == value)
    });
    let first = move || (values.get_untracked() > 0).then_some(0);
    let run_extra = extra.as_ref().map(|extra| extra.run);
    let pick = move |index: usize| {
        let chosen =
            shown.with_untracked(|groups| Some(all_choices(groups).nth(index)?.value.clone()));
        // First, so that a dialog opened by the choice gives the focus back to the button.
        menu.close();
        match (chosen, run_extra) {
            (Some(value), _) => on_select.run(value),
            (None, Some(run)) => run.run(()),
            (None, None) => {}
        }
    };
    let entries = Entries {
        list_id: StoredValue::new(unique_id("options")),
        values,
        highlighted: RwSignal::new(current.or_else(first)),
        pick: Callback::new(pick),
    };
    let on_type = move |text| {
        typed.set(text);
        entries.highlighted.set(first());
    };
    stay_in_place(menu, panel, typed);
    let label = StoredValue::new(label);
    let has_extra = extra.is_some();
    view! {
        <div class="menu search-menu" node_ref=panel>
            <SearchInput label=label.get_value() entries menu has_extra typed on_type />
            {move || note.get().map(|note| view! { <p class="search-menu-note">{note}</p> })}
            <div
                class="search-menu-list"
                role="listbox"
                id=entries.list_id.get_value()
                aria-label=move || label.get_value().get().to_string()
            >
                {move || shown.with(|groups| option_groups(groups, value, entries))}
                <Show when=move || values.get() == 0>
                    <p class="search-menu-note">{move || shell::nothing_found(language.get())}</p>
                </Show>
                {extra.map(|extra| view! { <ExtraOption label=extra.label entries /> })}
            </div>
        </div>
    }
}

/// Opens the popup at its button, and keeps it there when the search makes it shorter.
fn stay_in_place(menu: OpenMenu, panel: NodeRef<html::Div>, typed: RwSignal<String>) {
    Effect::new(move |_| {
        typed.track();
        if let (Some(panel), Some(button)) = (panel.get(), menu.button.get_untracked()) {
            place(&panel, &button);
        }
    });
    close_on_moving_on(menu, panel);
}

#[component]
fn SearchInput(
    label: TextProp,
    entries: Entries,
    menu: OpenMenu,
    has_extra: bool,
    typed: RwSignal<String>,
    on_type: impl Fn(String) + 'static,
) -> impl IntoView {
    let language = use_language();
    let input = NodeRef::<html::Input>::new();
    Effect::new(move |_| {
        if let Some(input) = input.get() {
            let _ = input.focus();
        }
    });
    view! {
        <input
            type="text"
            class="search-menu-input"
            role="combobox"
            autocomplete="off"
            aria-expanded="true"
            aria-autocomplete="list"
            aria-controls=entries.list_id.get_value()
            aria-activedescendant=move || entries.highlighted.get().map(|index| entries.id(index))
            aria-label=move || label.get().to_string()
            placeholder=move || shell::type_to_search(language.get())
            node_ref=input
            prop:value=typed
            on:input=move |event| on_type(event_target_value(&event))
            on:keydown=move |event| entries.handle_key(&event, menu, has_extra)
        />
    }
}

fn option_groups<T>(
    groups: &[ChoiceGroup<T>],
    value: Signal<Option<T>>,
    entries: Entries,
) -> impl IntoView + use<T>
where
    T: Clone + PartialEq + Send + Sync + 'static,
{
    let mut next = 0;
    let mut options_of = |group: &ChoiceGroup<T>| {
        let first = next;
        next += group.choices.len();
        let choices = group.choices.iter().cloned().zip(first..);
        choices
            .map(|(choice, index)| {
                let own = choice.value;
                let checked = value.with_untracked(|value| value.as_ref() == Some(&own));
                view! {
                    <OptionEntry index entries checked>
                        {choice.color.map(|color| view! { <Dot color /> })}
                        <span class="ellipsis">{choice.label}</span>
                    </OptionEntry>
                }
            })
            .collect_view()
    };
    groups
        .iter()
        .map(|group| {
            view! {
                <div role="group" aria-label=group.label.clone()>
                    <div class="menu-heading" aria-hidden="true">
                        {group.label.clone()}
                    </div>
                    {options_of(group)}
                </div>
            }
        })
        .collect_view()
}

#[component]
fn ExtraOption(label: TextProp, entries: Entries) -> impl IntoView {
    let label = StoredValue::new(label);
    view! {
        <div class="menu-divider" aria-hidden="true" />
        // Its index depends on how many values are shown.
        {move || {
            view! {
                <OptionEntry index=entries.values.get() entries checked=false>
                    <span class="ellipsis">{move || label.get_value().get().to_string()}</span>
                </OptionEntry>
            }
        }}
    }
}

#[component]
fn OptionEntry(
    index: usize,
    entries: Entries,
    /// Whether this is the current value.
    checked: bool,
    children: Children,
) -> impl IntoView {
    let option = NodeRef::<html::Div>::new();
    let is_highlighted = Memo::new(move |_| entries.highlighted.get() == Some(index));
    Effect::new(move |_| {
        if let (true, Some(option)) = (is_highlighted.get(), option.get()) {
            let nearest = ScrollIntoViewOptions::new();
            nearest.set_block(ScrollLogicalPosition::Nearest);
            option.scroll_into_view_with_scroll_into_view_options(&nearest);
        }
    });
    view! {
        <div
            class="menu-item"
            class:highlighted=is_highlighted
            role="option"
            id=entries.id(index)
            aria-selected=checked.to_string()
            node_ref=option
            // Keeps the focus in the search field.
            on:mousedown=|event| event.prevent_default()
            on:click=move |_| entries.pick.run(index)
        >
            {children()}
            {checked.then(|| view! { <Icon icon=icondata::LuCheck /> })}
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn groups() -> Vec<ChoiceGroup<usize>> {
        let group = |label: &str, names: &[&str]| ChoiceGroup {
            label: label.to_owned(),
            choices: names
                .iter()
                .map(|name| Choice::new(name.len(), *name))
                .collect(),
        };
        vec![
            group("Ausgaben", &["Lebensmittel", "Mobilität"]),
            group("Umbuchungen", &["Umbuchung & Sparen"]),
        ]
    }

    #[test]
    fn typing_narrows_the_groups_and_drops_empty_ones() {
        let found = |typed| {
            let groups = matching(&groups(), typed);
            let labels = all_choices(&groups).map(|choice| choice.label.clone());
            (groups.len(), labels.collect::<Vec<_>>().join(", "))
        };
        assert_eq!(found(" MOBILITÄT "), (1, "Mobilität".to_owned()));
        assert_eq!(found("sparen"), (1, "Umbuchung & Sparen".to_owned()));
        assert_eq!(found("").0, 2);
        assert_eq!(found("x"), (0, String::new()));
    }

    #[test]
    fn the_highlight_wraps_around_the_ends() {
        assert_eq!(step("ArrowDown", Some(0), 3), Some(1));
        assert_eq!(step("ArrowDown", Some(2), 3), Some(0));
        assert_eq!(step("ArrowDown", None, 3), Some(0));
        assert_eq!(step("ArrowUp", Some(0), 3), Some(2));
        assert_eq!(step("ArrowUp", None, 0), None);
    }
}
