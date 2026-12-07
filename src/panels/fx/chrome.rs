//! The device panel's shared chrome, ported face-only from Suhina's detail view
//! (`crates/ui/src/detail/detail_view.rs` and `detail_view/parameters.rs` in the
//! Suhina package): the header, the power on-switch, the generated parameter list's
//! rows and the selected outline.
//!
//! Everything here is in points, as Suhina's are: a device panel is 260 pt wide
//! (its compact panel at most 168 pt tall under the header), panels sit 1 pt
//! apart, and the end of the chain is empty `window.background`.
//!
//! Token mapping to Honeydew's theme 9 ("Suhina Studio"): panel `panel.background`
//! is [`ThemeColors::module_fill`], the header `control.background` is
//! [`ThemeColors::control_fill`], the name `text.primary` is
//! [`ThemeColors::text`], the kind `text.hint` is [`ThemeColors::text_hint`],
//! a value `text.value` is [`ThemeColors::text_value`], and the selected outline
//! `selection` (gold) is [`ThemeColors::selection`].
//!
//! The card header itself is drawn by the rack (`src/ui/rack.rs`), not by the
//! panels: that is where [`paint_power`], [`header_rect`] and
//! [`selection_outline`] belong, once the rack is wired to them. Until then this
//! module is the port's single source for the numbers, and its unit tests pin
//! them.
//!
//! [`ThemeColors::module_fill`]: crate::theme::ThemeColors::module_fill
//! [`ThemeColors::control_fill`]: crate::theme::ThemeColors::control_fill
//! [`ThemeColors::text`]: crate::theme::ThemeColors::text
//! [`ThemeColors::text_hint`]: crate::theme::ThemeColors::text_hint
//! [`ThemeColors::text_value`]: crate::theme::ThemeColors::text_value
//! [`ThemeColors::selection`]: crate::theme::ThemeColors::selection

use std::f32::consts::FRAC_PI_2;

use eframe::egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2, pos2, vec2};

/// The header row's height, in points (`ROW` in Suhina's `kit/theme.rs`).
pub(crate) const HEADER_H: f32 = 20.0;
/// The header's and the body's padding, in points (`PAD`).
pub(crate) const HEADER_PAD: f32 = 6.0;
/// The on switch's side, in points (`ON_SWITCH` in `detail_view.rs`).
pub(crate) const ON_SWITCH: f32 = 11.0;
/// The power symbol's stroke width, in points (`paint_power`).
pub(crate) const POWER_STROKE: f32 = 1.4;
/// A generated parameter list's row height, in points: the default arm of
/// `parameter_height` in `detail_view/parameters.rs`. (The fallback name/value
/// rows with no control are 16 pt, `PARAM_ROW` in `detail_view.rs`.)
pub(crate) const PARAM_ROW: f32 = 24.0;
/// A compact panel's width, in points (`COMPACT_WIDTH`).
pub(crate) const PANEL_W: f32 = 260.0;
/// A compact panel's height under its header, at most, in points
/// (`COMPACT_HEIGHT`).
pub(crate) const PANEL_MAX_H: f32 = 168.0;
/// The gap between panels in a chain, in points.
pub(crate) const PANEL_GAP: f32 = 1.0;
/// The selected device's outline width, in points.
pub(crate) const SELECT_OUTLINE: f32 = 1.0;
/// The expand button's side, in points: two corners pointing out, left of what
/// the device is.
pub(crate) const EXPAND_BUTTON: f32 = 12.0;
/// A plug-in state row's height, in points (`PARAM_ROW` in `detail_view.rs`).
pub(crate) const PLUGIN_ROW_H: f32 = 16.0;
/// A plug-in button's size, in points (`BUTTON_WIDTH` × `BUTTON_HEIGHT`).
pub(crate) const PLUGIN_BUTTON: Vec2 = vec2(96.0, 18.0);
/// A device group's Mix value field's width, in points.
pub(crate) const GROUP_MIX_W: f32 = 62.0;
/// A device group's Gain value field's width, in points.
pub(crate) const GROUP_GAIN_W: f32 = 66.0;
/// A device group's branch row height, in points.
pub(crate) const BRANCH_ROW_H: f32 = 18.0;

/// The header row of panel `panel`: its full width, [`HEADER_H`] tall, at the
/// top.
pub(crate) fn header_rect(panel: Rect) -> Rect {
    Rect::from_min_size(panel.min, vec2(panel.width(), HEADER_H))
}

/// The body under panel `panel`'s header: [`HEADER_PAD`] in from the sides and
/// below the header, [`HEADER_PAD`] above the bottom edge.
pub(crate) fn body_rect(panel: Rect) -> Rect {
    Rect::from_min_max(
        pos2(
            panel.left() + HEADER_PAD,
            panel.top() + HEADER_H + HEADER_PAD,
        ),
        pos2(panel.right() - HEADER_PAD, panel.bottom() - HEADER_PAD),
    )
}

/// The on switch in header `header`: [`ON_SWITCH`] square, [`HEADER_PAD`] in
/// from the left, centred vertically.
pub(crate) fn switch_rect(header: Rect) -> Rect {
    Rect::from_min_size(
        pos2(header.left() + HEADER_PAD, header.center().y - ON_SWITCH / 2.0),
        Vec2::splat(ON_SWITCH),
    )
}

