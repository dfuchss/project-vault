//! Fonts with multi-byte codes (Type 0).

use std::collections::HashMap;

use lopdf::{Dictionary, Document, Object};
use ttf_parser::GlyphId;

use super::{
    super::objects, Codes, Font, SpaceWidth, ToUnicode, character_map::CharacterMap, code_as_text,
    descriptor::Descriptor, program::FontProgram,
};

const SPACE: u32 = 32;

pub(super) struct CompositeFont {
    /// Codes to CIDs, the glyph numbers of the PDF.
    encoding: CharacterMap,
    to_unicode: Option<ToUnicode>,
    /// The texts of CIDs from the font file, for a font without `ToUnicode`.
    texts: HashMap<u32, u32>,
    widths: HashMap<u32, f32>,
    default_width: f32,
}

impl CompositeFont {
    pub(super) fn read_code(&self, bytes: &[u8]) -> (u32, usize) {
        self.encoding.read_code(bytes)
    }

    /// The width in glyph space.
    pub(super) fn width(&self, code: u32) -> f32 {
        self.widths
            .get(&self.encoding.cid(code))
            .copied()
            .unwrap_or(self.default_width)
    }

    pub(super) fn text(&self, code: u32) -> Option<String> {
        match &self.to_unicode {
            Some(ToUnicode::Map(map)) => Some(
                map.text(code)
                    .map_or_else(|| code_as_text(code), str::to_owned),
            ),
            Some(ToUnicode::Identity) => Some(code_as_text(code)),
            None => self
                .texts
                .get(&self.encoding.cid(code))
                .map(|&character| code_as_text(character)),
        }
    }
}

pub(super) fn load(document: &Document, font: &Dictionary, to_unicode: Option<ToUnicode>) -> Font {
    let empty = Dictionary::new();
    let descendant = objects::array(document, font, "DescendantFonts")
        .and_then(|fonts| document.dereference(fonts.first()?).ok()?.1.as_dict().ok())
        .unwrap_or(&empty);
    let descriptor = Descriptor::of(document, descendant);
    let file = descriptor.font_file(&["FontFile2", "FontFile3", "FontFile"]);
    let program = file.as_deref().and_then(FontProgram::parse);
    let glyphs = GlyphMap::load(document, descendant);
    let texts = match (&to_unicode, &program) {
        (None, Some(program)) => glyphs.texts(program),
        _ => HashMap::new(),
    };
    let composite = CompositeFont {
        encoding: objects::stream(document, font, "Encoding")
            .and_then(|data| CharacterMap::parse(&data))
            .unwrap_or_else(CharacterMap::identity),
        to_unicode,
        texts,
        widths: load_widths(document, descendant),
        default_width: objects::number(document, descendant, "DW").unwrap_or(1000.0),
    };
    let space_width = SpaceWidth {
        width: space_width(&composite, program.as_ref(), &glyphs),
        average: average_width(&composite, program.as_ref()),
        scale: 0.001,
    };
    Font {
        height: descriptor.glyph_height(program.as_ref().and_then(FontProgram::height)),
        space_width: space_width.in_text_space(),
        codes: Codes::Composite(Box::new(composite)),
    }
}

/// The width of a space, 0 if it is unknown.
fn space_width(font: &CompositeFont, program: Option<&FontProgram>, glyphs: &GlyphMap) -> f32 {
    let from_program = || {
        let glyph = glyphs.glyph(font.encoding.cid(SPACE));
        program.and_then(|program| program.width(glyph))
    };
    let code = match &font.to_unicode {
        Some(to_unicode) => to_unicode.space_code(),
        None => font
            .texts
            .iter()
            .filter(|&(_, &character)| character == SPACE)
            .map(|(&cid, _)| cid)
            .min()
            .or(Some(SPACE)),
    };
    code.map(|code| font.width(code))
        .filter(|&width| width > 0.0)
        .or_else(from_program)
        .unwrap_or(0.0)
}

#[expect(
    clippy::cast_precision_loss,
    reason = "a font has at most 65536 widths"
)]
fn average_width(font: &CompositeFont, program: Option<&FontProgram>) -> f32 {
    if matches!(program, Some(FontProgram::Compact(_))) {
        return 500.0; // PDFBox does not calculate it for these fonts
    }
    let mut widths: Vec<f32> = font.widths.values().copied().collect();
    widths.retain(|&width| width > 0.0);
    if widths.is_empty() {
        font.default_width
    } else {
        widths.iter().sum::<f32>() / widths.len() as f32
    }
}

/// The `CIDToGIDMap`: CIDs to the glyphs of the font file, by default the same numbers.
struct GlyphMap(Option<Vec<u8>>);

impl GlyphMap {
    fn load(document: &Document, font: &Dictionary) -> Self {
        Self(objects::stream(document, font, "CIDToGIDMap"))
    }

    fn glyph(&self, cid: u32) -> GlyphId {
        let glyph = match &self.0 {
            Some(map) => map
                .as_chunks()
                .0
                .get(cid as usize)
                .map(|&pair| u16::from_be_bytes(pair)),
            None => u16::try_from(cid).ok(),
        };
        GlyphId(glyph.unwrap_or(0))
    }

    /// The first character of each CID according to the font file.
    fn texts(&self, program: &FontProgram) -> HashMap<u32, u32> {
        let mut characters: HashMap<GlyphId, u32> = HashMap::new();
        for (glyph, character) in program.characters() {
            characters
                .entry(glyph)
                .and_modify(|first| *first = character.min(*first))
                .or_insert(character);
        }
        (0..=u32::from(u16::MAX))
            .filter_map(|cid| Some((cid, *characters.get(&self.glyph(cid))?)))
            .collect()
    }
}

/// The `W` array: `first [w1 w2 …]` or `first last w`.
fn load_widths(document: &Document, font: &Dictionary) -> HashMap<u32, f32> {
    let mut widths = HashMap::new();
    let mut entries = objects::array(document, font, "W")
        .unwrap_or_default()
        .iter()
        .filter_map(|object| Some(document.dereference(object).ok()?.1));
    let number = |object: &Object| object.as_float().ok();
    let cid = |object: &Object| u32::try_from(object.as_i64().ok()?).ok();
    while let (Some(first), Some(next)) = (entries.next(), entries.next()) {
        let Some(first) = cid(first) else {
            continue;
        };
        if let Ok(list) = next.as_array() {
            let values = list.iter().map(|object| {
                let (_, value) = document.dereference(object).ok()?;
                number(value)
            });
            widths.extend(
                (first..)
                    .zip(values)
                    .filter_map(|(cid, width)| Some((cid, width?))),
            );
        } else if let (Some(last), Some(width)) = (cid(next), entries.next().and_then(number)) {
            let last = last.min(u32::from(u16::MAX));
            widths.extend((first..=last).map(|cid| (cid, width)));
        }
    }
    widths
}
