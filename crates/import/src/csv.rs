//! A reader for the CSV exports of German banks: semicolons, quoted fields, CRLF or LF, and
//! UTF-8 (with or without BOM) or ISO-8859-1.

use crate::text::trim;

const DELIMITER: char = ';';

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CsvDocument {
    pub rows: Vec<Vec<String>>,
}

impl CsvDocument {
    /// Decodes strictly as UTF-8 and falls back to ISO-8859-1, so umlauts survive either way.
    pub fn from_bytes(bytes: &[u8]) -> Self {
        match std::str::from_utf8(bytes) {
            Ok(text) => Self::from_text(text),
            Err(_) => Self::from_text(
                &bytes
                    .iter()
                    .map(|&byte| char::from(byte))
                    .collect::<String>(),
            ),
        }
    }

    pub fn from_text(text: &str) -> Self {
        Self {
            rows: parse_rows(text.strip_prefix('\u{feff}').unwrap_or(text)),
        }
    }

    /// The trimmed cell, or an empty text if there is none.
    pub(crate) fn cell(&self, row: usize, column: usize) -> &str {
        self.rows.get(row).map_or("", |cells| cell(cells, column))
    }

    /// The first row whose first cell is `title`, and the rows below it.
    pub(crate) fn table(&self, title: &str) -> Option<(&[String], &[Vec<String>])> {
        let header = self
            .rows
            .iter()
            .position(|cells| cells.first().is_some_and(|first| trim(first) == title))?;
        Some((&self.rows[header], &self.rows[header + 1..]))
    }

    /// The first row whose trimmed first cell satisfies the condition.
    pub(crate) fn row_starting(&self, condition: impl Fn(&str) -> bool) -> Option<&[String]> {
        self.rows
            .iter()
            .find(|cells| cells.first().is_some_and(|first| condition(trim(first))))
            .map(Vec::as_slice)
    }
}

/// The raw cell, or an empty text if the row is shorter.
pub(crate) fn raw_cell(cells: &[String], column: usize) -> &str {
    cells.get(column).map_or("", String::as_str)
}

/// The trimmed cell, or an empty text if the row is shorter.
pub(crate) fn cell(cells: &[String], column: usize) -> &str {
    trim(raw_cell(cells, column))
}

fn parse_rows(text: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut started = false; // whether the row has content, so that blank lines are dropped
    let mut characters = text.chars().peekable();
    while let Some(character) = characters.next() {
        match character {
            '"' if in_quotes => {
                if characters.next_if_eq(&'"').is_some() {
                    field.push('"');
                } else {
                    in_quotes = false;
                }
            }
            _ if in_quotes => field.push(character),
            '\r' => {}
            '\n' => {
                if started {
                    row.push(std::mem::take(&mut field));
                    rows.push(std::mem::take(&mut row));
                }
                started = false;
            }
            _ => {
                started = true;
                match character {
                    '"' => in_quotes = true,
                    DELIMITER => row.push(std::mem::take(&mut field)),
                    _ => field.push(character),
                }
            }
        }
    }
    if started {
        row.push(field);
        rows.push(row);
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(text: &str) -> Vec<Vec<String>> {
        CsvDocument::from_text(text).rows
    }

    #[test]
    fn parses_quoted_fields() {
        assert_eq!(rows("\"a\";\"b\"\n\"1\";\"2\""), [["a", "b"], ["1", "2"]]);
    }

    #[test]
    fn keeps_a_delimiter_inside_quotes() {
        assert_eq!(
            rows("\"Hälfte; von 105\";\"-52,5\""),
            [["Hälfte; von 105", "-52,5"]]
        );
    }

    #[test]
    fn unescapes_doubled_quotes() {
        assert_eq!(rows(r#""say ""hi""";"x""#), [["say \"hi\"", "x"]]);
    }

    #[test]
    fn handles_crlf_blank_lines_and_a_bom() {
        assert_eq!(
            rows("\u{feff}\"h1\";\"h2\"\r\n\r\n\"v1\";\"v2\"\r\n"),
            [["h1", "h2"], ["v1", "v2"]]
        );
    }

    #[test]
    fn keeps_empty_trailing_fields() {
        assert_eq!(rows("\"a\";\"\";\"\""), [["a", "", ""]]);
    }

    #[test]
    fn falls_back_to_latin_1() {
        assert_eq!(CsvDocument::from_bytes(b"St\xfcck").rows, [["Stück"]]);
    }
}
