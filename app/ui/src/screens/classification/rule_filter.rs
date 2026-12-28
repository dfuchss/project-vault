//! Which rules the list shows.

use vault_protocol::{RuleSource, RuleView};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct RuleFilter {
    /// Searched in the keyword and in the names of the category and the source.
    pub search: String,
    pub category_id: Option<String>,
    pub source: Option<RuleSource>,
}

impl RuleFilter {
    /// The matching rules in their order. `names` gives the category and the source of a rule as
    /// the user reads them.
    pub(super) fn apply(
        &self,
        rules: &[RuleView],
        names: impl Fn(&RuleView) -> [String; 2],
    ) -> Vec<RuleView> {
        let needle = self.search.trim().to_lowercase();
        let is_found = |rule: &RuleView| {
            needle.is_empty()
                || rule.keyword.to_lowercase().contains(&needle)
                || names(rule)
                    .iter()
                    .any(|name| name.to_lowercase().contains(&needle))
        };
        rules
            .iter()
            .filter(|rule| {
                self.category_id
                    .as_ref()
                    .is_none_or(|id| *id == rule.category_id)
                    && self.source.is_none_or(|source| source == rule.source)
                    && is_found(rule)
            })
            .cloned()
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(keyword: &str, category_id: &str, source: RuleSource) -> RuleView {
        RuleView {
            id: keyword.to_owned(),
            keyword: keyword.to_owned(),
            category_id: category_id.to_owned(),
            priority: 0,
            source,
            match_count: None,
        }
    }

    fn shown(filter: &RuleFilter) -> Vec<String> {
        let rules = [
            rule("REWE", "groceries", RuleSource::Seed),
            rule("BÄCKEREI", "groceries", RuleSource::User),
            rule("KINO", "events", RuleSource::Seed),
        ];
        let names = |rule: &RuleView| {
            let category = match rule.category_id.as_str() {
                "groceries" => "Lebensmittel",
                _ => "Events & Kultur",
            };
            [category.to_owned(), format!("{:?}", rule.source)]
        };
        let found = filter.apply(&rules, names);
        found.into_iter().map(|rule| rule.keyword).collect()
    }

    fn searched(search: &str) -> Vec<String> {
        shown(&RuleFilter {
            search: search.to_owned(),
            ..RuleFilter::default()
        })
    }

    #[test]
    fn the_search_covers_keyword_category_and_source() {
        assert_eq!(searched(" bäck "), ["BÄCKEREI"]);
        assert_eq!(searched("lebens"), ["REWE", "BÄCKEREI"]);
        assert_eq!(searched("seed"), ["REWE", "KINO"]);
        assert_eq!(searched("").len(), 3);
        assert_eq!(searched("nichts"), Vec::<String>::new());
    }

    #[test]
    fn the_filters_narrow_each_other_down() {
        let filter = RuleFilter {
            search: String::new(),
            category_id: Some("groceries".to_owned()),
            source: Some(RuleSource::Seed),
        };
        assert_eq!(shown(&filter), ["REWE"]);
    }
}