/// The `index`th generated parameter row (from 0) in `body`: [`PARAM_ROW`] tall,
/// the full body width.
pub(crate) fn param_row(body: Rect, index: usize) -> Rect {
    Rect::from_min_size(
        pos2(body.left(), body.top() + index as f32 * PARAM_ROW),
        vec2(body.width(), PARAM_ROW),
    )
}

/// The power symbol's ring in `rect`: a circle open 80° around the top
/// (straight up is −90°, y down), 24 steps, as Suhina's `paint_power` draws it.
/// The radius is half the smaller side less 0.75 pt, at least 1 pt.
pub(crate) fn power_ring(rect: Rect) -> Vec<Pos2> {
    let center = rect.center();
    let radius = (rect.width().min(rect.height()) / 2.0 - 0.75).max(1.0);
    // The ring, but for 80 degrees around the top.
    let (gap, steps) = (40f32.to_radians(), 24);
    let (from, to) = (-FRAC_PI_2 + gap, 3.0 * FRAC_PI_2 - gap);
    (0..=steps)
        .map(|i| {
            let angle = from + (to - from) * i as f32 / steps as f32;
            center + radius * vec2(angle.cos(), angle.sin())
        })
        .collect()
}

/// The power symbol's stroke in `rect`: from 0.5 pt above the ring's top down
/// into its centre, as Suhina's `paint_power` draws it.
pub(crate) fn power_stem(rect: Rect) -> [Pos2; 2] {
    let center = rect.center();
    let radius = (rect.width().min(rect.height()) / 2.0 - 0.75).max(1.0);
    [pos2(center.x, center.y - radius - 0.5), center]
}

/// The power symbol in `rect`, in `ink`: a ring open at the top and a stroke
/// from the top down into its middle. On: `text.primary` (the header's
/// `color`); off: `text.hint`. Ported verbatim from Suhina's `paint_power`.
pub(crate) fn paint_power(painter: &Painter, rect: Rect, ink: Color32) {
    let stroke = Stroke::new(POWER_STROKE, ink);
    painter.add(Shape::line(power_ring(rect), stroke));
    painter.line_segment(power_stem(rect), stroke);
}

/// The selected device's outline around panel `panel`, in `edge` (`selection`,
/// gold): [`SELECT_OUTLINE`] wide, inside the panel's edge, over everything the
/// panel draws.
pub(crate) fn selection_outline(painter: &Painter, panel: Rect, edge: Color32) {
    painter.rect_stroke(panel, 0.0, Stroke::new(SELECT_OUTLINE, edge), StrokeKind::Inside);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn the_header_switch_and_body_sit_where_suhina_puts_them() {
        let panel = Rect::from_min_size(pos2(10.0, 20.0), vec2(PANEL_W, 200.0));
        let header = header_rect(panel);
        assert_eq!(header, Rect::from_min_size(pos2(10.0, 20.0), vec2(260.0, 20.0)));
        let switch = switch_rect(header);
        assert_eq!(
            switch,
            Rect::from_min_size(pos2(16.0, 24.5), Vec2::splat(11.0))
        );
        let body = body_rect(panel);
        assert_eq!(
            body,
            Rect::from_min_max(pos2(16.0, 46.0), pos2(264.0, 214.0))
        );
        // Seven 24 pt rows fill the compact panel's 168 pt.
        assert_eq!(7.0 * PARAM_ROW, PANEL_MAX_H);
        assert_eq!(
            param_row(body, 6),
            Rect::from_min_size(pos2(16.0, 190.0), vec2(248.0, 24.0))
        );
    }

    #[test]
    fn the_power_ring_is_open_80_degrees_at_the_top() {
        // An 11 × 11 switch: radius 5.5 − 0.75 = 4.75.
        let rect = Rect::from_min_size(pos2(0.0, 0.0), Vec2::splat(ON_SWITCH));
        let ring = power_ring(rect);
        assert_eq!(ring.len(), 25);
        let c = rect.center();
        let at = |p: Pos2| (p - c).angle();
        // First point −50°, last 230° (atan2 reads it as −130°): the 80° gap is straight up.
        assert!(close(at(ring[0]).to_degrees(), -50.0), "{:?}", ring[0]);
        assert!(close(at(ring[24]).to_degrees(), -130.0), "{:?}", ring[24]);
        for p in &ring {
            assert!(close(p.distance(c), 4.75), "{p:?}");
        }
        // The stem runs from half a point above the ring's top to the centre.
        assert_eq!(power_stem(rect), [pos2(5.5, 0.25), pos2(5.5, 5.5)]);
    }

    #[test]
    fn a_tiny_switch_still_has_a_ring() {
        let rect = Rect::from_min_size(pos2(0.0, 0.0), Vec2::splat(1.0));
        let ring = power_ring(rect);
        assert_eq!(ring.len(), 25);
        for p in &ring {
            assert!(close(p.distance(rect.center()), 1.0), "{p:?}");
        }
    }
}
