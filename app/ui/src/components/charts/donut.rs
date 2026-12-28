//! A ring whose slices add up to a whole.

use super::geometry::{amount, count};
use leptos::prelude::*;
use std::f64::consts::{PI, TAU};

/// A slice with its CSS colour.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Slice {
    /// Positive; for slices of a spending, not of a balance.
    pub amount_cents: i64,
    pub color: String,
}

/// The side of the square the ring is drawn in; the style sheet decides how large it appears.
const SIZE: f64 = 180.0;
const OUTER: f64 = 88.0;
const INNER: f64 = 64.0;
/// Between two slices, so that similar colours stay apart.
const GAP: f64 = 2.0;

/// The ring, with `children` in its middle. It needs a legend beside it that names the slices
/// and does the same as a click on one: the ring is hidden from the keyboard and from screen
/// readers. `highlighted` is shared with that legend.
#[component]
pub fn Donut(
    #[prop(into)] slices: Signal<Vec<Slice>>,
    highlighted: RwSignal<Option<usize>>,
    #[prop(into)] on_select: Callback<usize>,
    children: Children,
) -> impl IntoView {
    let ring = move || {
        slices.with(|slices| {
            let amounts: Vec<i64> = slices.iter().map(|slice| slice.amount_cents).collect();
            arcs(&amounts)
                .into_iter()
                .zip(slices)
                .enumerate()
                .map(|(index, (arc, slice))| {
                    view! {
                        <path
                            class="donut-slice"
                            class:muted=move || {
                                highlighted.get().is_some_and(|other| other != index)
                            }
                            style=("--mark-color", slice.color.clone())
                            d=arc.path()
                            on:pointerenter=move |_| highlighted.set(Some(index))
                            on:pointerleave=move |_| highlighted.set(None)
                            on:click=move |_| on_select.run(index)
                        />
                    }
                })
                .collect_view()
        })
    };
    view! {
        <div class="donut">
            <svg viewBox=format!("0 0 {SIZE} {SIZE}") aria-hidden="true">
                {ring}
            </svg>
            <div class="donut-center">{children()}</div>
        </div>
    }
}

/// A piece of the ring, its angles clockwise from the top.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Arc {
    start: f64,
    end: f64,
}

/// The arcs of `amounts`, true to scale from the middle of one gap to the middle of the next. Only
/// an amount too small to be seen gets more than its share, at the cost of the others.
fn arcs(amounts: &[i64]) -> Vec<Arc> {
    const GAP_ANGLE: f64 = GAP / OUTER;
    const LEAST: f64 = GAP_ANGLE + 0.02;
    let shares: Vec<f64> = amounts
        .iter()
        .map(|&cents| amount(cents).max(0.0))
        .collect();
    let total: f64 = shares.iter().sum();
    if total <= 0.0 {
        return Vec::new();
    }
    if let [_] = shares[..] {
        return vec![Arc {
            start: 0.0,
            end: TAU,
        }];
    }
    let is_tiny = |share: f64| share / total * TAU < LEAST;
    let tiny = shares.iter().filter(|&&share| is_tiny(share)).count();
    let visible: f64 = shares.iter().filter(|&&share| !is_tiny(share)).sum();
    let room = TAU - count(tiny) * LEAST;
    let mut start = 0.0;
    shares
        .into_iter()
        .map(|share| {
            let angle = if is_tiny(share) {
                LEAST
            } else {
                share / visible * room
            };
            let arc = Arc {
                start: start + GAP_ANGLE / 2.0,
                end: start + angle - GAP_ANGLE / 2.0,
            };
            start += angle;
            arc
        })
        .collect()
}

impl Arc {
    fn path(self) -> String {
        // An SVG arc cannot be a whole circle, so that one consists of two halves.
        if self.end - self.start > TAU - 1e-6 {
            let middle = f64::midpoint(self.start, self.end);
            let half = |start, end| Self { start, end }.path();
            return half(self.start, middle) + &half(middle, self.end);
        }
        let large = i32::from(self.end - self.start > PI);
        let (from_x, from_y) = on_circle(OUTER, self.start);
        let (to_x, to_y) = on_circle(OUTER, self.end);
        let (back_x, back_y) = on_circle(INNER, self.end);
        let (home_x, home_y) = on_circle(INNER, self.start);
        format!(
            "M{from_x:.2} {from_y:.2}A{OUTER} {OUTER} 0 {large} 1 {to_x:.2} {to_y:.2}\
             L{back_x:.2} {back_y:.2}A{INNER} {INNER} 0 {large} 0 {home_x:.2} {home_y:.2}Z"
        )
    }
}

fn on_circle(radius: f64, angle: f64) -> (f64, f64) {
    let center = SIZE / 2.0;
    (center + radius * angle.sin(), center - radius * angle.cos())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The angle of an arc including its halves of the gaps beside it, as a share of the ring.
    fn share(arc: &Arc) -> f64 {
        (arc.end - arc.start + GAP / OUTER) / TAU
    }

    #[test]
    fn slices_are_true_to_scale() {
        let ring = arcs(&[63, 11, 8, 6, 4, 4, 2, 2]);
        for (arc, expected) in ring.iter().zip([0.63, 0.11, 0.08, 0.06, 0.04]) {
            assert!((share(arc) - expected).abs() < 1e-9);
        }
        assert!((ring.iter().map(share).sum::<f64>() - 1.0).abs() < 1e-9);
        assert!((ring[1].start - ring[0].end - GAP / OUTER).abs() < 1e-9);
    }

    #[test]
    fn a_tiny_slice_stays_visible_within_the_ring() {
        let ring = arcs(&[100_000_000, 1]);
        assert!(ring[1].end - ring[1].start >= 0.02 - 1e-9);
        assert!((ring.iter().map(share).sum::<f64>() - 1.0).abs() < 1e-9);
    }

    #[test]
    fn a_single_slice_is_a_whole_ring_and_nothing_is_none() {
        let ring = arcs(&[5]);
        assert_eq!(ring[0].path().matches('M').count(), 2);
        assert_eq!(arcs(&[]).len(), 0);
        assert_eq!(arcs(&[0, 0]).len(), 0);
    }

    #[test]
    fn an_arc_runs_clockwise_from_the_top() {
        let quarter = Arc {
            start: 0.0,
            end: PI / 2.0,
        };
        assert_eq!(
            quarter.path(),
            "M90.00 2.00A88 88 0 0 1 178.00 90.00L154.00 90.00A64 64 0 0 0 90.00 26.00Z"
        );
    }
}
