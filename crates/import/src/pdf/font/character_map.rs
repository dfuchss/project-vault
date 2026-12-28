//! The `CMap` format: maps character codes to texts or to the glyph numbers (CIDs) of a font.

use std::collections::HashMap;

#[derive(Default)]
pub(super) struct CharacterMap {
    pub(super) name: String,
    /// The last code that maps to a space.
    pub(super) space_code: Option<u32>,
    /// The valid codes: lowest and highest value of each byte.
    code_ranges: Vec<(Vec<u8>, Vec<u8>)>,
    /// Texts by the length of the code in bytes and the code.
    texts: HashMap<(usize, u32), String>,
    cids: HashMap<(usize, u32), u32>,
    cid_ranges: Vec<CidRange>,
}

struct CidRange {
    code_length: usize,
    first: u32,
    last: u32,
    first_cid: u32,
}

#[derive(Debug, PartialEq)]
enum Token {
    Bytes(Vec<u8>),
    Name(String),
    Number(u32),
    Operator(String),
    ArrayStart,
    ArrayEnd,
}

impl CharacterMap {
    /// The two-byte identity map.
    pub(super) fn identity() -> Self {
        Self {
            name: "Identity-H".to_owned(),
            code_ranges: vec![(vec![0, 0], vec![0xff, 0xff])],
            cid_ranges: vec![CidRange {
                code_length: 2,
                first: 0,
                last: 0xffff,
                first_cid: 0,
            }],
            ..Self::default()
        }
    }

    /// Parses an embedded map, `None` if it is malformed.
    pub(super) fn parse(data: &[u8]) -> Option<Self> {
        let mut map = Self::default();
        let mut tokens = Tokens { rest: data };
        let mut previous = None;
        while let Some(token) = tokens.next() {
            match &token {
                Token::Operator(operator) => match (operator.as_str(), &previous) {
                    ("endcmap", _) => break,
                    ("usecmap", Some(Token::Name(name))) if name.starts_with("Identity") => {
                        let base = Self::identity();
                        map.code_ranges.extend(base.code_ranges);
                        map.cid_ranges.extend(base.cid_ranges);
                    }
                    (section, Some(Token::Number(count))) => {
                        map.parse_section(section, *count, &mut tokens)?;
                    }
                    _ => {}
                },
                Token::Name(key) if key == "CMapName" => {
                    if let Some(Token::Name(name)) = tokens.next() {
                        map.name = name;
                    }
                }
                _ => {}
            }
            previous = Some(token);
        }
        Some(map)
    }

    fn parse_section(&mut self, section: &str, count: u32, tokens: &mut Tokens) -> Option<()> {
        let parse_entry = match section {
            "begincodespacerange" => Self::parse_code_range,
            "beginbfchar" => Self::parse_text,
            "beginbfrange" => Self::parse_text_range,
            "begincidchar" => Self::parse_cid,
            "begincidrange" => Self::parse_cid_range,
            _ => return Some(()),
        };
        for _ in 0..count {
            match tokens.next()? {
                Token::Bytes(code) => parse_entry(self, &code, tokens)?,
                Token::Operator(_) => break, // the section is shorter than announced
                _ => return None,
            }
        }
        Some(())
    }

    fn parse_code_range(&mut self, first: &[u8], tokens: &mut Tokens) -> Option<()> {
        let last = tokens.bytes()?;
        let first = if first == [0] {
            vec![0; last.len()]
        } else {
            first.to_vec()
        };
        self.code_ranges.push((first, last));
        Some(())
    }

    fn parse_text(&mut self, code: &[u8], tokens: &mut Tokens) -> Option<()> {
        let text = match tokens.next()? {
            Token::Bytes(bytes) => decode_text(&bytes),
            Token::Name(name) => name,
            _ => return None,
        };
        self.add_text(code, text);
        Some(())
    }

    fn parse_text_range(&mut self, code: &[u8], tokens: &mut Tokens) -> Option<()> {
        // Longer codes have no texts, see `add_text`. The limit also stops an endless range.
        let last = number(&tokens.bytes()?).min(u32::from(u16::MAX));
        let mut code = code.to_vec();
        match tokens.next()? {
            Token::Bytes(mut text) if !text.is_empty() => {
                for _ in number(&code)..=last {
                    self.add_text(&code, decode_text(&text));
                    increment(&mut code);
                    increment(&mut text);
                }
            }
            Token::ArrayStart => {
                while let Token::Bytes(text) = tokens.next()? {
                    self.add_text(&code, decode_text(&text));
                    increment(&mut code);
                }
            }
            _ => {}
        }
        Some(())
    }

