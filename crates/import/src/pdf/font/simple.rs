//! Fonts with single-byte codes: Type 1, `TrueType` and Type 3.

use lopdf::{Dictionary, Document, Object};

use super::{
    super::objects,
    Codes, Font, SpaceWidth, ToUnicode, code_as_text,
    descriptor::Descriptor,
    encoding::{BaseEncoding, Encoding, text_of_name},
    program::FontProgram,
    standard::Standard,
};

const SPACE: u32 = 32;

pub(super) struct SimpleFont {
    /// Width in text space and text of the codes 0 to 255.
    characters: Vec<(f32, String)>,
}

impl SimpleFont {
    pub(super) fn advance(&self, code: u32) -> f32 {
        self.characters[code as usize].0
    }

    pub(super) fn text(&self, code: u32) -> String {
        self.characters[code as usize].1.clone()
    }
}

pub(super) fn load(document: &Document, font: &Dictionary, to_unicode: Option<&ToUnicode>) -> Font {
    let descriptor = Descriptor::of(document, font);
    let file = descriptor.font_file(&["FontFile2", "FontFile3", "FontFile"]);
    let is_type3 = objects::name(document, font, "Subtype") == Some("Type3");
    let base_font = objects::name(document, font, "BaseFont").unwrap_or_default();
    let program = file.as_deref().and_then(FontProgram::parse);
    let encoding = NamedEncoding::load(
        document,
        font,
        descriptor,
        file.as_deref(),
        program.as_ref(),
    );
    let is_standard = file.is_none() && !is_type3 && !encoding.is_changed;
    let metrics = Metrics {
        descriptor,
        widths: Widths::load(document, font),
        standard: Standard::from_name(base_font).filter(|_| is_standard),
        substitute: Standard::substitute(base_font),
        is_type3,
        program,
        encoding,
    };
    let type3_scale = objects::matrix(document, font, "FontMatrix")
        .filter(|_| is_type3)
        .map(|matrix| matrix.0[0]);
    let characters = (0..=255)
        .map(|code| {
            let width = metrics.width(code);
            let advance = type3_scale.map_or_else(|| width / 1000.0, |scale| width * scale);
            let text = text(code, to_unicode, &metrics.encoding);
            (advance, text)
        })
        .collect();
    let space_width = SpaceWidth {
        width: metrics.space_width(to_unicode),
        average: metrics.average_width(),
        scale: type3_scale.unwrap_or(0.001),
    };
    Font {
        height: metrics.height(document, font, type3_scale),
        space_width: space_width.in_text_space(),
        codes: Codes::Simple(SimpleFont { characters }),
    }
}

/// `ToUnicode` first, then the glyph name; a code without either is taken for the text itself.
fn text(code: u32, to_unicode: Option<&ToUnicode>, encoding: &NamedEncoding) -> String {
    let mapped = match to_unicode {
        Some(ToUnicode::Identity) => Some(code_as_text(code)),
        // A predefined encoding has one-byte codes, so two-byte entries do not count.
        Some(ToUnicode::Map(map)) if encoding.is_predefined => {
            map.text_of_byte(code).map(str::to_owned)
        }
        Some(ToUnicode::Map(map)) => map.text(code).map(str::to_owned),
        None => None,
    };
    mapped
        .or_else(|| text_of_name(encoding.names.name(code)?))
        .unwrap_or_else(|| code_as_text(code))
}

struct NamedEncoding {
    names: Encoding,
    /// Whether the font refers to a predefined encoding, without changes.
    is_predefined: bool,
    /// Whether it differs from its base encoding.
    is_changed: bool,
}

impl NamedEncoding {
    fn load(
        document: &Document,
        font: &Dictionary,
        descriptor: Descriptor,
        file: Option<&[u8]>,
        program: Option<&FontProgram>,
    ) -> Self {
        let base = |dictionary, key| {
            objects::name(document, dictionary, key).and_then(BaseEncoding::from_name)
        };
        if let Some(predefined) = base(font, "Encoding") {
            return Self {
                names: predefined.into(),
                is_predefined: true,
                is_changed: false,
            };
        }
        let dictionary = objects::dictionary(document, font, "Encoding");
        let base_names = match dictionary.and_then(|encoding| base(encoding, "BaseEncoding")) {
            Some(base) => base.into(),
            None => builtin_encoding(descriptor, file, program),
        };
        let mut names = base_names.clone();
        if let Some(dictionary) = dictionary {
            names.apply_differences(document, dictionary);
        }
        Self {
            is_predefined: false,
            is_changed: names != base_names,
            names,
        }
    }
}

/// The encoding of the font file for symbolic and Type 1 fonts, else the standard encoding.
fn builtin_encoding(
    descriptor: Descriptor,
    file: Option<&[u8]>,
    program: Option<&FontProgram>,
) -> Encoding {
    match (program, file) {
        (Some(program @ FontProgram::Compact(_)), _) => program.encoding(),
        (Some(program), _) if descriptor.is_symbolic() => program.encoding(),
        (None, Some(file)) => type1_encoding(file),
        _ => BaseEncoding::Standard.into(),
    }
}

