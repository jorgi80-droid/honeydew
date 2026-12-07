//! The mixer fader: the vertical slider's track and a rectangular cap instead of the round thumb, with a dB
//! scale beside the track (no level fill: the cap's position is the level).

use eframe::egui::{Align2, Pos2, Rect, Response, Shape, Stroke, Ui, pos2, vec2};

use super::slider::{HALO, HALO_PX, point, track, volume_position};
use super::{Control, Law, drag_control, hovered};
use crate::metrics::FontSize;
use crate::theme::Rgba;
use crate::ui::UiCtx;

/// The level value at unity gain (0 dB): the fader's reset value on a double tap.
pub const UNITY: f32 = 0.85312;
/// The cap's width in U, centred on the track: 0.75 U is 20 pt at 100 % (Suhina's 20 × 26 px cap).
pub const CAP_W: f32 = 0.75;
/// The cap's height in U: 0.975 U is 26 pt at 100 %. One size at every fader height.
const CAP_H: f32 = 0.975;

/// What a fader paints: its track and its cap.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Parts {
    track: Rect,
    /// The cap, 0.75 × 0.975 U, centred on the value.
    cap: Rect,
    /// The cap's centre marker: (cap width − 4 pt) × 5 pt, centred on the cap; its centre, not its
    /// edges, indicates the gain (Suhina's `fader_cap`).
    cap_marker: Rect,
}

/// The fader's parts in `rect` at value `v`; `t` and `u` in points, `px` is one device pixel in points.
fn parts(rect: Rect, v: f32, t: f32, u: f32, _px: f32) -> Parts {
    let track = track(rect, false, t, u);
    let cap = Rect::from_center_size(point(track, false, v), vec2(CAP_W * u, CAP_H * u));
    Parts {
        track,
        cap,
        cap_marker: Rect::from_center_size(cap.center(), vec2(cap.width() - 4.0, 5.0)),
    }
}

/// What of a fader's `rect` lies below its cap at the lowest value: room for a readout (#133), a sliver on a short one.
pub fn below_cap(rect: Rect, m: &crate::metrics::Metrics) -> Rect {
    rect.with_min_y(
        parts(rect, 0.0, m.t(), m.u(1.0), 1.0 / m.ppp())
            .cap
            .bottom(),
    )
}

/// The track of a fader in `rect`: its value runs up it from 0 at the bottom.
pub fn fader_track(rect: Rect, m: &crate::metrics::Metrics) -> Rect {
    parts(rect, 0.0, m.t(), m.u(1.0), 1.0 / m.ppp()).track
}

/// The dB marks of the fader scale, top to bottom: 0, −6, −12, −24 dB and −∞ (Suhina's `paint_fader`).
const SCALE_MARKS: [(f64, &str); 5] = [
    (0.0, "0"),
    (-6.0, "-6"),
    (-12.0, "-12"),
    (-24.0, "-24"),
    (f64::NEG_INFINITY, "−∞"),
];

/// One mark of the fader scale: its dB label and the y it sits at on the track.
#[derive(Clone, Copy, Debug, PartialEq)]
struct ScaleMark {
    label: &'static str,
    /// The tick's y, and the label's centre.
    y: f32,
    /// Whether the label is drawn: dropped when it would sit less than `label_h` under the last kept
    /// label (Suhina's rule, at the label's own height instead of its 10 pt for 8 px labels). The
    /// tick is always drawn.
    show_label: bool,
}

/// The scale's marks on `track`: 0 dB at 85 % of the track from the bottom, −6 at 70 %, −12 at 55 %,
/// −24 at 30 %, −∞ at the bottom (Suhina's `volume_position` law).
fn scale_marks(track: Rect, label_h: f32) -> [ScaleMark; 5] {
    let mut last_label_y = f32::NEG_INFINITY;
    SCALE_MARKS.map(|(db, label)| {
        let y = point(track, false, volume_position(db)).y;
        let show_label = y - last_label_y >= label_h;
        if show_label {
            last_label_y = y;
        }
        ScaleMark { label, y, show_label }
    })
}

