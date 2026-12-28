//! The merchant identity. Vaults store it as the key of the user's overrides, so it is frozen
//! as app versions up to 0.5 computed it: their notion of whitespace and Unicode 15 upper-casing.

/// The first run of at least three ASCII letters or digits, upper-cased: a fairly stable identity
/// for the spellings of one merchant. Without such a run it is the whole text, trimmed. Umlauts
/// are not folded, they separate runs.
pub fn merchant_key(counterparty: &str) -> String {
    let token = counterparty
        .split(|character: char| !character.is_ascii_alphanumeric())
        .find(|token| token.len() >= 3);
    match token {
        Some(token) => token.to_ascii_uppercase(),
        None => uppercase(counterparty.trim_matches(is_whitespace)),
    }
}

pub(crate) fn is_blank(text: &str) -> bool {
    text.chars().all(is_whitespace)
}

/// The whitespace of the stored keys: unlike [`char::is_whitespace`] it includes the separators
/// U+001C to U+001F and excludes U+0085.
fn is_whitespace(character: char) -> bool {
    match character {
        '\u{85}' => false,
        '\u{1c}'..='\u{1f}' => true,
        _ => character.is_whitespace(),
    }
}

fn uppercase(text: &str) -> String {
    let mut upper = String::with_capacity(text.len());
    for character in text.chars() {
        if has_newer_uppercase(character) {
            upper.push(character);
        } else {
            upper.extend(character.to_uppercase());
        }
    }
    upper
}

/// Letters that got their upper-case form only after Unicode 15 (as of Unicode 18). The golden test
/// compares every character, so it reports the ones a later Rust release adds.
fn has_newer_uppercase(character: char) -> bool {
    matches!(
        character,
        '\u{19b}' | '\u{264}' | '\u{277}' | '\u{27c}' | '\u{1c8a}' | '\u{a7cd}' | '\u{a7cf}' | '\u{a7d3}' | '\u{a7d5}' | '\u{a7db}' | '\u{ab4b}' | '\u{ab4c}' | '\u{10d70}'..='\u{10d85}' | '\u{16ebb}'..='\u{16ed3}' | '\u{1df41}' | '\u{1df49}' | '\u{1df4b}' | '\u{1df4e}' | '\u{1df52}' | '\u{1df69}' | '\u{1df6b}' | '\u{1df6d}' | '\u{1df6f}' | '\u{1df73}' | '\u{1df75}' | '\u{1df77}' | '\u{1df79}' | '\u{1df7b}' | '\u{1df7d}' | '\u{1df7f}' | '\u{1df95}'
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_key_is_the_first_long_token() {
        assert_eq!(merchant_key("Spotify/Stockholm/../SE"), "SPOTIFY");
        assert_eq!(merchant_key("H+M 1234"), "1234");
        assert_eq!(merchant_key("Bäckerei"), "CKEREI");
    }

    #[test]
    fn a_text_without_a_long_token_is_its_own_key() {
        assert_eq!(merchant_key(" h & m "), "H & M");
        assert_eq!(merchant_key("Öß"), "ÖSS");
        assert_eq!(merchant_key("\u{1c} \u{a0}"), "");
    }
}
