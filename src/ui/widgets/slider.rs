//! Vertical and horizontal sliders.
//! The horizontal one is the vertical one turned on its side: same strips, the track runs left to right.
//!
//! A horizontal slider's face is Suhina's field: a volume is a capsule ([`level_bar`]) filled from the left up
//! to the level with its value on it, a pan is a flat field with centre ticks and a thin bar along its bottom
//! ([`pan_field`]). The drag law, the ids and the parameters are untouched; only the face changed.

use eframe::egui::{Align2, Color32, Painter, Pos2, Rect, Response, Ui, pos2, vec2};

use super::{Control, Law, drag_control, growth, hovered, primary_down_on};
use crate::metrics::FontSize;
use crate::ui::UiCtx;

/// Alpha of the channel halo around the track while the slider is touched or hovered.
pub(super) const HALO: f32 = 0.4;
/// Width of that halo, in device pixels.
pub(super) const HALO_PX: f32 = 2.0;
/// A horizontal field's height (Suhina's `FIELD` = 16 pt), and the pan bar's thickness.
const FIELD_H: f32 = 20.0;
const PAN_BAR_H: f32 = 2.0;

/// Suhina's fader curve (`suhina_engine::model::automation::volume_position`): where a volume of `db`
/// decibels sits on the fader, 0 to 1. Silence and anything below the fader's lowest level is 0; above
/// +6 dB is 1. The knee is at 0.4 (fader position) / −18 dB: linear above it, a quadratic bend below.
pub fn volume_position(db: f64) -> f32 {
    const KNEE: f64 = 0.4;
    const SLOPE: f64 = 40.0;
    const BEND: f64 = 207.0;
    if db.is_nan() || db == f64::NEG_INFINITY {
        return 0.0;
    }
    let knee_db = SLOPE * (KNEE - 0.85);
    if db >= knee_db {
        return (db / SLOPE + 0.85).min(1.0) as f32;
    }
    let root = SLOPE * SLOPE + 4.0 * BEND * (knee_db - db);
    let u = (root.sqrt() - SLOPE) / (2.0 * BEND);
    (KNEE - u).max(0.0) as f32
}

/// A horizontal field: the drag track's x-range, [`FIELD_H`] tall at most, centred in the body.
fn field_rect(body: Rect, t: f32, u: f32) -> Rect {
    let track = track(body, true, t, u);
    let h = body.height().min(FIELD_H);
    Rect::from_center_size(
        pos2(track.center().x, body.center().y),
        vec2(track.width(), h),
    )
}

/// The value's inset from a level capsule's ends: a narrow field gives up its inset before its value is cut.
fn value_inset(width: f32) -> f32 {
    ((width - 32.0) / 2.0).clamp(2.0, 8.0)
}

/// The text's colour on the light fill, and on the dark track: the value crosses the fill's edge, and each
/// part keeps the ink that reads on what is under it.
fn split_ink(fill_end: f32, rect: Rect, dark: Color32, light: Color32) -> [(Rect, Color32); 2] {
    let (left, right) = (
        Rect::from_min_max(rect.min, pos2(fill_end, rect.bottom())),
        Rect::from_min_max(pos2(fill_end, rect.top()), rect.max),
    );
    [(left, dark), (right, light)]
}

/// The track: 3 t thick, centred across the body, inset 0.5 U from both ends of the body along it.
pub(super) fn track(body: Rect, horizontal: bool, t: f32, u: f32) -> Rect {
    let c = body.center();
    if horizontal {
        Rect::from_x_y_ranges(
            body.left() + 0.5 * u..=body.right() - 0.5 * u,
            c.y - 1.5 * t..=c.y + 1.5 * t,
        )
    } else {
        Rect::from_x_y_ranges(
            c.x - 1.5 * t..=c.x + 1.5 * t,
            body.top() + 0.5 * u..=body.bottom() - 0.5 * u,
        )
    }
}

/// The point at fraction `f` of the track's centre line, from its low end (bottom, or left when horizontal).
pub(super) fn point(track: Rect, horizontal: bool, f: f32) -> Pos2 {
    let c = track.center();
    if horizontal {
        Pos2::new(track.left() + f * track.width(), c.y)
    } else {
        Pos2::new(c.x, track.bottom() - f * track.height())
    }
}