/// The encoding in the clear text part of a Type 1 font file: `dup 65 /A put`.
fn type1_encoding(file: &[u8]) -> Encoding {
    let end = file
        .windows(5)
        .position(|window| window == b"eexec")
        .unwrap_or(file.len());
    let header = String::from_utf8_lossy(&file[..end]).replace('/', " /");
    let words: Vec<&str> = header.split_ascii_whitespace().collect();
    let entries: Vec<(u8, &str)> = words
        .windows(4)
        .filter(|window| window[0] == "dup" && window[3] == "put")
        .filter_map(|window| Some((window[1].parse().ok()?, window[2].strip_prefix('/')?)))
        .collect();
    if entries.is_empty() {
        return BaseEncoding::Standard.into();
    }
    Encoding::from_names(|code| {
        let entry = entries.iter().find(|(entry_code, _)| *entry_code == code);
        entry.map(|(_, name)| (*name).to_owned())
    })
}

/// The `Widths` of the font dictionary.
struct Widths {
    first_code: i64,
    last_code: i64,
    values: Vec<f32>,
}

impl Widths {
    fn load(document: &Document, font: &Dictionary) -> Option<Self> {
        let code = |key| {
            objects::entry(document, font, key)
                .and_then(|code| code.as_i64().ok())
                .unwrap_or(-1)
        };
        let widths = objects::array(document, font, "Widths")?;
        let width = |object: &Object| {
            let (_, number) = document.dereference(object).ok()?;
            number.as_float().ok()
        };
        Some(Self {
            first_code: code("FirstChar"),
            last_code: code("LastChar"),
            values: widths
                .iter()
                .map(|object| width(object).unwrap_or(0.0))
                .collect(),
        })
    }

    fn get(&self, code: u32) -> Option<f32> {
        let code = i64::from(code);
        let index = usize::try_from(code - self.first_code).ok()?;
        (code <= self.last_code)
            .then(|| self.values.get(index).copied())
            .flatten()
    }
}

/// Where the glyph widths of a simple font come from.
struct Metrics<'d> {
    descriptor: Descriptor<'d>,
    widths: Option<Widths>,
    /// The font if it is one of the standard fonts and not embedded.
    standard: Option<Standard>,
    /// What stands in for a font file that is missing or unreadable.
    substitute: Standard,
    is_type3: bool,
    program: Option<FontProgram<'d>>,
    encoding: NamedEncoding,
}

impl Metrics<'_> {
    fn width(&self, code: u32) -> f32 {
        if let Some(widths) = &self.widths {
            if let Some(width) = widths.get(code) {
                return width;
            }
            if self.descriptor.exists() || self.standard.is_some() || self.is_type3 {
                return self.descriptor.missing_width();
            }
        }
        self.width_from_font(code)
    }

    fn width_from_font(&self, code: u32) -> f32 {
        if self.is_type3 {
            return 0.0;
        }
        let names = &self.encoding.names;
        let Some(program) = &self.program else {
            return self
                .standard
                .unwrap_or(self.substitute)
                .width(names.name(code));
        };
        let use_names = self.encoding.is_predefined || !self.descriptor.is_symbolic();
        let glyph = program.glyph_of_code(code, names, use_names);
        program.width(glyph).unwrap_or(0.0)
    }

    /// The width of a space, 0 if it is unknown.
    fn space_width(&self, to_unicode: Option<&ToUnicode>) -> f32 {
        let width = match to_unicode {
            Some(to_unicode) => to_unicode.space_code().map(|code| self.width(code)),
            None => self
                .drawn_space_width()
                .filter(|&width| width > 0.0)
                .or_else(|| Some(self.width(SPACE))),
        };
        width
            .filter(|&width| width > 0.0)
            .unwrap_or_else(|| self.width_from_font(SPACE))
    }

    /// The width of the glyph that shows a space.
    fn drawn_space_width(&self) -> Option<f32> {
        match &self.program {
            _ if self.is_type3 => None,
            Some(program @ FontProgram::Compact(_)) => program.width(program.glyph_named("space")?),
            _ => self
                .encoding
                .names
                .code("space")
                .map(|code| self.width(code)),
        }
    }

    #[expect(clippy::cast_precision_loss, reason = "a font has at most 256 widths")]
    fn average_width(&self) -> f32 {
        if matches!(self.program, Some(FontProgram::Compact(_))) {
            return 500.0; // PDFBox does not calculate it for these fonts
        }
        let widths = self.widths.iter().flat_map(|widths| &widths.values);
        let positive: Vec<f32> = widths.copied().filter(|&width| width > 0.0).collect();
        if positive.is_empty() {
            0.0
        } else {
            positive.iter().sum::<f32>() / positive.len() as f32
        }
    }

    fn height(&self, document: &Document, font: &Dictionary, type3_scale: Option<f32>) -> f32 {
        if let Some(scale) = type3_scale {
            let bounds = objects::rectangle(document, font, "FontBBox").unwrap_or_default();
            return (bounds[3] - bounds[1]) / 2.0 * scale;
        }
        match self.standard {
            Some(standard) if !self.descriptor.exists() => standard.height(),
            _ => {
                let program = self.program.as_ref();
                self.descriptor
                    .glyph_height(program.and_then(FontProgram::height))
            }
        }
    }
}
