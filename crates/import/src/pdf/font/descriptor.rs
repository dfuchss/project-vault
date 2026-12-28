use lopdf::{Dictionary, Document};

use super::super::objects;

/// The flag of a font whose characters are not (only) Latin letters.
const SYMBOLIC: i64 = 4;

/// The font descriptor; every entry may be missing.
#[derive(Clone, Copy)]
pub(super) struct Descriptor<'d> {
    document: &'d Document,
    dictionary: Option<&'d Dictionary>,
}

impl<'d> Descriptor<'d> {
    pub(super) fn of(document: &'d Document, font: &'d Dictionary) -> Self {
        Self {
            document,
            dictionary: objects::dictionary(document, font, "FontDescriptor"),
        }
    }

    pub(super) fn exists(self) -> bool {
        self.dictionary.is_some()
    }

    pub(super) fn is_symbolic(self) -> bool {
        self.dictionary
            .and_then(|dictionary| objects::entry(self.document, dictionary, "Flags"))
            .and_then(|flags| flags.as_i64().ok())
            .is_some_and(|flags| flags & SYMBOLIC != 0)
    }

    fn number(self, key: &str) -> f32 {
        self.dictionary
            .and_then(|dictionary| objects::number(self.document, dictionary, key))
            .unwrap_or(0.0)
    }

    pub(super) fn missing_width(self) -> f32 {
        self.number("MissingWidth")
    }

    /// The embedded font file under one of the keys.
    pub(super) fn font_file(self, keys: &[&str]) -> Option<Vec<u8>> {
        let dictionary = self.dictionary?;
        keys.iter()
            .find_map(|key| objects::stream(self.document, dictionary, key))
    }

    /// The height `PDFBox` estimates for all glyphs of the font, in text space.
    /// `program_height` is the one of the bounding box in the font file.
    pub(super) fn glyph_height(self, program_height: Option<f32>) -> f32 {
        let bounding_box = self
            .dictionary
            .and_then(|dictionary| objects::rectangle(self.document, dictionary, "FontBBox"))
            .map(|[_, bottom, _, top]| top - bottom)
            .filter(|&height| height != 0.0);
        let mut height = bounding_box.or(program_height).unwrap_or(0.0) / 2.0;
        let cap_height = self.number("CapHeight").abs();
        if cap_height != 0.0 && (cap_height < height || height == 0.0) {
            height = cap_height;
        }
        let (ascent, descent) = (self.number("Ascent"), self.number("Descent"));
        let extent = (ascent - descent) / 2.0;
        if cap_height > ascent
            && ascent > 0.0
            && descent < 0.0
            && (extent < height || height == 0.0)
        {
            height = extent;
        }
        height / 1000.0
    }
}
