//! Glyph names of single-byte codes, and the texts of glyph names.

use std::{collections::HashMap, sync::LazyLock};

use lopdf::{Dictionary, Document, Object};

use super::super::objects;

/// The Adobe Glyph List and `PDFBox`'s additions to it.
static GLYPH_LIST: LazyLock<HashMap<&str, String>> = LazyLock::new(|| {
    [
        include_str!("../../../data/glyphlist.txt"),
        include_str!("../../../data/glyphlist_additional.txt"),
    ]
    .into_iter()
    .flat_map(str::lines)
    .filter(|line| !line.starts_with('#'))
    .filter_map(|line| {
        let (name, codes) = line.split_once(';')?;
        let text = codes
            .split(' ')
            .filter_map(|code| char::from_u32(u32::from_str_radix(code, 16).ok()?))
            .collect();
        Some((name, text))
    })
    .collect()
});

static ENCODINGS: &str = include_str!("../../../data/encodings.txt");

/// The encodings a PDF can refer to by name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum BaseEncoding {
    Standard,
    WinAnsi,
    MacRoman,
}

impl BaseEncoding {
    pub(super) fn from_name(name: &str) -> Option<Self> {
        match name {
            "StandardEncoding" => Some(Self::Standard),
            "WinAnsiEncoding" => Some(Self::WinAnsi),
            "MacRomanEncoding" => Some(Self::MacRoman),
            _ => None,
        }
    }
}

/// The glyph names of the codes 0 to 255.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Encoding(Vec<Option<String>>);

impl From<BaseEncoding> for Encoding {
    fn from(base: BaseEncoding) -> Self {
        let mut names = vec![None; 256];
        for line in ENCODINGS.lines().filter(|line| !line.starts_with('#')) {
            let mut fields = line.split(' ');
            let code = fields.next().and_then(|code| code.parse::<usize>().ok());
            let name = fields.nth(base as usize).filter(|&name| name != "-");
            if let Some(slot) = code.and_then(|code| names.get_mut(code)) {
                *slot = name.map(str::to_owned);
            }
        }
        Self(names)
    }
}

impl Encoding {
    pub(super) fn from_names(name_of: impl Fn(u8) -> Option<String>) -> Self {
        Self((0..=u8::MAX).map(name_of).collect())
    }

    /// Applies the `Differences` of an encoding dictionary: numbers set the code of the names
    /// that follow.
    pub(super) fn apply_differences(&mut self, document: &Document, encoding: &Dictionary) {
        let differences = objects::array(document, encoding, "Differences").unwrap_or_default();
        let mut code = 0;
        for difference in differences {
            match document.dereference(difference) {
                Ok((_, Object::Name(name))) => {
                    if let Some(slot) = self.0.get_mut(code) {
                        *slot = Some(String::from_utf8_lossy(name).into_owned());
                    }
                    code += 1;
                }
                Ok((_, number)) => {
                    code = number
                        .as_i64()
                        .ok()
                        .and_then(|number| usize::try_from(number).ok())
                        .unwrap_or(code);
                }
                Err(_) => {}
            }
        }
    }

    pub(super) fn name(&self, code: u32) -> Option<&str> {
        self.0.get(usize::try_from(code).ok()?)?.as_deref()
    }

    pub(super) fn code(&self, name: &str) -> Option<u32> {
        let position = self
            .0
            .iter()
            .position(|candidate| candidate.as_deref() == Some(name));
        position.and_then(|code| u32::try_from(code).ok())
    }
}

/// The text of a glyph name: from the glyph list, else of the form `uniXXXX` or `uXXXX`. A
/// suffix (`a.alt`) does not count.
pub(super) fn text_of_name(name: &str) -> Option<String> {
    if let Some(text) = GLYPH_LIST.get(name) {
        return Some(text.clone());
    }
    match name.split_once('.') {
        Some(("", _)) => return None,
        Some((base, _)) => return text_of_name(base),
        None => {}
    }
    let digits = name
        .strip_prefix("uni")
        .or_else(|| name.strip_prefix('u'))
        .filter(|digits| digits.len() == 4)?;
    char::from_u32(u32::from_str_radix(digits, 16).ok()?).map(String::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_map_to_texts() {
        assert_eq!(text_of_name("Adieresis").as_deref(), Some("Ä"));
        assert_eq!(text_of_name("a.alt").as_deref(), Some("a"));
        assert_eq!(text_of_name("uni20AC").as_deref(), Some("€"));
        assert_eq!(text_of_name("u00DF").as_deref(), Some("ß"));
        assert_eq!(text_of_name(".notdef"), None);
        assert_eq!(text_of_name("g23"), None);
    }

    #[test]
    fn encodings_differ_outside_of_ascii() {
        let win_ansi = Encoding::from(BaseEncoding::WinAnsi);
        assert_eq!(win_ansi.name(0xfc), Some("udieresis"));
        assert_eq!(win_ansi.name(0x80), Some("Euro"));
        assert_eq!(win_ansi.code("space"), Some(32));
        let mac_roman = Encoding::from(BaseEncoding::MacRoman);
        assert_eq!(mac_roman.name(0x9f), Some("udieresis"));
        assert_eq!(Encoding::from(BaseEncoding::Standard).name(0xfc), None);
    }
}
