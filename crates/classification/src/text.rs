//! Text folding shared by the rules and the statistical model, so that both read text identically.

use unicode_normalization::UnicodeNormalization;
use unicode_properties::{GeneralCategory, GeneralCategoryGroup, UnicodeGeneralCategory};

/// Expands German umlauts (ä→ae, ß→ss), strips the remaining accents (é→e) and upper-cases, so that
/// `DÖNER` and `DOENER` are the same word. Only precomposed umlauts are expanded: an `o` followed by
/// a combining diaeresis folds to `O`.
pub fn fold(text: &str) -> String {
    let mut expanded = String::with_capacity(text.len() + 8);
    for character in text.chars() {
        match character {
            'ä' => expanded.push_str("ae"),
            'ö' => expanded.push_str("oe"),
            'ü' => expanded.push_str("ue"),
            'Ä' => expanded.push_str("Ae"),
            'Ö' => expanded.push_str("Oe"),
            'Ü' => expanded.push_str("Ue"),
            'ß' => expanded.push_str("ss"),
            other => expanded.push(other),
        }
    }
    let without_marks: String = expanded
        .nfd()
        .filter(|character| character.general_category_group() != GeneralCategoryGroup::Mark)
        .collect();
    without_marks.to_uppercase()
}

/// Whether a character is a letter to the word-boundary rule. Unlike [`char::is_alphabetic`] this
/// leaves out letter-like numbers such as `Ⅳ`. Characters outside the basic plane never count: the
/// rule was tuned on UTF-16 text, where they are surrogates.
pub(crate) fn is_letter(character: char) -> bool {
    character <= '\u{FFFF}' && character.general_category_group() == GeneralCategoryGroup::Letter
}

/// Whether a character is a decimal digit. Unlike [`char::is_numeric`] this leaves out `²` and `½`.
pub(crate) fn is_digit(character: char) -> bool {
    character <= '\u{FFFF}' && character.general_category() == GeneralCategory::DecimalNumber
}

pub(crate) fn is_letter_or_digit(character: char) -> bool {
    is_letter(character) || is_digit(character)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folds_umlauts_accents_and_case() {
        assert_eq!(fold("Döner Café Straße"), "DOENER CAFE STRASSE");
        assert_eq!(fold("Do\u{308}ner"), "DONER");
    }

    #[test]
    fn superscripts_and_roman_numerals_are_neither_letter_nor_digit() {
        assert!(!is_letter_or_digit('²'));
        assert!(!is_letter_or_digit('Ⅳ'));
        assert!(is_digit('٣'));
        assert!(is_letter('三'));
    }
}
