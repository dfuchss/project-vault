//! Embedded font files.

use ttf_parser::{Face, GlyphId, PlatformId, cff};

use super::encoding::{BaseEncoding, Encoding, text_of_name};

/// An embedded font file. Its data must outlive it, so it only exists while a font loads.
pub(super) enum FontProgram<'a> {
    TrueType(Box<Face<'a>>),
    /// A bare CFF font (Type 1C).
    Compact(Box<cff::Table<'a>>),
}

impl<'a> FontProgram<'a> {
    pub(super) fn parse(data: &'a [u8]) -> Option<Self> {
        if let Some(table) = cff::Table::parse(data) {
            return Some(Self::Compact(Box::new(table)));
        }
        let face = Face::parse(data, 0).ok()?;
        Some(Self::TrueType(Box::new(face)))
    }

    /// The height of the bounding box in glyph space.
    pub(super) fn height(&self) -> Option<f32> {
        match self {
            Self::TrueType(face) => {
                let bounds = face.global_bounding_box();
                let height = f32::from(bounds.y_max) - f32::from(bounds.y_min);
                Some(height * 1000.0 / f32::from(face.units_per_em()))
            }
            Self::Compact(_) => None,
        }
    }

    /// The width of a glyph in glyph space (1000 units per em).
    pub(super) fn width(&self, glyph: GlyphId) -> Option<f32> {
        match self {
            Self::TrueType(face) => {
                let count = face.number_of_glyphs();
                let glyph = GlyphId(glyph.0.min(count.saturating_sub(1)));
                let width = f32::from(face.glyph_hor_advance(glyph)?);
                Some(match face.units_per_em() {
                    1000 => width,
                    units => width * (1000.0 / f32::from(units)),
                })
            }
            Self::Compact(table) => {
                let scale = table.matrix().sx * 1000.0;
                table
                    .glyph_width(glyph)
                    .map(|width| f32::from(width) * scale)
            }
        }
    }

    pub(super) fn glyph_named(&self, name: &str) -> Option<GlyphId> {
        match self {
            Self::TrueType(face) => face.glyph_index_by_name(name),
            Self::Compact(table) => table.glyph_index_by_name(name),
        }
    }

    /// The glyph of a character code in a simple font; the undefined glyph if there is none.
    pub(super) fn glyph_of_code(&self, code: u32, encoding: &Encoding, use_names: bool) -> GlyphId {
        let name = encoding.name(code);
        let glyph = match self {
            Self::TrueType(face) if use_names => name.and_then(|name| named_glyph(face, name)),
            Self::TrueType(face) => symbolic_glyph(face, code),
            Self::Compact(table) => name.and_then(|name| table.glyph_index_by_name(name)),
        };
        glyph.unwrap_or_default()
    }

    /// The encoding built into the font.
    pub(super) fn encoding(&self) -> Encoding {
        Encoding::from_names(|code| match self {
            Self::TrueType(face) => {
                let glyph = symbolic_glyph(face, u32::from(code))?;
                face.glyph_name(glyph).map(str::to_owned)
            }
            Self::Compact(table) => {
                let glyph = table.glyph_index(code)?;
                table.glyph_name(glyph).map(str::to_owned)
            }
        })
    }

    /// Glyphs with the character they show, from the Unicode table of the font.
    pub(super) fn characters(&self) -> Vec<(GlyphId, u32)> {
        let Self::TrueType(face) = self else {
            return Vec::new();
        };
        let Some(table) = unicode_table(face) else {
            return Vec::new();
        };
        let mut characters = Vec::new();
        table.codepoints(|character| {
            if let Some(glyph) = table.glyph_index(character) {
                characters.push((glyph, character));
            }
        });
        characters
    }
}

type CharacterTable<'a> = ttf_parser::cmap::Subtable<'a>;

fn character_table<'a>(
    face: &Face<'a>,
    platform: PlatformId,
    encoding: u16,
) -> Option<CharacterTable<'a>> {
    face.tables()
        .cmap?
        .subtables
        .into_iter()
        .find(|table| table.platform_id == platform && table.encoding_id == encoding)
}

/// The best Unicode table, in the order `PDFBox` prefers them.
fn unicode_table<'a>(face: &Face<'a>) -> Option<CharacterTable<'a>> {
    [
        (PlatformId::Unicode, 4),
        (PlatformId::Windows, 10),
        (PlatformId::Unicode, 3),
        (PlatformId::Windows, 1),
        (PlatformId::Windows, 0),
    ]
    .into_iter()
    .find_map(|(platform, encoding)| character_table(face, platform, encoding))
    .or_else(|| face.tables().cmap?.subtables.into_iter().next())
}

/// Finds a glyph by name: through the Windows, then the Macintosh table, then by its own name.
fn named_glyph(face: &Face, name: &str) -> Option<GlyphId> {
    let unicode = || {
        let character = text_of_name(name)?.chars().next()?;
        character_table(face, PlatformId::Windows, 1)?.glyph_index(character.into())
    };
    let macintosh = || {
        let code = Encoding::from(BaseEncoding::MacRoman).code(name)?;
        character_table(face, PlatformId::Macintosh, 0)?.glyph_index(code)
    };
    unicode()
        .or_else(macintosh)
        .or_else(|| face.glyph_index_by_name(name))
}

/// Finds a glyph by its code, as symbolic fonts do.
fn symbolic_glyph(face: &Face, code: u32) -> Option<GlyphId> {
    let in_table = |platform, encoding, code| {
        character_table(face, platform, encoding)?
            .glyph_index(code)
            .filter(|glyph| glyph.0 != 0)
    };
    in_table(PlatformId::Windows, 1, code)
        .or_else(|| {
            [0, 0xf000, 0xf100, 0xf200]
                .into_iter()
                .find_map(|offset| in_table(PlatformId::Windows, 0, code + offset))
        })
        .or_else(|| in_table(PlatformId::Macintosh, 0, code))
}
