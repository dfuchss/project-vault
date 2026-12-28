//! The metrics of the standard fonts, which a PDF may use without embedding them.

use std::{collections::HashMap, sync::LazyLock};

struct StandardFont {
    /// Glyph height in glyph space, as `PDFBox` estimates it.
    height: f32,
    widths: HashMap<&'static str, f32>,
}

static STANDARD_FONTS: LazyLock<HashMap<&str, StandardFont>> = LazyLock::new(|| {
    let mut rows = include_str!("../../../data/standard_fonts.txt")
        .lines()
        .filter(|line| !line.starts_with('#'))
        .map(|line| line.split(' '));
    let names = rows.next().into_iter().flatten().skip(1);
    let rows: Vec<Vec<&str>> = rows.map(Iterator::collect).collect();
    names
        .enumerate()
        .map(|(index, name)| {
            let mut widths: HashMap<&str, f32> = rows
                .iter()
                .filter_map(|row| Some((row[0], row[index + 1].parse().ok()?)))
                .collect();
            let height = widths.remove("height").unwrap_or_default();
            (name, StandardFont { height, widths })
        })
        .collect()
});

/// One of the standard text fonts (Symbol and Zapf Dingbats are not supported).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Standard(&'static str);

impl Standard {
    /// The standard font with this name or a common alias of it.
    pub(super) fn from_name(name: &str) -> Option<Self> {
        Some(Self(match name {
            "Helvetica" | "Helvetica-Oblique" | "Arial" | "Arial,Italic" | "ArialMT"
            | "Arial-ItalicMT" => "Helvetica",
            "Helvetica-Bold"
            | "Helvetica-BoldOblique"
            | "Arial,Bold"
            | "Arial,BoldItalic"
            | "Arial-BoldMT"
            | "Arial-BoldItalicMT" => "Helvetica-Bold",
            "Times-Roman" | "Times" | "TimesNewRoman" => "Times-Roman",
            "Times-Bold" | "Times,Bold" | "TimesNewRoman,Bold" => "Times-Bold",
            "Times-Italic" | "Times,Italic" | "TimesNewRoman,Italic" => "Times-Italic",
            "Times-BoldItalic" | "Times,BoldItalic" | "TimesNewRoman,BoldItalic" => {
                "Times-BoldItalic"
            }
            _ if name.starts_with("Courier") => "Courier",
            _ => return None,
        }))
    }

    /// A stand-in for a font that is neither standard nor embedded.
    pub(super) fn substitute(name: &str) -> Self {
        Self::from_name(name).unwrap_or(if name.contains("Bold") {
            Self("Helvetica-Bold")
        } else {
            Self("Helvetica")
        })
    }

    /// The width of a glyph in glyph space; `None` is the undefined glyph.
    pub(super) fn width(self, glyph_name: Option<&str>) -> f32 {
        let name = match glyph_name {
            None | Some(".notdef") => return 250.0,
            Some("nbspace") => "space",
            Some("sfthyphen") => "hyphen",
            Some(name) => name,
        };
        self.metrics()
            .and_then(|font| font.widths.get(name))
            .copied()
            .unwrap_or(0.0)
    }

    /// The glyph height in text space.
    pub(super) fn height(self) -> f32 {
        self.metrics().map_or(0.0, |font| font.height / 1000.0)
    }

    fn metrics(self) -> Option<&'static StandardFont> {
        STANDARD_FONTS.get(self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn widths_come_from_the_table() {
        let arial_bold = Standard::from_name("Arial,Bold").unwrap();
        assert_eq!(arial_bold.width(Some("A")), 722.0);
        assert_eq!(arial_bold.width(Some("nbspace")), 278.0);
        assert_eq!(arial_bold.width(None), 250.0);
        assert_eq!(Standard::substitute("Unknown").width(Some("A")), 667.0);
        assert_eq!(Standard::from_name("Unknown"), None);
    }
}