    fn parse_cid(&mut self, code: &[u8], tokens: &mut Tokens) -> Option<()> {
        let cid = tokens.number()?;
        self.cids.insert((code.len(), number(code)), cid);
        Some(())
    }

    fn parse_cid_range(&mut self, first: &[u8], tokens: &mut Tokens) -> Option<()> {
        let last = tokens.bytes()?;
        self.cid_ranges.push(CidRange {
            code_length: first.len(),
            first: number(first),
            last: number(&last),
            first_cid: tokens.number()?,
        });
        Some(())
    }

    fn add_text(&mut self, code: &[u8], text: String) {
        // PDFBox ignores the texts of longer codes, but not their space.
        let value = number(code);
        if text == " " {
            self.space_code = Some(value);
        }
        if (1..=2).contains(&code.len()) {
            self.texts.insert((code.len(), value), text);
        }
    }

    pub(super) fn has_texts(&self) -> bool {
        !self.texts.is_empty()
    }

    /// The text of a one-byte code.
    pub(super) fn text_of_byte(&self, code: u32) -> Option<&str> {
        self.texts.get(&(1, code)).map(String::as_str)
    }

    /// The text of a code of one or two bytes.
    pub(super) fn text(&self, code: u32) -> Option<&str> {
        self.text_of_byte(code)
            .or_else(|| self.texts.get(&(2, code)).map(String::as_str))
    }

    /// The CID of a code, 0 if it has none.
    pub(super) fn cid(&self, code: u32) -> u32 {
        let has_cids = !self.cids.is_empty() || !self.cid_ranges.is_empty();
        if !has_cids && let Some(text) = self.text(code) {
            return text.chars().next().map_or(0, u32::from);
        }
        (1..=4)
            .filter_map(|length| self.cid_of(length, code))
            .find(|&cid| cid != 0)
            .unwrap_or(0)
    }

    fn cid_of(&self, code_length: usize, code: u32) -> Option<u32> {
        self.cids.get(&(code_length, code)).copied().or_else(|| {
            let range = self.cid_ranges.iter().find(|range| {
                range.code_length == code_length && (range.first..=range.last).contains(&code)
            })?;
            range.first_cid.checked_add(code - range.first)
        })
    }

    /// The next code of a text that is not empty, and its length in bytes. An invalid code has
    /// the length of the shortest one.
    pub(super) fn read_code(&self, bytes: &[u8]) -> (u32, usize) {
        let lengths = self.code_ranges.iter().map(|(first, _)| first.len());
        let shortest = lengths.clone().min().unwrap_or(2).max(1);
        let longest = lengths.max().unwrap_or(2);
        let length = (shortest..=longest)
            .find(|&length| bytes.get(..length).is_some_and(|code| self.is_valid(code)))
            .unwrap_or(shortest)
            .min(bytes.len());
        (number(&bytes[..length]), length)
    }

    fn is_valid(&self, code: &[u8]) -> bool {
        self.code_ranges.iter().any(|(first, last)| {
            first.len() == code.len()
                && last.len() == code.len()
                && (0..code.len()).all(|i| (first[i]..=last[i]).contains(&code[i]))
        })
    }
}

/// The big-endian number.
fn number(bytes: &[u8]) -> u32 {
    bytes
        .iter()
        .fold(0, |value, &byte| (value << 8) | u32::from(byte))
}

/// One or two bytes are a character, more are UTF-16. Nothing at all is U+0000, as in `PDFBox`.
fn decode_text(bytes: &[u8]) -> String {
    if bytes.len() <= 2 {
        return super::code_as_text(number(bytes));
    }
    let units: Vec<u16> = bytes
        .as_chunks()
        .0
        .iter()
        .map(|&pair| u16::from_be_bytes(pair))
        .collect();
    String::from_utf16_lossy(&units)
}

fn increment(bytes: &mut [u8]) {
    for byte in bytes.iter_mut().rev() {
        *byte = byte.wrapping_add(1);
        if *byte != 0 {
            break;
        }
    }
}

struct Tokens<'a> {
    rest: &'a [u8],
}

