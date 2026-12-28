//! Where values go on the drawing, in CSS pixels from its top left corner.

use std::fmt::Write;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Point {
    pub x: f64,
    pub y: f64,
}

/// An amount as a length to compute with.
#[expect(
    clippy::cast_precision_loss,
    reason = "a rounding error far below one pixel"
)]
pub(super) const fn amount(cents: i64) -> f64 {
    cents as f64
}

/// A small count as a number to compute with.
pub(super) fn count(items: usize) -> f64 {
    u32::try_from(items).map_or(f64::from(u32::MAX), f64::from)
}

/// Maps amounts to heights: `low` lies at `bottom`, `high` at `top`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct AmountScale {
    pub low: i64,
    pub high: i64,
    pub top: f64,
    pub bottom: f64,
}

impl AmountScale {
    pub(super) fn y(self, cents: i64) -> f64 {
        let range = amount(self.high) - amount(self.low);
        if range <= 0.0 {
            return self.bottom;
        }
        let share = (amount(cents) - amount(self.low)) / range;
        self.bottom - share * (self.bottom - self.top)
    }

    /// The height of zero, or the nearest edge if zero is out of range.
    pub(super) fn zero(self) -> f64 {
        self.y(0).clamp(self.top, self.bottom)
    }
}

/// Splits a width into equal slots, one per month.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Slots {
    pub left: f64,
    pub right: f64,
    pub count: usize,
}

impl Slots {
    pub(super) fn width(self) -> f64 {
        (self.right - self.left).max(0.0) / count(self.count.max(1))
    }

    pub(super) fn start(self, index: usize) -> f64 {
        self.left + self.width() * count(index)
    }

    pub(super) fn center(self, index: usize) -> f64 {
        self.start(index) + self.width() / 2.0
    }
}

/// A line through `points`, as the `d` of a path.
pub(super) fn line_path(points: &[Point]) -> String {
    let mut path = String::new();
    for (index, point) in points.iter().enumerate() {
        let command = if index == 0 { 'M' } else { 'L' };
        // Writing to a String cannot fail.
        let _ = write!(path, "{command}{:.2} {:.2}", point.x, point.y);
    }
    path
}

/// The area between two lines that run over the same range.
pub(super) fn area_path(upper: &[Point], lower: &[Point]) -> String {
    let outline: Vec<Point> = upper.iter().chain(lower.iter().rev()).copied().collect();
    if outline.is_empty() {
        return String::new();
    }
    line_path(&outline) + "Z"
}

/// The part of a line on one side of the zero line.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct SignRun {
    pub points: Vec<Point>,
    pub is_negative: bool,
}

impl SignRun {
    /// The area between the run and the zero line at height `zero`.
    pub(super) fn area(&self, zero: f64) -> String {
        let ends = [self.points.first(), self.points.last()];
        let base: Vec<Point> = ends
            .into_iter()
            .flatten()
            .map(|end| Point { x: end.x, y: zero })
            .collect();
        area_path(&self.points, &base)
    }
}

/// Splits a line where it crosses the zero line at height `zero`; the runs share the crossings.
pub(super) fn sign_runs(points: &[Point], zero: f64) -> Vec<SignRun> {
    let mut runs: Vec<SignRun> = Vec::new();
    for &point in points {
        let is_negative = point.y > zero;
        let Some(run) = runs.last_mut() else {
            runs.push(SignRun {
                points: vec![point],
                is_negative,
            });
            continue;
        };
        if run.is_negative == is_negative {
            run.points.push(point);
            continue;
        }
        let crossing = run.points.last().map_or(point, |&previous| {
            let share = (zero - previous.y) / (point.y - previous.y);
            Point {
                x: previous.x + share * (point.x - previous.x),
                y: zero,
            }
        });
        run.points.push(crossing);
        runs.push(SignRun {
            points: vec![crossing, point],
            is_negative,
        });
    }
    runs
}

