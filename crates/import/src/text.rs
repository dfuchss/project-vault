//! Text helpers with their own whitespace rules. The content hashes stored in vaults since the first
//! app version depend on them, so they must not drift to Rust's notion of whitespace.

/// Unlike [`char::is_whitespace`] this includes the separators U+001C to U+001F and excludes
/// U+0085.
pub(crate) fn is_whitespace(character: char) -> bool {
    match character {
        '\u{85}' => false,
        '\u{1c}'..='\u{1f}' => true,
        _ => character.is_whitespace(),
    }
}

pub(crate) fn trim(text: &str) -> &str {
    text.trim_matches(is_whitespace)
}

pub(crate) fn is_blank(text: &str) -> bool {
    text.chars().all(is_whitespace)
}

/// The trimmed text, or `None` if nothing is left.
pub(crate) fn non_blank(text: &str) -> Option<String> {
    let trimmed = trim(text);
    (!trimmed.is_empty()).then(|| trimmed.to_owned())
}

/// Joins the parts that are not blank.
pub(crate) fn join_non_blank<'a>(
    parts: impl IntoIterator<Item = &'a str>,
    separator: &str,
) -> String {
    let parts: Vec<&str> = parts.into_iter().filter(|part| !is_blank(part)).collect();
    parts.join(separator)
}