/// The channel-coloured fill over the track: from the low end to the value, or from the middle when bipolar.
pub(super) fn fill(track: Rect, horizontal: bool, v: f32, bipolar: bool) -> Rect {
    let from = if bipolar { 0.5 } else { 0.0 };
    let half = if horizontal {
        vec2(0.0, track.height() / 2.0)
    } else {
        vec2(track.width() / 2.0, 0.0)
    };
    Rect::from_two_pos(point(track, horizontal, from), point(track, horizontal, v)).expand2(half)
}

/// Outer thumb radius: 4.5 t at rest, growing to 5.985 t at the far end. The inner disc is 2 t smaller.
fn thumb_radius(growth: f32, t: f32) -> f32 {
    (4.5 + 1.485 * growth) * t
}

/// The thumb's centre and outer radius at value `v`: it sits on the value and grows away from rest (the low end,
/// or the middle when bipolar).
fn thumb(track: Rect, horizontal: bool, v: f32, bipolar: bool, t: f32) -> (Pos2, f32) {
    (
        point(track, horizontal, v),
        thumb_radius(growth(v, bipolar), t),
    )
}

/// A vertical slider: label strip on top, optional value strip at the bottom, the track between.
pub fn v_slider(
    ui: &mut Ui,
    cx: &UiCtx,
    c: &Control,
    value: &mut f32,
    display: impl Fn(f32) -> String,
) -> Response {
    slider(ui, cx, c, value, display, false)
}

/// A horizontal slider: the strips of [`v_slider`], with the track running left to right.
pub fn h_slider(
    ui: &mut Ui,
    cx: &UiCtx,
    c: &Control,
    value: &mut f32,
    display: impl Fn(f32) -> String,
) -> Response {
    slider(ui, cx, c, value, display, true)
}

fn slider(
    ui: &mut Ui,
    cx: &UiCtx,
    c: &Control,
    value: &mut f32,
    display: impl Fn(f32) -> String,
    horizontal: bool,
) -> Response {
    let (m, colors) = (cx.m, &cx.theme.colors);
    let (_, body, _) = c.strips(m);
    let t = m.t();
    let track = track(body, horizontal, t, m.u(1.0));
    let len = if horizontal {
        track.width()
    } else {
        track.height()
    };
    let law = Law::Track { len, horizontal };
    let (response, v) = drag_control(ui, cx, c, value, law, &display);
    let painter = ui.painter();
    c.strip_texts(painter, m, v, display);

    if horizontal && c.flat.is_none() {
        level_or_pan_face(painter, m, colors, c, body, v, &display, &response, ui);
    } else {
        let (body_ink, ink) = match c.flat {
            Some(flat) => (flat, flat),
            None if c.disabled => (
                colors.control_fill.to_color32(),
                colors.menu_fill.to_color32(),
            ),
            None => (colors.control_fill.to_color32(), c.channel),
        };
        if primary_down_on(ui, &response) || hovered(ui, &response) {
            painter.rect_filled(
                track.expand(HALO_PX / m.ppp()),
                0.0,
                c.channel.gamma_multiply(HALO),
            );
        }
        painter.rect_filled(track, 0.0, body_ink);
        painter.rect_filled(fill(track, horizontal, v, c.bipolar), 0.0, ink);
        let (center, r) = thumb(track, horizontal, v, c.bipolar, t);
        painter.circle_filled(center, r, body_ink);
        painter.circle_filled(center, r - 2.0 * t, ink);
    }
    response
}