/// The fader's dB scale in the column left of `track` ([`fader_track`]): a 1 pt tick at −∞, −24, −12, −6
/// and 0 dB (5 pt at 0 dB, 3 pt elsewhere, Suhina's lengths) and, right of the tick, the dB number in
/// 12 pt `text_hint` — Camila's uniform 12 pt, where Suhina's spec says 8 px mono. Labels that would
/// collide on a short fader are omitted, the ticks stay. Draws only; no input.
pub fn fader_scale(ui: &mut Ui, cx: &UiCtx, track: Rect) {
    let (m, colors) = (cx.m, &cx.theme.colors);
    let ink = colors.text_hint.to_color32();
    let font = m.font_id(FontSize::Pt12);
    let painter = ui.painter();
    let marks = scale_marks(track, font.size);
    // The labels share one right edge, 2 pt left of the track; the ticks share one right edge, 2 pt
    // left of the widest label, so both columns stay straight whatever the numbers read.
    let label_right = track.left() - 2.0;
    let widest = marks
        .iter()
        .map(|mark| {
            painter
                .layout_no_wrap(mark.label.to_owned(), font.clone(), ink)
                .size()
                .x
        })
        .fold(0.0, f32::max);
    let tick_right = label_right - widest - 2.0;
    for mark in marks {
        let y = mark.y.round() + 0.5;
        let len = if mark.label == "0" { 5.0 } else { 3.0 };
        painter.rect_filled(
            Rect::from_min_size(pos2(tick_right - len, y - 0.5), vec2(len, 1.0)),
            0.0,
            ink,
        );
        if mark.show_label {
            painter.text(
                pos2(label_right, y),
                Align2::RIGHT_CENTER,
                mark.label,
                font.clone(),
                ink,
            );
        }
    }
}

