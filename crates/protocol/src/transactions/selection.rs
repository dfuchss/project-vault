use std::collections::BTreeSet;

/// The rows picked for a bulk action.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Selection {
    ids: BTreeSet<String>,
    /// The row clicked last, where a range starts.
    anchor: Option<String>,
}

impl Selection {
    /// A click on the checkbox of `target` toggles it. With shift (`extend`) it adds every row
    /// between the last clicked one and this one, in the order of the list. If the last clicked
    /// one is not in the list, only `target` is added.
    pub fn click(&mut self, listed_ids: &[&str], target: &str, extend: bool) {
        if extend {
            let position = |id: &str| listed_ids.iter().position(|listed| *listed == id);
            let anchor = self.anchor.as_deref().and_then(position);
            if let (Some(from), Some(to)) = (anchor, position(target)) {
                self.add(&listed_ids[from.min(to)..=from.max(to)]);
            } else {
                self.add(&[target]);
            }
        } else if !self.ids.remove(target) {
            self.add(&[target]);
        }
        self.anchor = Some(target.to_owned());
    }

    pub fn add(&mut self, ids: &[&str]) {
        self.ids.extend(ids.iter().map(|&id| id.to_owned()));
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn contains(&self, id: &str) -> bool {
        self.ids.contains(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LISTED: &[&str] = &["1", "2", "3", "4", "5"];

    /// The rows selected after clicks, each with or without shift.
    fn after(clicks: &[(&str, bool)]) -> String {
        let mut selection = Selection::default();
        for (target, extend) in clicks {
            selection.click(LISTED, target, *extend);
        }
        selection.ids.into_iter().collect()
    }

    #[test]
    fn a_click_toggles_one_row() {
        assert_eq!(after(&[("2", false)]), "2");
        assert_eq!(after(&[("2", false), ("2", false)]), "");
    }

    #[test]
    fn a_shift_click_adds_the_range_in_both_directions() {
        assert_eq!(after(&[("2", false), ("4", true)]), "234");
        assert_eq!(after(&[("4", false), ("2", true)]), "234");
        assert_eq!(after(&[("1", false), ("4", false), ("5", true)]), "145");
    }

    #[test]
    fn a_shift_click_without_a_start_selects_one_row() {
        assert_eq!(after(&[("3", true)]), "3");
        assert_eq!(after(&[("hidden", false), ("3", true)]), "3hidden");
    }

    #[test]
    fn clearing_forgets_the_start_too() {
        let mut selection = Selection::default();
        selection.click(LISTED, "1", false);
        selection.clear();
        selection.click(LISTED, "3", true);
        assert!(selection.contains("3") && !selection.contains("2"));
    }
}
