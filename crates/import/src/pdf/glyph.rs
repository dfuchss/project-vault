use super::matrix::Matrix;

/// The visible area of a page.
#[derive(Debug, Clone, Copy)]
pub(super) struct PageArea {
    pub(super) left: f32,
    pub(super) bottom: f32,
    pub(super) width: f32,
    pub(super) height: f32,
    /// Clockwise, a multiple of 90 below 360.
    pub(super) rotation: u16,
}

/// A glyph on the page. The coordinates start at the top left of the page as seen in the reading
/// direction of the glyph.
#[derive(Debug, Clone)]
pub(super) struct Glyph {
    pub(super) text: String,
    pub(super) x: f32,
    pub(super) y: f32,
    pub(super) width: f32,
    pub(super) height: f32,
    /// The width of a space in this font, which only estimates the real one.
    pub(super) space_width: f32,
    /// The reading direction in degrees.
    pub(super) direction: u16,
    /// Position and width as seen in the orientation of the page.
    pub(super) on_page: OnPage,
    /// The widths of the characters of `text`.
    character_widths: Vec<f32>,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct OnPage {
    pub(super) x: f32,
    pub(super) y: f32,
    pub(super) width: f32,
}

/// The size of a glyph in display units.
#[derive(Debug, Clone, Copy)]
pub(super) struct GlyphSize {
    /// The x and y of the end of the glyph, relative to the page area.
    pub(super) end: (f32, f32),
    pub(super) advance: f32,
    pub(super) height: f32,
    pub(super) space_width: f32,
}

impl Glyph {
    /// `placement` maps the glyph to the page area.
    pub(super) fn new(text: String, placement: Matrix, size: GlyphSize, area: PageArea) -> Self {
        let direction = reading_direction(placement);
        let seen = position(placement, size.end, area, direction);
        Self {
            text,
            x: seen.x,
            y: seen.y,
            width: seen.width,
            height: size.height,
            space_width: size.space_width,
            direction,
            on_page: position(placement, size.end, area, area.rotation),
            character_widths: vec![size.advance],
        }
    }

    /// Whether this is an accent that belongs above or below another glyph.
    pub(super) fn is_diacritic(&self) -> bool {
        let mut characters = self.text.chars();
        let (Some(character), None) = (characters.next(), characters.next()) else {
            return false;
        };
        matches!(
            character,
            '^' | '`' | '¨' | '¯' | '´' | '¸' | '\u{2b0}'..='\u{36f}'
        )
    }

    /// Whether the glyphs overlap by more than a negligible part.
    pub(super) fn overlaps(&self, other: &Self) -> bool {
        let start = f64::from(self.x);
        let width = f64::from(self.width);
        let end = start + width;
        let other_start = f64::from(other.x);
        let other_end = other_start + f64::from(other.width);
        if other_end <= start
            || other_start >= end
            || other.y + other.height < self.y
            || other.y > self.y + self.height
        {
            return false;
        }
        if other_start > start && other_end > end {
            (end - other_start) / width > 0.15
        } else if other_start < start && other_end < end {
            (other_end - start) / width > 0.15
        } else {
            true
        }
    }

    pub(super) fn contains(&self, other: &Self) -> bool {
        self.x <= other.x
            && other.x + other.width <= self.x + self.width
            && self.y <= other.y
            && other.y + other.height <= self.y + self.height
    }

    /// Adds the accent to the character it is drawn over, as a combining character.
    pub(super) fn merge_diacritic(&mut self, diacritic: &Self) {
        let Some(accent) = diacritic.text.chars().next() else {
            return;
        };
        let accent_start = diacritic.x;
        let accent_end = accent_start + diacritic.character_widths[0];
        let mut characters: Vec<char> = self.text.chars().collect();
        let mut start = self.x;
        for index in 0..characters.len().min(self.character_widths.len()) {
            let width = self.character_widths[index];
            let end = start + width;
            let is_last = index + 1 == characters.len();
            if accent_start < start || accent_end <= end || is_last {
                let belongs_to_previous = index > 0
                    && accent_start < start
                    && accent_end <= end
                    && (accent_end - start) / width
                        < (start - accent_start) / self.character_widths[index - 1];
                let target = if belongs_to_previous {
                    index
                } else {
                    index + 1
                };
                characters.insert(target, combining(accent));
                self.character_widths.insert(target, 0.0);
                break;
            }
            start = end;
        }
        self.text = characters.into_iter().collect();
    }
}

/// The combining form of a spacing accent.
fn combining(accent: char) -> char {
    match accent {
        '`' | '\u{2cb}' => '\u{300}',
        '´' | '\u{2b9}' | '\u{2ca}' => '\u{301}',
        '^' | '\u{2c6}' => '\u{302}',
        '\u{2dc}' => '\u{303}',
        '¯' | '\u{2c9}' => '\u{304}',
        '\u{2d8}' => '\u{306}',
        '\u{2d9}' => '\u{307}',
        '¨' => '\u{308}',
        '\u{2da}' => '\u{30a}',
        '\u{2ba}' | '\u{2dd}' => '\u{30b}',
        '\u{2c7}' => '\u{30c}',
        '¸' => '\u{327}',
        '\u{2db}' => '\u{328}',
        other => other,
    }
}

fn reading_direction(placement: Matrix) -> u16 {
    let [scale_x, shear_y, shear_x, scale_y, _, _] = placement.0;
    let is_upright = shear_y.abs() < scale_x.abs() && shear_x.abs() < scale_y.abs();
    let is_sideways = scale_y.abs() < shear_x.abs() && scale_x.abs() < shear_y.abs();
    if is_upright && scale_x < 0.0 && scale_y < 0.0 {
        180
    } else if is_sideways && shear_y > 0.0 && shear_x < 0.0 {
        90
    } else if is_sideways && shear_y < 0.0 && shear_x > 0.0 {
        270
    } else {
        0
    }
}

/// Where the glyph is on the area, turned by `rotation`.
fn position(placement: Matrix, end: (f32, f32), area: PageArea, rotation: u16) -> OnPage {
    let (x, y) = (placement.x(), placement.y());
    let horizontal_width = (end.0 - x).abs();
    let vertical_width = (end.1 - y).abs();
    // The double differences look redundant but round like PDFBox.
    let (x, y, width) = match rotation {
        90 => (y, area.width - (area.width - x), vertical_width),
        180 => (
            area.width - x,
            area.height - (area.height - y),
            horizontal_width,
        ),
        270 => (area.height - y, area.width - x, vertical_width),
        _ => (x, area.height - y, horizontal_width),
    };
    OnPage { x, y, width }
}
