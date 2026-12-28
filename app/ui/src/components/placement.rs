//! Where floating elements (menus, tooltips) go: beside their control, inside the window.

/// The least space between a floating element and the window's edge.
pub(super) const MARGIN: f64 = 8.0;

/// A box on the page, in CSS pixels from the window's top left corner.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Area {
    pub left: f64,
    pub top: f64,
    pub width: f64,
    pub height: f64,
}

impl Area {
    pub(super) fn of(element: &web_sys::Element) -> Self {
        let rect = element.get_bounding_client_rect();
        Self {
            left: rect.left(),
            top: rect.top(),
            width: rect.width(),
            height: rect.height(),
        }
    }
}

/// The window's width and height.
pub(super) fn window_size() -> Option<(f64, f64)> {
    let window = web_sys::window()?;
    let width = window.inner_width().ok()?.as_f64()?;
    Some((width, window.inner_height().ok()?.as_f64()?))
}

/// Moves something `width` wide that should start at `left` into a window of `window_width`.
pub(super) fn keep_inside(left: f64, width: f64, window_width: f64) -> f64 {
    left.min(window_width - MARGIN - width).max(MARGIN)
}

/// The top of something `height` high, `gap` below `anchor`, or above it if only there is room.
pub(super) fn beside(anchor: Area, height: f64, gap: f64, window_height: f64) -> f64 {
    let below = anchor.top + anchor.height + gap;
    let above = anchor.top - gap - height;
    if below + height > window_height - MARGIN && above >= MARGIN {
        above
    } else {
        below
    }
}

/// Where a menu of `size` goes for its control at `anchor`: its left, its top and its greatest
/// height. It opens towards the side with more room if it fits on neither.
pub(super) fn place_menu(
    anchor: Area,
    size: (f64, f64),
    window: (f64, f64),
    gap: f64,
) -> (f64, f64, f64) {
    let left = keep_inside(anchor.left, size.0, window.0);
    let top_below = anchor.top + anchor.height + gap;
    let room_below = window.1 - MARGIN - top_below;
    let room_above = anchor.top - gap - MARGIN;
    if size.1 <= room_below || room_below >= room_above {
        (left, top_below, room_below)
    } else {
        let height = size.1.min(room_above);
        (left, anchor.top - gap - height, room_above)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOW: (f64, f64) = (1000.0, 600.0);

    fn control(left: f64, top: f64) -> Area {
        Area {
            left,
            top,
            width: 100.0,
            height: 30.0,
        }
    }

    #[track_caller]
    fn assert_placed(found: (f64, f64, f64), expected: (f64, f64, f64)) {
        let distance = (found.0 - expected.0).abs()
            + (found.1 - expected.1).abs()
            + (found.2 - expected.2).abs();
        assert!(distance < 0.001, "{found:?} instead of {expected:?}");
    }

    #[test]
    fn a_menu_opens_below_its_control_and_stays_inside() {
        let size = (200.0, 300.0);
        let place = |left, top| place_menu(control(left, top), size, WINDOW, 6.0);
        assert_placed(place(50.0, 100.0), (50.0, 136.0, 456.0));
        assert_placed(place(950.0, 100.0), (792.0, 136.0, 456.0));
        assert_placed(place(50.0, 500.0), (50.0, 194.0, 486.0));
    }

    #[test]
    fn a_menu_too_high_for_both_sides_takes_the_roomier_one() {
        let size = (200.0, 2000.0);
        let place = |top| place_menu(control(50.0, top), size, WINDOW, 6.0);
        assert_placed(place(100.0), (50.0, 136.0, 456.0));
        assert_placed(place(400.0), (50.0, 8.0, 386.0));
    }

    #[test]
    fn a_hint_goes_above_only_without_room_below() {
        assert!((beside(control(0.0, 100.0), 20.0, 6.0, WINDOW.1) - 136.0).abs() < 0.001);
        assert!((beside(control(0.0, 560.0), 20.0, 6.0, WINDOW.1) - 534.0).abs() < 0.001);
    }
}