/// A fader in `c.rect` (no label or value strips): drags as a vertical slider, a double tap resets to `c.default`.
/// `display` is the value text of its drag bubble.
pub fn fader(
    ui: &mut Ui,
    cx: &UiCtx,
    c: &Control,
    value: &mut f32,
    display: impl Fn(f32) -> String,
) -> Response {
    let (m, colors) = (cx.m, &cx.theme.colors);
    let at = |v| parts(c.rect, v, m.t(), m.u(1.0), 1.0 / m.ppp());
    let len = at(0.0).track.height();
    let law = Law::Track {
        len,
        horizontal: false,
    };
    let (response, v) = drag_control(ui, cx, c, value, law, &display);
    let p = at(v);
    let painter = ui.painter();
    // Desktop hover, as the slider's.
    if hovered(ui, &response) {
        let halo = c.channel.gamma_multiply(HALO);
        painter.rect_filled(p.track.expand(HALO_PX / m.ppp()), 0.0, halo);
    }
    painter.rect_filled(p.track, 0.0, colors.control_fill.to_color32());
    // Suhina's fader cap (mixer_controls.rs `fader_cap`): a face in the channel colour with light
    // and dark trapezoid shoulders, a hairline outline, and a centre marker (dark rect + a 2 pt
    // line) whose centre indicates the gain. Its black shadow is NOT drawn (rule 2: no shadows;
    // the shadow was Suhina's own code, removed face-only, 1.2 audit), and every corner is
    // radius 0 (rule 1).
    let px = 1.0 / m.ppp();
    let face = Rgba::rgb(
        c.channel.r() as f32 / 255.0,
        c.channel.g() as f32 / 255.0,
        c.channel.b() as f32 / 255.0,
    );
    let base = colors.control_fill;
    let light = face.mix(colors.text_on(face), 0.32);
    let dark = base.mix(Rgba::rgb(0.0, 0.0, 0.0), 0.55);
    painter.rect_filled(p.cap, 0.0, face.to_color32());
    let inner = p.cap.shrink(1.0);
    let shoulder = 5.0;
    painter.add(Shape::convex_polygon(
        vec![
            inner.left_top(),
            inner.right_top(),
            Pos2::new(inner.right() - 2.0, inner.top() + shoulder),
            Pos2::new(inner.left() + 2.0, inner.top() + shoulder),
        ],
        light.to_color32(),
        Stroke::NONE,
    ));
    painter.add(Shape::convex_polygon(
        vec![
            Pos2::new(inner.left() + 2.0, inner.bottom() - shoulder),
            Pos2::new(inner.right() - 2.0, inner.bottom() - shoulder),
            inner.right_bottom(),
            inner.left_bottom(),
        ],
        dark.to_color32(),
        Stroke::NONE,
    ));
    painter.rect_stroke(p.cap, 0.0, Stroke::new(px, dark.to_color32()), eframe::egui::StrokeKind::Inside);
    painter.rect_filled(p.cap_marker, 0.0, dark.to_color32());
    painter.hline(
        p.cap_marker.shrink(1.0).x_range(),
        p.cap.center().y.round() + 0.5,
        Stroke::new(2.0, colors.text_on(dark).to_color32()),
    );
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-3
    }

    const U: f32 = 32.0;
    const T: f32 = 2.0;

    #[test]
    fn a_fader_has_one_cap_size_whatever_its_height() {
        // 8 U tall, 2.4 U wide (0.6 × the 4 U strip) at (10, 20).
        let rect = Rect::from_min_size(pos2(10.0, 20.0), vec2(2.4 * U, 8.0 * U));
        let p = parts(rect, 0.5, T, U, 1.0);
        // No shrink at either end: the slider's track is 3 t wide, inset 0.5 U top and bottom.
        let (top, bottom) = (20.0 + 0.5 * U, 20.0 + 8.0 * U - 0.5 * U);
        let cx = rect.center().x;
        assert_eq!(
            p.track,
            Rect::from_x_y_ranges(cx - 3.0..=cx + 3.0, top..=bottom)
        );
        // Cap 0.75 × 0.975 U on the value; the centre marker (cap width − 4 pt) × 5 pt.
        let at = p.track.center();
        assert_eq!(p.cap, Rect::from_center_size(at, vec2(0.75 * U, 0.975 * U)));
        assert_eq!(
            p.cap_marker,
            Rect::from_center_size(at, vec2(0.75 * U - 4.0, 5.0))
        );
    }

    #[test]
    fn a_short_fader_keeps_the_same_cap() {
        let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(2.4 * U, 4.0 * U));
        let p = parts(rect, 1.0, T, U, 1.0);
        assert_eq!(p.track.y_range(), 0.5 * U..=3.5 * U);
        assert_eq!(
            p.cap,
            Rect::from_center_size(pos2(1.2 * U, 0.5 * U), vec2(0.75 * U, 0.975 * U))
        );
    }

    #[test]
    fn the_cap_just_fits_inside_its_rect_at_both_ends() {
        // The track's 0.5 U inset is a hair more than the cap's 0.4875 U half-height.
        let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(2.4 * U, 6.0 * U));
        let top = parts(rect, 1.0, T, U, 1.0).cap;
        assert!(near(top.top(), 0.0125 * U));
        let bottom = parts(rect, 0.0, T, U, 1.0).cap;
        assert!(near(bottom.bottom(), 6.0 * U - 0.0125 * U));
    }

    #[test]
    fn the_scale_puts_0_db_at_85_percent_of_the_track() {
        let track = Rect::from_min_size(pos2(0.0, 0.0), vec2(4.0, 100.0));
        let marks = scale_marks(track, 12.0);
        // Fractions from the bottom: 0 dB 0.85, −6 0.70, −12 0.55, −24 0.30, −∞ 0.
        let frac = |mark: ScaleMark| (track.bottom() - mark.y) / track.height();
        assert!(near(frac(marks[0]), 0.85), "{:?}", marks[0]);
        assert!(near(frac(marks[1]), 0.70), "{:?}", marks[1]);
        assert!(near(frac(marks[2]), 0.55), "{:?}", marks[2]);
        assert!((frac(marks[3]) - 0.30).abs() < 0.01, "{:?}", marks[3]);
        assert!(near(frac(marks[4]), 0.0), "{:?}", marks[4]);
        assert_eq!(
            marks.map(|m| m.label),
            ["0", "-6", "-12", "-24", "−∞"]
        );
    }

    #[test]
    fn a_short_fader_drops_colliding_scale_labels_but_keeps_the_marks() {
        // 40 pt track, 12 pt labels: 0 dB at y 6, −6 at 12, −12 at 18, −24 at 27.97, −∞ at 40.
        let track = Rect::from_min_size(pos2(0.0, 0.0), vec2(4.0, 40.0));
        let marks = scale_marks(track, 12.0);
        assert_eq!(
            marks.map(|m| m.show_label),
            [true, false, true, false, true]
        );
        // Every mark still has its tick position.
        assert_eq!(marks.len(), 5);
    }

    #[test]
    fn a_tall_fader_shows_every_scale_label() {
        let track = Rect::from_min_size(pos2(0.0, 0.0), vec2(4.0, 200.0));
        let marks = scale_marks(track, 12.0);
        assert!(marks.iter().all(|m| m.show_label));
    }

    #[test]
    fn device_check_at_u_51() {
        // At 60 % scale and 510 dpi (ppp 510 / 192 with the desktop boost), U = 51 px and t = 4 px, and the cap's centre
        // marker is about 34 × 5 px: the cap is 0.75 U wide, so 38.25 − 4. The parts are measured in device pixels (px = 1).
        let m = crate::metrics::Metrics::from_pixels_per_point(510.0 / 192.0, 60);
        let (u, t) = (m.u_px(), (m.t() * m.ppp()).round());
        assert_eq!((u, t), (51.0, 4.0));
        let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(0.6 * 4.0 * u, 10.0 * u));
        let marker = parts(rect, UNITY, t, u, 1.0).cap_marker;
        assert_eq!(
            (marker.width().round(), marker.height().round()),
            (34.0, 5.0)
        );
    }
}