/// A horizontal slider's Suhina face: a volume is a capsule filled from the left with its value on it
/// (Suhina's `level_bar`), a pan a flat field with centre ticks and a thin bar along its bottom (Suhina's
/// `pan_field`). The value's text comes from the control's display law.
#[allow(clippy::too_many_arguments)]
fn level_or_pan_face(
    painter: &Painter,
    m: &crate::metrics::Metrics,
    colors: &crate::theme::ThemeColors,
    c: &Control,
    body: Rect,
    v: f32,
    display: &dyn Fn(f32) -> String,
    response: &Response,
    ui: &Ui,
) {
    let t = m.t();
    let field = field_rect(body, t, m.u(1.0));
    let track_ink = colors.control_fill.to_color32();
    let fill_ink = if c.disabled {
        colors.menu_fill.to_color32()
    } else {
        colors.control_selected.to_color32()
    };
    let font = m.font_id(FontSize::Pt16);
    if primary_down_on(ui, response) || hovered(ui, response) {
        painter.rect_filled(
            field.expand(HALO_PX / m.ppp()),
            if c.bipolar { 0.0 } else { field.height() / 2.0 },
            c.channel.gamma_multiply(HALO),
        );
    }
    if c.bipolar {
        // Pan: a flat field in the pan background, centre ticks 2 pt tall at its top and bottom in the
        // pan-centre ink, a thin bar along its bottom from the centre to the value in the selected-control
        // fill, the value centred on it.
        painter.rect_filled(field, 0.0, colors.pan_background.to_color32());
        let tick_ink = if c.disabled {
            fill_ink
        } else {
            colors.pan_center.to_color32()
        };
        let cx = field.center().x.round() - 0.5;
        let tick = Rect::from_x_y_ranges(cx - t / 2.0..=cx + t / 2.0, field.top()..=field.top() + 2.0);
        painter.rect_filled(tick, 0.0, tick_ink);
        let tick = Rect::from_x_y_ranges(
            cx - t / 2.0..=cx + t / 2.0,
            field.bottom() - 2.0..=field.bottom(),
        );
        painter.rect_filled(tick, 0.0, tick_ink);
        let to = field.center().x + field.width() / 2.0 * (v - 0.5) * 2.0;
        let bar = Rect::from_min_max(
            pos2(cx.min(to), field.bottom() - PAN_BAR_H),
            pos2(cx.max(to), field.bottom()),
        );
        painter.rect_filled(bar, 0.0, fill_ink);
        painter.text(
            field.center(),
            Align2::CENTER_CENTER,
            display(v),
            font,
            colors.text.to_color32(),
        );
        return;
    }
    // Volume: a capsule as tall as the field, filled from the left to the value's place on the fader curve,
    // the value right-aligned on it, dark where it sits on the fill and light where it does not.
    let frac = c.fill_map.map_or(v, |f| f(v)).clamp(0.0, 1.0);
    let radius = field.height() / 2.0;
    painter.rect_filled(field, radius, track_ink);
    let fill_end = field.left() + field.width() * frac;
    if frac > 0.0 {
        let clipped = painter.with_clip_rect(field);
        clipped.rect_filled(
            Rect::from_x_y_ranges(field.left()..=fill_end, field.y_range()),
            0.0,
            fill_ink,
        );
    }
    let inset = value_inset(field.width());
    let text_rect = field.shrink2(vec2(inset, 0.0));
    if c.disabled {
        painter.text(
            text_rect.right_center(),
            Align2::RIGHT_CENTER,
            display(v),
            font,
            colors.text.to_color32(),
        );
        return;
    }
    for (clip, ink) in split_ink(
        fill_end,
        text_rect,
        colors.background.to_color32(),
        colors.text.to_color32(),
    ) {
        if clip.width() <= 0.0 {
            continue;
        }
        painter
            .with_clip_rect(clip)
            .text(
                text_rect.right_center(),
                Align2::RIGHT_CENTER,
                display(v),
                font.clone(),
                ink,
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::pos2;

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-3
    }

    fn rect(x0: f32, y0: f32, x1: f32, y1: f32) -> Rect {
        Rect::from_min_max(pos2(x0, y0), pos2(x1, y1))
    }

    #[test]
    fn instrument_spec_check_at_u_85() {
        // U = 85 px (t = 6): track 18 × 126 px, thumb 27 / 15 px at rest.
        let body = rect(0.0, 0.0, 100.0, 126.0 + 85.0);
        let tr = track(body, false, 6.0, 85.0);
        assert_eq!(tr, rect(41.0, 42.5, 59.0, 168.5));
        assert_eq!(thumb_radius(0.0, 6.0), 27.0);
        assert_eq!(thumb_radius(0.0, 6.0) - 2.0 * 6.0, 15.0);
        // Turned on its side.
        let body = rect(0.0, 0.0, 126.0 + 85.0, 100.0);
        assert_eq!(track(body, true, 6.0, 85.0), rect(42.5, 41.0, 168.5, 59.0));
    }

    #[test]
    fn volume_position_is_suhinas_fader_curve() {
        // Silence and below the lowest level are 0; +6 dB is 1; 0 dB sits at 0.85.
        assert_eq!(volume_position(f64::NEG_INFINITY), 0.0);
        assert_eq!(volume_position(-70.0), 0.0);
        assert!(near(volume_position(6.0), 1.0));
        assert!(near(volume_position(0.0), 0.85));
        // The knee is at −18 dB (0.4): just above it the line, just below it the bend.
        assert!(near(volume_position(-18.0), 0.4));
        assert!(near(volume_position(-17.0), 0.425));
        assert!(volume_position(-19.0) < 0.4 && volume_position(-19.0) > 0.35);
    }

    #[test]
    fn a_horizontal_field_is_20_pt_tall_and_inset_half_a_u() {
        // The body is the level leaf: 6 U wide, a row tall.
        let body = rect(0.0, 0.0, 6.0 * 32.0, 64.0);
        assert_eq!(
            field_rect(body, 2.0, 32.0),
            rect(16.0, 22.0, 176.0, 42.0)
        );
        // A short body keeps its own height.
        let body = rect(0.0, 0.0, 100.0, 10.0);
        assert_eq!(field_rect(body, 2.0, 32.0), rect(16.0, 0.0, 84.0, 10.0));
    }

    #[test]
    fn thumb_grows_to_5_985_t_at_the_far_end() {
        assert!(near(thumb_radius(1.0, 6.0), 5.985 * 6.0));
        assert!(near(thumb_radius(0.5, 2.0), (4.5 + 1.485 / 2.0) * 2.0));
    }

    #[test]
    fn bipolar_thumbs_grow_symmetrically_from_the_middle() {
        let t = 2.0;
        for (tr, horizontal) in [
            (rect(0.0, 0.0, 4.0, 100.0), false),
            (rect(0.0, 0.0, 100.0, 4.0), true),
        ] {
            let at = |v| thumb(tr, horizontal, v, true, t);
            // At rest in the middle: 4.5 t.
            assert_eq!(at(0.5), (point(tr, horizontal, 0.5), 9.0));
            // A quarter of the range either side: half the growth, the same both ways.
            let (lo, hi) = (at(0.25), at(0.75));
            let half = (4.5 + 1.485 / 2.0) * t;
            assert!(near(lo.1, half) && near(hi.1, half), "{lo:?} {hi:?}");
            assert_eq!(lo.0, point(tr, horizontal, 0.25));
            assert_eq!(hi.0, point(tr, horizontal, 0.75));
            // Full size at both ends.
            assert!(near(at(0.0).1, 5.985 * t) && near(at(1.0).1, 5.985 * t));
            // Unipolar for contrast: rest at the low end, a quarter of the growth at 0.25.
            let (_, r) = thumb(tr, horizontal, 0.25, false, t);
            assert!(near(r, (4.5 + 1.485 / 4.0) * t), "{r}");
            assert_eq!(thumb(tr, horizontal, 0.0, false, t).1, 9.0);
        }
    }

    #[test]
    fn the_thumb_sits_at_the_value_from_the_low_end() {
        let tr = rect(0.0, 0.0, 4.0, 100.0);
        assert_eq!(point(tr, false, 0.0), pos2(2.0, 100.0));
        assert_eq!(point(tr, false, 0.25), pos2(2.0, 75.0));
        assert_eq!(point(tr, false, 1.0), pos2(2.0, 0.0));
        let tr = rect(0.0, 0.0, 100.0, 4.0);
        assert_eq!(point(tr, true, 0.0), pos2(0.0, 2.0));
        assert_eq!(point(tr, true, 0.25), pos2(25.0, 2.0));
        assert_eq!(point(tr, true, 1.0), pos2(100.0, 2.0));
    }

    #[test]
    fn unipolar_fill_runs_from_the_low_end_to_the_value() {
        let tr = rect(0.0, 0.0, 4.0, 100.0);
        assert_eq!(fill(tr, false, 0.25, false), rect(0.0, 75.0, 4.0, 100.0));
        assert_eq!(fill(tr, false, 1.0, false), tr);
        assert_eq!(fill(tr, false, 0.0, false).height(), 0.0);
        let tr = rect(0.0, 0.0, 100.0, 4.0);
        assert_eq!(fill(tr, true, 0.25, false), rect(0.0, 0.0, 25.0, 4.0));
    }

    #[test]
    fn bipolar_fill_runs_from_the_middle_to_the_value() {
        let tr = rect(0.0, 0.0, 4.0, 100.0);
        assert_eq!(fill(tr, false, 0.25, true), rect(0.0, 50.0, 4.0, 75.0));
        assert_eq!(fill(tr, false, 0.75, true), rect(0.0, 25.0, 4.0, 50.0));
        assert_eq!(fill(tr, false, 0.5, true).height(), 0.0);
        let tr = rect(0.0, 0.0, 100.0, 4.0);
        assert_eq!(fill(tr, true, 0.25, true), rect(25.0, 0.0, 50.0, 4.0));
        assert_eq!(fill(tr, true, 1.0, true), rect(50.0, 0.0, 100.0, 4.0));
    }
}
