//! Text extraction from digital (not scanned) PDFs into positioned tokens.
//!
//! The templates and the content hashes stored in vaults were built on what Apache `PDFBox`
//! extracts (app versions up to 0.5 used it), so this module reproduces its `PDFTextStripper`: the same glyph positions, the same (deliberately
//! rough) width of a space, the same handling of overprinted glyphs.

mod font;
mod glyph;
mod interpreter;
mod lines;
mod matrix;
mod objects;
mod page_text;

use lopdf::Document;

pub use lines::{PdfLine, PdfToken};

use crate::ImportError;
use interpreter::Extractor;

/// The visual lines of all pages, in reading order.
#[derive(Debug, Clone, PartialEq)]
pub struct PdfDocument {
    lines: Vec<PdfLine>,
    text: String,
}

impl PdfDocument {
    pub fn new(lines: Vec<PdfLine>) -> Self {
        let texts: Vec<&str> = lines.iter().map(|line| line.text.as_str()).collect();
        let text = texts.join("\n");
        Self { lines, text }
    }

    /// Reads a PDF. An encrypted one opens if its user password is empty.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, ImportError> {
        let document = Document::load_mem(bytes)?;
        if document.is_encrypted() {
            return Err(ImportError::PasswordProtected);
        }
        let mut extractor = Extractor::new(&document);
        let mut lines = Vec::new();
        for page in document.page_iter() {
            lines.extend(lines::group(extractor.page_glyphs(page)?));
        }
        Ok(Self::new(lines))
    }

    pub fn lines(&self) -> &[PdfLine] {
        &self.lines
    }

    /// One text line per visual line.
    pub fn text(&self) -> &str {
        &self.text
    }
}