impl Tokens<'_> {
    fn next(&mut self) -> Option<Token> {
        loop {
            let (&first, rest) = self.rest.split_first()?;
            self.rest = rest;
            match first {
                b'%' => {
                    self.take_while(|byte| byte != b'\n' && byte != b'\r');
                }
                b'(' => {
                    self.take_while(|byte| byte != b')');
                    self.skip();
                }
                b'<' if self.rest.first() == Some(&b'<') => self.skip(),
                b'<' => {
                    let digits = self.take_while(|byte| byte != b'>');
                    self.skip();
                    return Some(Token::Bytes(decode_hex(&digits)));
                }
                b'[' => return Some(Token::ArrayStart),
                b']' => return Some(Token::ArrayEnd),
                b'/' => return Some(Token::Name(self.word(None))),
                b'>' => {}
                _ if first.is_ascii_whitespace() || first == 0 => {}
                b'0'..=b'9' => {
                    let digits = self.word(Some(first));
                    return Some(match digits.parse() {
                        Ok(number) => Token::Number(number),
                        Err(_) => Token::Operator(digits),
                    });
                }
                _ => return Some(Token::Operator(self.word(Some(first)))),
            }
        }
    }

    fn bytes(&mut self) -> Option<Vec<u8>> {
        match self.next()? {
            Token::Bytes(bytes) => Some(bytes),
            _ => None,
        }
    }

    fn number(&mut self) -> Option<u32> {
        match self.next()? {
            Token::Number(number) => Some(number),
            _ => None,
        }
    }

    fn skip(&mut self) {
        self.rest = self.rest.get(1..).unwrap_or_default();
    }

    /// The bytes up to the next white space or delimiter.
    fn word(&mut self, first: Option<u8>) -> String {
        let rest =
            self.take_while(|byte| !byte.is_ascii_whitespace() && !b"\0<>[](){}/%".contains(&byte));
        let bytes = first.into_iter().chain(rest);
        bytes.map(char::from).collect()
    }

    fn take_while(&mut self, condition: impl Fn(u8) -> bool) -> Vec<u8> {
        let end = self
            .rest
            .iter()
            .position(|&byte| !condition(byte))
            .unwrap_or(self.rest.len());
        let (taken, rest) = self.rest.split_at(end);
        self.rest = rest;
        taken.to_vec()
    }
}

fn decode_hex(digits: &[u8]) -> Vec<u8> {
    let values: Vec<u32> = digits
        .iter()
        .filter_map(|&digit| char::from(digit).to_digit(16))
        .collect();
    values
        .chunks(2)
        .filter_map(|pair| u8::try_from(pair[0] * 16 + pair.get(1).unwrap_or(&0)).ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAP: &[u8] = b"/CIDInit /ProcSet findresource begin begincmap
        /CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) >> def /CMapName /Test def
        1 begincodespacerange <0000> <FFFF> endcodespacerange
        2 beginbfchar <0003> <0020> <0004> <00660069> endbfchar
        2 beginbfrange <0010> <0012> <0041> <0020> <0021> [<0061> <00DF>] endbfrange
        1 begincidrange <0100> <01FF> 5 endcidrange endcmap";

    #[test]
    fn parses_texts_and_the_space() {
        let map = CharacterMap::parse(MAP).unwrap();
        assert_eq!(map.name, "Test");
        assert_eq!(map.space_code, Some(3));
        assert_eq!(map.text(4), Some("fi"));
        assert_eq!(map.text(0x12), Some("C"));
        assert_eq!(map.text(0x21), Some("ß"));
        assert_eq!(map.text(0x13), None);
        assert_eq!(map.text_of_byte(4), None);
    }

    #[test]
    fn reads_codes_and_maps_them_to_cids() {
        let map = CharacterMap::parse(MAP).unwrap();
        assert_eq!(map.read_code(&[1, 2, 3]), (0x102, 2));
        assert_eq!(map.read_code(&[7]), (7, 1));
        assert_eq!(map.cid(0x102), 7);
        assert_eq!(map.cid(3), 0);
        assert_eq!(CharacterMap::identity().cid(0x1234), 0x1234);
    }

    #[test]
    fn a_malformed_map_is_none() {
        assert!(CharacterMap::parse(b"1 beginbfchar <01> 5 endbfchar").is_none());
    }
}
