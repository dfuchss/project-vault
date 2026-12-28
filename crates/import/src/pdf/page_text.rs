use std::{cmp::Ordering, collections::HashMap};

use super::glyph::Glyph;

/// Collects the glyphs of a page: drops overprinted copies (some producers draw bold text twice)
/// and joins accents with their letters.
#[derive(Default)]
pub(super) struct PageText {
    glyphs: Vec<Glyph>,
    /// Where each text was already drawn.
    drawn: HashMap<String, Vec<(f32, f32)>>,
}

impl PageText {
    /// Adds a glyph unless the same text was already drawn at about the same place.
    pub(super) fn add_once(&mut self, glyph: Glyph) {
        if !self.is_drawn(&glyph) {
            self.add(glyph);
        }
    }

    pub(super) fn add(&mut self, mut glyph: Glyph) {
        if let Some(previous) = self.glyphs.last_mut() {
            if glyph.is_diacritic() && previous.overlaps(&glyph) {
                previous.merge_diacritic(&glyph);
                return;
            }
            if previous.is_diacritic() && glyph.overlaps(previous) {
                glyph.merge_diacritic(previous);
                self.glyphs.pop();
            }
        }
        self.glyphs.push(glyph);
    }

    /// Whether the glyph is a copy; if not, its place is remembered.
    #[expect(clippy::cast_precision_loss, reason = "a glyph has few characters")]
    fn is_drawn(&mut self, glyph: &Glyph) -> bool {
        let length = glyph.text.encode_utf16().count() as f32;
        let tolerance = glyph.on_page.width / length / 3.0;
        let is_near =
            |value: f32, center: f32| value >= center - tolerance && value < center + tolerance;
        let (x, y) = (glyph.on_page.x, glyph.on_page.y);
        let places = self.drawn.entry(glyph.text.clone()).or_default();
        let is_copy = places
            .iter()
            .any(|&(drawn_x, drawn_y)| is_near(drawn_x, x) && is_near(drawn_y, y));
        if !is_copy {
            places.push((x, y));
        }
        is_copy
    }

    /// The glyphs in reading order, without spaces that lie within the preceding glyph.
    pub(super) fn into_glyphs(self) -> Vec<Glyph> {
        let mut glyphs: Vec<Glyph> = Vec::with_capacity(self.glyphs.len());
        for glyph in merge_sort(self.glyphs) {
            let is_contained_space =
                glyph.text == " " && glyphs.last().is_some_and(|last| last.contains(&glyph));
            if !is_contained_space {
                glyphs.push(glyph);
            }
        }
        glyphs
    }
}

/// A stable sort by [`reading_order`]. The standard sort may panic with an order like this one,
/// which is not transitive.
fn merge_sort(mut glyphs: Vec<Glyph>) -> Vec<Glyph> {
    if glyphs.len() < 2 {
        return glyphs;
    }
    let right = merge_sort(glyphs.split_off(glyphs.len() / 2));
    let mut merged = Vec::with_capacity(glyphs.len() + right.len());
    let mut left = merge_sort(glyphs).into_iter().peekable();
    for glyph in right {
        while let Some(first) = left.next_if(|first| reading_order(first, &glyph).is_le()) {
            merged.push(first);
        }
        merged.push(glyph);
    }
    merged.extend(left);
    merged
}

/// From left to right for glyphs that overlap vertically, else from top to bottom.
fn reading_order(a: &Glyph, b: &Glyph) -> Ordering {
    let is_within =
        |glyph: &Glyph, other: &Glyph| glyph.y >= other.y - other.height && glyph.y <= other.y;
    a.direction.cmp(&b.direction).then_with(|| {
        let is_same_line = f64::from((a.y - b.y).abs()) < 0.1 || is_within(b, a) || is_within(a, b);
        if is_same_line {
            a.x.total_cmp(&b.x)
        } else {
            a.y.total_cmp(&b.y)
        }
    })
}