/// A column from the baseline at height `base` to `end`, above or below it, rounded at the end.
pub(super) fn column_path(left: f64, width: f64, base: f64, end: f64) -> String {
    const RADIUS: f64 = 3.0;
    let height = (base - end).abs();
    if height <= 0.0 || width <= 0.0 {
        return String::new();
    }
    let radius = RADIUS.min(height).min(width / 2.0);
    let shoulder = if end < base {
        end + radius
    } else {
        end - radius
    };
    let right = left + width;
    format!(
        "M{left:.2} {base:.2}V{shoulder:.2}Q{left:.2} {end:.2} {:.2} {end:.2}H{:.2}\
         Q{right:.2} {end:.2} {right:.2} {shoulder:.2}V{base:.2}Z",
        left + radius,
        right - radius,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn at(x: f64, y: f64) -> Point {
        Point { x, y }
    }

    #[track_caller]
    fn assert_close(found: f64, expected: f64) {
        assert!((found - expected).abs() < 1e-9, "{found} != {expected}");
    }

    #[test]
    fn amounts_grow_upwards() {
        let scale = AmountScale {
            low: -100,
            high: 300,
            top: 10.0,
            bottom: 110.0,
        };
        assert_close(scale.y(300), 10.0);
        assert_close(scale.y(-100), 110.0);
        assert_close(scale.zero(), 85.0);
        // Zero out of range stays on the drawing.
        assert_close(AmountScale { low: 100, ..scale }.zero(), 110.0);
        // No range at all.
        assert_close(AmountScale { low: 300, ..scale }.y(300), 110.0);
    }

    #[test]
    fn slots_share_the_width_equally() {
        let slots = Slots {
            left: 40.0,
            right: 100.0,
            count: 3,
        };
        assert_close(slots.width(), 20.0);
        assert_close(slots.start(2), 80.0);
        assert_close(slots.center(0), 50.0);
        let too_narrow = Slots {
            right: 10.0,
            ..slots
        };
        assert_close(too_narrow.width(), 0.0);
    }

    #[test]
    fn a_line_is_split_where_it_crosses_zero() {
        let runs = sign_runs(&[at(0.0, 0.0), at(10.0, 20.0), at(20.0, 20.0)], 10.0);
        assert_eq!(
            runs,
            [
                SignRun {
                    points: vec![at(0.0, 0.0), at(5.0, 10.0)],
                    is_negative: false,
                },
                SignRun {
                    points: vec![at(5.0, 10.0), at(10.0, 20.0), at(20.0, 20.0)],
                    is_negative: true,
                },
            ]
        );
        assert_eq!(
            runs[0].area(10.0),
            "M0.00 0.00L5.00 10.00L5.00 10.00L0.00 10.00Z"
        );
        assert_eq!(sign_runs(&[], 10.0).len(), 0);
        // Touching zero is no crossing.
        assert_eq!(sign_runs(&[at(0.0, 0.0), at(1.0, 10.0)], 10.0).len(), 1);
    }

    #[test]
    fn a_column_is_rounded_at_its_end_and_empty_without_an_amount() {
        assert_eq!(
            column_path(0.0, 10.0, 50.0, 20.0),
            "M0.00 50.00V23.00Q0.00 20.00 3.00 20.00H7.00Q10.00 20.00 10.00 23.00V50.00Z"
        );
        // Below the baseline, and lower than the radius.
        assert_eq!(
            column_path(0.0, 10.0, 50.0, 51.0),
            "M0.00 50.00V50.00Q0.00 51.00 1.00 51.00H9.00Q10.00 51.00 10.00 50.00V50.00Z"
        );
        assert_eq!(column_path(0.0, 10.0, 50.0, 50.0), "");
    }

    #[test]
    fn an_area_goes_back_along_the_lower_line() {
        let path = area_path(&[at(0.0, 1.0), at(2.0, 1.0)], &[at(0.0, 5.0), at(2.0, 5.0)]);
        assert_eq!(path, "M0.00 1.00L2.00 1.00L2.00 5.00L0.00 5.00Z");
        assert_eq!(area_path(&[], &[]), "");
    }
}
