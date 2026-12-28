//! What text extraction needs of a font: codes to text and widths, and the width of a space.

mod character_map;
mod composite;
mod descriptor;
mod encoding;
mod program;
mod simple;
mod standard;

use std::rc::Rc;

use lopdf::{Dictionary, Document};

use super::objects;
use character_map::CharacterMap;
use composite::CompositeFont;
use simple::SimpleFont;

pub(super) struct Font {
    codes: Codes,
    /// Glyph height in text space: half the bounding box or less, as `PDFBox` estimates it.
    pub(super) height: f32,
    /// Width of a space in text space. An estimate if the font has none, but never zero.
    pub(super) space_width: f32,
}

enum Codes {
    Simple(SimpleFont),
    Composite(Box<CompositeFont>),
}

/// The widths to try, best first, to find out how wide a space is.
struct SpaceWidth {
    width: f32,
    average: f32,
    /// Glyph space to text space.
    scale: f32,
}

impl SpaceWidth {
    fn in_text_space(&self) -> f32 {
        let width = if self.width > 0.0 {
            self.width * self.scale
        } else {
            // PDFBox takes the average for the space, unless it is unknown too.
            self.average * self.scale
        };
        if width == 0.0 { 1.0 } else { width }
    }
}

impl Font {
    pub(super) fn load(document: &Document, dictionary: &Dictionary) -> Self {
        let to_unicode = ToUnicode::load(document, dictionary);
        if objects::name(document, dictionary, "Subtype") == Some("Type0") {
            composite::load(document, dictionary, to_unicode)
        } else {
            simple::load(document, dictionary, to_unicode.as_ref())
        }
    }

    /// Helvetica, for text without a font.
    pub(super) fn fallback() -> Rc<Self> {
        let mut dictionary = Dictionary::new();
        dictionary.set("BaseFont", lopdf::Object::Name(b"Helvetica".to_vec()));
        dictionary.set("Encoding", lopdf::Object::Name(b"WinAnsiEncoding".to_vec()));
        Rc::new(simple::load(&Document::new(), &dictionary, None))
    }

    /// The next character code of a text that is not empty, and its length in bytes.
    pub(super) fn read_code(&self, bytes: &[u8]) -> (u32, usize) {
        match &self.codes {
            Codes::Simple(_) => (u32::from(bytes[0]), 1),
            Codes::Composite(font) => font.read_code(bytes),
        }
    }

    /// The advance width in text space.
    pub(super) fn width(&self, code: u32) -> f32 {
        match &self.codes {
            Codes::Simple(font) => font.advance(code),
            Codes::Composite(font) => font.width(code) / 1000.0,
        }
    }

    /// The text of a character code; `None` if it is unknown and the glyph must be left out.
    pub(super) fn text(&self, code: u32) -> Option<String> {
        match &self.codes {
            Codes::Simple(font) => Some(font.text(code)),
            Codes::Composite(font) => font.text(code),
        }
    }
}

/// The `ToUnicode` entry of a font.
enum ToUnicode {
    Map(CharacterMap),
    /// The codes are UTF-16 already.
    Identity,
}

impl ToUnicode {
    fn load(document: &Document, font: &Dictionary) -> Option<Self> {
        if objects::name(document, font, "ToUnicode").is_some() {
            return Some(Self::Identity);
        }
        let map = CharacterMap::parse(&objects::stream(document, font, "ToUnicode")?)?;
        let is_identity = map.name.starts_with("Identity")
            || objects::name(document, font, "Encoding")
                .is_some_and(|encoding| encoding.starts_with("Identity"));
        Some(if !map.has_texts() && is_identity {
            Self::Identity
        } else {
            Self::Map(map)
        })
    }

    /// The code of the space, if the map has one.
    fn space_code(&self) -> Option<u32> {
        match self {
            Self::Map(map) => map.space_code,
            Self::Identity => None,
        }
    }
}

/// A code that is taken for a UTF-16 unit.
fn code_as_text(code: u32) -> String {
    char::from_u32(code & 0xffff)
        .unwrap_or(char::REPLACEMENT_CHARACTER)
        .to_string()
}
