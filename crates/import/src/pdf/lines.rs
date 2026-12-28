//! Groups glyphs into lines and lines into tokens. A token is a phrase, not a word: it ends only
//! at a gap wider than half a space, and that is how the templates tell the columns apart.

use super::glyph::Glyph;
use crate::text::trim;

/// Glyphs whose baselines differ by at most this share a line.
const LINE_TOLERANCE: f32 = 3.0;
/// A gap of more than this many space widths starts a new token.
const TOKEN_GAP_FACTOR: f32 = 0.5;

#[derive(Debug, Clone, PartialEq)]
pub struct PdfToken {
    pub text: String,
    pub x: f32,
    pub width: f32,
}

/// Tokens on roughly the same baseline, from left to right.
#[derive(Debug, Clone, PartialEq)]
pub struct PdfLine {
    /// Distance from the top of the page.
    pub y: f32,
    pub tokens: Vec<PdfToken>,
    /// The tokens, joined with spaces.
    pub text: String,
}

impl PdfLine {
    pub fn new(y: f32, tokens: Vec<PdfToken>) -> Self {
        let texts: Vec<&str> = tokens.iter().map(|token| token.text.as_str()).collect();
        let text = trim(&texts.join(" ")).to_owned();
        Self { y, tokens, text }
    }
}

/// The lines of one page.
pub(super) fn group(mut glyphs: Vec<Glyph>) -> Vec<PdfLine> {
    glyphs.sort_by(|a, b| a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x)));
    let mut lines: Vec<Vec<Glyph>> = Vec::new();
    for glyph in glyphs {
        match lines.last_mut() {
            Some(line) if (glyph.y - line[0].y).abs() <= LINE_TOLERANCE => line.push(glyph),
            _ => lines.push(vec![glyph]),
        }
    }
    lines
        .into_iter()
        .map(|mut line| {
            let y = line[0].y;
            line.sort_by(|a, b| a.x.total_cmp(&b.x));
            PdfLine::new(y, merge_tokens(&line))
        })
        .collect()
}

fn merge_tokens(line: &[Glyph]) -> Vec<PdfToken> {
    let mut tokens = Vec::new();
    let mut text = String::new();
    let mut start_x = 0.0;
    let mut end_x = 0.0;
    for glyph in line {
        if !text.is_empty() && glyph.x - end_x > TOKEN_GAP_FACTOR * space_width(glyph) {
            tokens.push(token(&text, start_x, end_x));
            text.clear();
        }
        if text.is_empty() {
            start_x = glyph.x;
        }
        text.push_str(&glyph.text);
        end_x = glyph.x + glyph.width;
    }
    tokens.push(token(&text, start_x, end_x));
    tokens.retain(|token| !token.text.is_empty());
    tokens
}

fn token(text: &str, start_x: f32, end_x: f32) -> PdfToken {
    PdfToken {
        text: trim(text).to_owned(),
        x: start_x,
        width: end_x - start_x,
    }
}

fn space_width(glyph: &Glyph) -> f32 {
    [glyph.space_width, glyph.width]
        .into_iter()
        .find(|&width| width > 0.0)
        .unwrap_or(2.0)
}
