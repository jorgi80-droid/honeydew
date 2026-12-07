//! Fade handles on playlist audio clips (a Honeydew addition, #216 and #148, 0.5.6).
//!
//! A fade is the clip's own VOL envelope (`PointKey::Envelope(0)`, the audio clip editor's VOL lane), so a song keeps
//! no new data and FL Studio Mobile plays it: a fade-in is a point at 0 on the window's first content tick and the next
//! point, a fade-out a point at 0 on its last and the point before. Only a clip whose window plays inside one loop pass
//! takes fades (as the third handle's clips, [`super::scalable`]): a looping one would repeat them with the loop.
//!
//! - **Look** ([`paint`]): over each fade of every clip, a 1 pt line in the clip's waveform ink through every VOL
//!   point in the fade's range, from the clip box's bottom corner (the fade's 0 end) to its value's height where
//!   the fade ends.
//! - **Handles** ([`handles`]): only on the selected clip while its start and end handles show (not on a group, a
//!   quiet selection or a box under 2 × 1.2 U), drawn over the selection: at each top corner a `text` disc 0.3 U in
//!   radius with a device pixel of `menuFill` α 0.3 round it, centred on the box's top edge at the fade's end, held
//!   0.3 U inside the box.
//! - **Touch.** A handle's zone is 1.5 U wide about its disc, inside the box's sides, from 0.75 U above the box's top
//!   to 0.6 U below it. It takes a touch-down anywhere in the grid before anything else, the clip above or the empty
//!   track space there and the selected clip's body and start and end handles included (the nearest disc's where two
//!   meet, [`hit`]), and the floating row keeps clear of it. A tap or a long press there is the clip's; a move (out of
//!   the calm zone) drags the handle, the selection left as it was.
//! - **Why** (0.5.6, on a phone a drag there resized or moved the clip): at 0.14 U the discs were
//!   barely visible, and their zones, inside the box under the top edge, were too small for a finger aimed at a disc
//!   on the edge: a touch a little low or beside it moved the clip or trimmed it with the start handle, and one above the
//!   edge landed on the track above. Above the top edge no move or resize of the clip starts, so the zone reaches up
//!   there; on the selected clip only, a drag on any other clip still moves it from anywhere on its body.
//! - **Drag** ([`dragged`]): the fade's length moves with the finger (in for the left handle, out for the right), in
//!   whole ticks without snapping, from 0 up to what the other fade leaves of the window. Its edit is ongoing, and one
//!   final edit (one undo step) at the release if it changed; a pinch puts it back, an edit from outside (an undo) ends
//!   it.
//! - **Points.** The old fades' 0 ends go first. A fade-in removes the points over it and runs from 0 at the window's
//!   start to the curve's value where it ends (the slot's Level without an envelope); a fade-out likewise down to 0 at
//!   the window's end. A fade-out alone also keeps a point on the start at the curve's value (a play from there must not
//!   keep the 0 the last one ended on). With neither fade and every point at the slot's Level, the envelope goes.
//!
//! - **Shapes.** Each fade also has a shape ([`FadeShape`], Suhina's six, stored per clip in `HDFd`,
//!   [`ClipFileState::fade_shapes`]): the line follows the shape's gain between the fade's two end points instead of
//!   the straight line between them, sampled every 2 screen points (Suhina's `fade_line`). The shape is heard as
//!   well as drawn: the envelope keeps no shape per point, so a bent fade's VOL points are sampled along the curve,
//!   one per sixteenth of the fade ([`resample_side`]), and the envelope's straight lines between them play the
//!   curve; setting the shape back to Linear drops the samples again. A right click on a fade handle chooses the
//!   shape ([`super::Clips::fade_menu`]).
//! - **Bend.** Each fade also has a bend ([`FadeCurve::curve`], −1 … +1, 0 the shape exactly, stored per clip in
//!   `HDFd`, [`ClipFileState::fade_curves`]): the dot (Ø7 pt, on the line half-way through a fade at least 21 pt
//!   wide) sits where the bend is, and a vertical drag on it bends the curve — up starts it faster, down slower —
//!   the line following through [`FadeCurve::through`] ([`curve_at`], Suhina's `Gesture::FadeCurve`). Its touch zone
//!   is a 1 U square about the dot, inside the clip box, and comes before the length handle's zone where they meet
//!   ([`curve_hit`]); a tap or a long press there is the clip's, as a length handle's is. Its edit is ongoing, and one
//!   final edit (one undo step) at the release if it changed; a pinch puts it back, an edit from outside (an undo)
//!   ends it. The bend is heard as well as drawn, like the shape: dragging it re-samples the fade's VOL points
//!   along the bent curve ([`resample_side`]).

use eframe::egui::{self, Color32, Id, Painter, Pos2, Rect, Shape, Stroke, pos2};
use honeydew_audio::drums::LEVEL;

use super::{ClipRef, Clips, FRAME_A, TimeAxis, Touch, end_tick, find, find_mut, wrap};
use crate::song::points::{self, Point, PointKey, raw};
use crate::song::{Clip, FadeCurve, FadeShape, PPQ};
use crate::theme::Rgba;
use crate::ui::views::AppCtx;
use crate::ui::{UiCtx, primary_down_live};

/// The envelope a fade lives on: VOL, the slot's Level.
const VOL: PointKey = PointKey::Envelope(0);
/// A handle's disc radius, and the least inset of its centre from the clip box's side, in U.
const DISC: [f32; 2] = [0.3, 0.3];
/// A handle's touch zone, inside the clip box's sides: this wide about the disc, and from this far above the box's top
/// to this far below it, in U.
const ZONE: [f32; 3] = [1.5, 0.75, 0.6];
/// The handles show on a clip box at least this wide and tall, in U.
const MIN_BOX: [f32; 2] = [2.0, 1.2];

/// Which fade, by its handle: the top-left corner's or the top-right's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Side {
    In,
    Out,
}

/// Most points a fade's line is drawn with, however wide the fade is on screen (Suhina's `FADE_LINE_POINTS`).
pub(super) const FADE_LINE_POINTS: usize = 256;
/// A curve handle's touch zone, a square about its dot, in U: a finger's width, as the length handles' zone is.
const CURVE_ZONE: f32 = 1.0;
/// The least fade width, in points, that shows a curve handle (Suhina's `CURVE_HANDLE_MIN_FADE`).
const CURVE_HANDLE_MIN_FADE: f32 = 21.0;
/// A curve handle's diameter, in points (Suhina's `CURVE_HANDLE`).
const CURVE_HANDLE_D: f32 = 7.0;

/// What a fade shape is called in its menu (Suhina's `shape_label`).
pub(super) fn shape_label(shape: FadeShape) -> &'static str {
    match shape {
        FadeShape::Linear => "Linear",
        FadeShape::EqualPower => "Equal power",
        FadeShape::Fast => "Fast",
        FadeShape::Slow => "Slow",
        FadeShape::SCurve => "S-curve",
        FadeShape::Cosine => "Cosine",
    }
}

/// `clip`'s `side` fade's shape: `Linear` unless its `HDFd` names another.
pub(super) fn shape(clip: &Clip, side: Side) -> FadeShape {
    clip.file.fade_shapes[match side {
        Side::In => 0,
        Side::Out => 1,
    }]
}

/// `clip`'s `side` fade's curve: its shape, bent by its stored bend.
pub(super) fn curve(clip: &Clip, side: Side) -> FadeCurve {
    FadeCurve {
        shape: shape(clip, side),
        curve: bend(clip, side),
    }
}

/// `clip`'s `side` fade's bend, −1 … +1 (0 the shape exactly), from its `HDFd`.
pub(super) fn bend(clip: &Clip, side: Side) -> f64 {
    clip.file.fade_curves[match side {
        Side::In => 0,
        Side::Out => 1,
    }]
}

/// Sets `clip`'s `side` fade's bend, clamped to −1 … +1 and rounded to the thousandths the `HDFd` stores.
/// Whether it changed. A change re-samples the fade's VOL points along the bent curve, so the bend is heard
/// as well as drawn ([`resample`]).
pub(super) fn set_curve(clip: &mut Clip, side: Side, curve: f64) -> bool {
    let curve = (curve.clamp(-1.0, 1.0) * 1000.0).round() / 1000.0;
    let (old, changed) = {
        let slot = &mut clip.file.fade_curves[match side {
            Side::In => 0,
            Side::Out => 1,
        }];
        let old = *slot;
        let changed = old != curve;
        *slot = curve;
        (old, changed)
    };
    if changed {
        resample(
            clip,
            side,
            FadeCurve {
                shape: shape(clip, side),
                curve: old,
            },
            curve(clip, side),
        );
    }
    changed
}

/// The bend that puts a fade's curve handle at height `y` over the clip box's `bottom`, the fade's line `span`
/// points tall: the handle sits on the line half-way through the fade, so it follows the pointer up and down until
/// the bend reaches −1 or +1 (Suhina's `curve_at`, over the line's span, not the box).
fn curve_at(shape: FadeShape, bottom: f32, span: f32, y: f32) -> f64 {
    let gain = if span > 0.0 { f64::from((bottom - y) / span) } else { f64::NAN };
    FadeCurve::through(shape, gain)
}

/// What a curve handle's drag needs of the clip box it was pressed on: the box's bottom, and the fade line's height
/// over it, in points (its loud end's value over the box).
#[derive(Clone, Copy, Debug)]
pub(super) struct CurveGeom {
    pub bottom: f32,
    pub span: f32,
}

/// A press on a curve handle: the fade, the geometry its drag bends with, and the pointer's offset below the
/// handle's centre.
#[derive(Clone, Copy, Debug)]
pub(super) struct CurvePress {
    pub side: Side,
    pub geom: CurveGeom,
    pub grab: f32,
}

/// Sets `clip`'s `side` fade's shape. Whether it changed. A change re-samples the fade's VOL points along the
/// new curve — a bent shape is heard as well as drawn, and a return to Linear drops the samples again
/// ([`resample`]).
pub(super) fn set_shape(clip: &mut Clip, side: Side, shape: FadeShape) -> bool {
    let (old, changed) = {
        let slot = &mut clip.file.fade_shapes[match side {
            Side::In => 0,
            Side::Out => 1,
        }];
        let old = *slot;
        let changed = old != shape;
        *slot = shape;
        (old, changed)
    };
    if changed {
        resample(
            clip,
            side,
            FadeCurve {
                shape: old,
                curve: bend(clip, side),
            },
            curve(clip, side),
        );
    }
    changed
}

/// The points of one fade's line over the clip box `b`, `axis` placing its song ticks: from its 0 end to its loud
/// end's value `v`, following `curve` — sampled every 2 screen points, at most [`FADE_LINE_POINTS`] (Suhina's
/// `fade_line`, over the clip box's full height, as [`paint`] maps values). The fade runs over content ticks
/// `a..=c` of the window starting at `s`; `out` falls to silence at `c`, an in rises from it at `a`.
fn curve_points(
    clip: &Clip,
    b: Rect,
    axis: TimeAxis,
    s: u32,
    a: u32,
    c: u32,
    v: u16,
    curve: FadeCurve,
    out: bool,
) -> Vec<Pos2> {
    let x = |tick: u32| axis.x(f64::from(clip.start_tick) + f64::from(tick - s));
    let (left, right) = (x(a), x(c));
    let width = (right - left).max(0.0);
    let steps = ((width / 2.0).ceil() as usize).clamp(1, FADE_LINE_POINTS - 1);
    let bottom = b.bottom();
    let span = f32::from(v) / 65535.0 * b.height();
    (0..=steps)
        .map(|i| {
            let along = i as f64 / steps as f64;
            let t = if out { 1.0 - along } else { along };
            let tick = a + ((f64::from(c - a) * along).round() as u32);
            pos2(x(tick), bottom - curve.gain(t) as f32 * span)
        })
        .collect()
}

/// A fade handle's drag.
pub(super) struct FadeDrag {
    r: ClipRef,
    side: Side,
    /// The song tick under the press.
    from: f64,
    /// The clip as the drag found it.
    orig: Clip,
    /// The VOL points it last left: anything else means the song changed under it (an undo), which ends it.
    last: Vec<Point>,
    /// It made an ongoing edit, so its release makes the final one.
    edited: bool,
}

/// The content ticks [s, e] of `clip`'s window and its slot's Level as stored, when it takes fades: an audio clip (a
/// `CLSm` slot) whose window ends inside the loop pass it starts in.
fn window(clip: &Clip) -> Option<(u32, u32, u16)> {
    let level = raw(clip.file.sample.as_deref()?.params[LEVEL]);
    let lp = clip.loop_ticks()?;
    let s = wrap(clip.offset_beats, clip.loop_len_beats) * f64::from(PPQ);
    let e = (s + clip.visible_ticks() + 1e-6).floor();
    (e <= lp && e > s.round()).then(|| (s.round() as u32, e as u32, level))
}

/// `clip`'s two fade curves, [in, out].
fn curves(clip: &Clip) -> [FadeCurve; 2] {
    [curve(clip, Side::In), curve(clip, Side::Out)]
}

/// Whether the points `i..=j` sit on `curve`'s line from its silent end (`silent`, value 0) to its loud end
/// (`loud`, `loud_value`): each value within a unit of rounding of the curve's gain at its tick. The points of
/// a fade sampled with `curve` sit on it exactly, so this tells a sampled fade's end from a straight fade's
/// next point.
fn on_curve(
    pts: &[Point],
    i: usize,
    j: usize,
    curve: FadeCurve,
    silent: u32,
    loud: u32,
    loud_value: u16,
) -> bool {
    let span = (f64::from(loud) - f64::from(silent)).abs();
    if span <= 0.0 {
        return false;
    }
    (i..=j).all(|k| {
        let t = (f64::from(pts[k].tick) - f64::from(silent)).abs() / span;
        let want = (curve.gain(t) * f64::from(loud_value)).round() as i64;
        (i64::from(pts[k].value) - want).abs() <= 1
    })
}

/// The fades (in, out) in ticks that `pts` hold in the window [s, e], their lines following `curves` — the
/// ones the points were sampled with. A fade's end is the last point that sits on its curve: the next point
/// when the fade is straight, the last of its samples when it bends (a sampled fade is 16 segments, so at
/// most 16 points on). A silent end (value 0) cannot be told from the points alone, so it falls back to the
/// next point, as before.
fn lengths_in(pts: &[Point], s: u32, e: u32, curves: [FadeCurve; 2]) -> (u32, u32) {
    let fin = (pts.iter().rposition(|p| p.tick == s))
        .filter(|&i| pts[i].value == 0)
        .map_or(0, |i| {
            let last = (i + 16).min(pts.len().saturating_sub(1));
            ((i + 1)..=last)
                .rev()
                .find(|&j| {
                    pts[j].tick > s
                        && pts[j].tick <= e
                        && pts[j].value > 0
                        && on_curve(pts, i, j, curves[0], s, pts[j].tick, pts[j].value)
                })
                .map_or(
                    pts.get(i + 1).filter(|p| p.tick <= e).map_or(0, |p| p.tick - s),
                    |j| pts[j].tick - s,
                )
        });
    let fout = (pts.iter().position(|p| p.tick == e))
        .filter(|&i| i > 0 && pts[i].value == 0)
        .map_or(0, |pos| {
            let first = pos.saturating_sub(16);
            (first..pos)
                .find(|&i| {
                    pts[i].tick < e
                        && pts[i].tick >= s
                        && pts[i].value > 0
                        && on_curve(pts, i, pos, curves[1], e, pts[i].tick, pts[i].value)
                })
                .map_or(
                    pts.get(pos - 1).filter(|p| p.tick >= s).map_or(0, |p| e - p.tick),
                    |i| e - pts[i].tick,
                )
        });
    (fin, fout)
}

/// `clip`'s fades (in, out) in ticks, `None` when it takes none.
pub(super) fn lengths(clip: &Clip) -> Option<(u32, u32)> {
    let (s, e, _) = window(clip)?;
    Some(lengths_in(&points::points(clip, VOL), s, e, curves(clip)))
}

/// One point per sixteenth of a fade on `curve`'s line, from its silent end to its loud end `v`: `a..=c` in
/// ticks, `out` when `a` is the loud end and `c` the silent one. 16 straight segments track the curve to
/// ~0.3% of full level for the six shapes unbent (their steepest second derivative over a sixteenth); a bend
/// steepens the start, where the first segment still joins the curve's ends. A fade shorter than 16 ticks
/// gives fewer points: ticks that round to one already there are skipped.
fn samples(a: u32, c: u32, v: u16, curve: FadeCurve, out: bool) -> Vec<Point> {
    let mut pts = Vec::new();
    let mut prev = a;
    for k in 1..16 {
        let tick = a + ((f64::from(c - a) * f64::from(k) / 16.0).round() as u32);
        if tick <= prev || tick >= c {
            continue;
        }
        prev = tick;
        let along = f64::from(tick - a) / f64::from(c - a);
        let t = if out { 1.0 - along } else { along };
        let value = (curve.gain(t) * f64::from(v)).round().clamp(0.0, 65535.0) as u16;
        pts.push(Point {
            tick,
            value,
            ..Point::default()
        });
    }
    pts
}

/// `pts` with `side`'s fade of `clip` re-sampled from the curve `from` to the curve `to`: the points that sit
/// on `from`'s line between the fade's ends go — a straight `to` leaves the two end points — and when `to`
/// bends, one point per sixteenth of the fade sits on `to`'s line instead ([`samples`]), so the envelope's
/// straight lines play the curve. Only a fade holding just its two end points is sampled: one with other
/// points in it is the user's, and stays as it is. `from` is the curve the points were sampled with, `to`
/// the one they are sampled with now; a drag that only changes the fade's length passes the same curve for
/// both, and a shape or bend change passes the old curve as `from`.
fn resample_side(clip: &Clip, pts: &mut Vec<Point>, side: Side, from: FadeCurve, to: FadeCurve) {
    let Some((s, e, _)) = window(clip) else {
        return;
    };
    let mut froms = curves(clip);
    froms[match side {
        Side::In => 0,
        Side::Out => 1,
    }] = from;
    let (fin, fout) = lengths_in(pts, s, e, froms);
    let len = match side {
        Side::In => fin,
        Side::Out => fout,
    };
    if len == 0 {
        return;
    }
    let (a, c) = match side {
        Side::In => (s, s + fin),
        Side::Out => (e - fout, e),
    };
    // The old samples go. `lengths_in` only counts points that sit on `from`'s curve, so every point between
    // the ends fits it — a point that does not fit is the user's, and shortens the fade instead.
    pts.retain(|p| !(a < p.tick && p.tick < c));
    let ends: Vec<&Point> = pts.iter().filter(|p| (a..=c).contains(&p.tick)).collect();
    if ends.len() != 2 || ends[0].tick != a || ends[1].tick != c {
        return;
    }
    if to.shape == FadeShape::Linear && to.curve == 0.0 {
        return;
    }
    let v = match side {
        Side::In => ends[1].value,
        Side::Out => ends[0].value,
    };
    for p in samples(a, c, v, to, side == Side::Out) {
        points::insert(pts, p);
    }
}

/// `clip`'s VOL points with `side`'s fade re-sampled from `from` to `to` ([`resample_side`]): a shape or
/// bend change goes through here, so the points are set once and the edit stays one undo step.
fn resample(clip: &mut Clip, side: Side, from: FadeCurve, to: FadeCurve) {
    let mut pts = points::points(clip, VOL);
    let before = pts.clone();
    resample_side(clip, &mut pts, side, from, to);
    if pts != before {
        points::set_points(clip, VOL, pts);
    }
}

/// The curve of `pts` at tick `t`: on the line between the points about it, the first's value before them and the
/// last's after; `level` without any.
fn value_at(pts: &[Point], t: u32, level: u16) -> u16 {
    let mut pts = pts.to_vec();
    match points::break_at(&mut pts, t) {
        Some(i) => pts[i].value,
        None => (pts.iter().rev().find(|p| p.tick < t).or(pts.first())).map_or(level, |p| p.value),
    }
}

/// The VOL points after `side`'s handle of `clip` (as the drag found it) moved `delta` ticks (module docs). `None` when
/// the clip takes no fades.
pub(super) fn dragged(clip: &Clip, side: Side, delta: f64) -> Option<Vec<Point>> {
    let (s, e, level) = window(clip)?;
    let mut pts = points::points(clip, VOL);
    // A bent fade's samples go first: the drag rebuilds the fade from its two end points, and stale samples
    // past a shortened fade would stay behind as stray points.
    for side in [Side::In, Side::Out] {
        let c = curve(clip, side);
        resample_side(clip, &mut pts, side, c, FadeCurve::default());
    }
    let (fin, fout) = lengths_in(&pts, s, e, curves(clip));
    // The curve under the fades: their 0 ends go.
    let ends = [
        pts.iter().rposition(|p| p.tick == s).filter(|_| fin > 0),
        pts.iter().position(|p| p.tick == e).filter(|_| fout > 0),
    ];
    let mut i = 0;
    pts.retain(|_| {
        i += 1;
        !ends.contains(&Some(i - 1))
    });
    let len = |old: u32, d: f64, other: u32| {
        let room = f64::from(e - s - other.min(e - s));
        (f64::from(old) + d).round().clamp(0.0, room) as u32
    };
    let (fin, fout) = match side {
        Side::In => (len(fin, delta, fout), fout),
        Side::Out => (fin, len(fout, -delta, fin)),
    };
    if fin == 0 && fout == 0 && pts.iter().all(|p| p.value == level) {
        return Some(Vec::new());
    }
    let pt = |tick, value| Point {
        tick,
        value,
        ..Point::default()
    };
    if fin == 0 && fout > 0 && !pts.iter().any(|p| p.tick <= s) {
        let held = pt(s, value_at(&pts, s, level));
        points::insert(&mut pts, held);
    }
    if fin > 0 {
        let m = s + fin;
        let v = value_at(&pts, m, level);
        pts.retain(|p| !(s..=m).contains(&p.tick));
        points::insert(&mut pts, pt(s, 0));
        points::insert(&mut pts, pt(m, v));
    }
    if fout > 0 {
        let m = e - fout;
        let v = value_at(&pts, m, level);
        pts.retain(|p| !(m..=e).contains(&p.tick));
        points::insert(&mut pts, pt(m, v));
        points::insert(&mut pts, pt(e, 0));
    }
    // The shape is heard, not just drawn: a bent fade's line is sampled into its VOL points, so the
    // envelope's straight lines between them play the curve.
    for side in [Side::In, Side::Out] {
        let c = curve(clip, side);
        resample_side(clip, &mut pts, side, c, c);
    }
    Some(pts)
}

/// The x where `clip`'s fades end on screen, `axis` placing its song ticks, and the fades in ticks; `None` when it takes
/// none.
fn ends(clip: &Clip, axis: TimeAxis) -> Option<((f32, f32), (u32, u32))> {
    let (fin, fout) = lengths(clip)?;
    let x_in = axis.x(f64::from(clip.start_tick) + f64::from(fin));
    let x_out = axis.x(end_tick(clip) - f64::from(fout));
    Some(((x_in, x_out), (fin, fout)))
}

/// Paints `clip`'s fades over its clip box `b`, `axis` placing its song ticks (module docs): a 1 pt line in the
/// clip's waveform ink — following the fade's shape between its two end points, the fade's 0 end at the box's
/// bottom and its other end at its value's height (values are the file's u16, 65535 at the top). A fade holding
/// intermediate VOL points keeps the straight line through them, as before.
pub(super) fn paint(
    painter: &Painter,
    _cx: &UiCtx,
    clip: &Clip,
    b: Rect,
    axis: TimeAxis,
    ink: Color32,
) {
    let Some((s, e, _)) = window(clip) else {
        return;
    };
    let pts = points::points(clip, VOL);
    let (fin, fout) = lengths_in(&pts, s, e, curves(clip));
    let body = painter.with_clip_rect(painter.clip_rect().intersect(b));
    let line = Stroke::new(1.0, ink);
    let bottom = b.bottom();
    let x = |tick: u32| axis.x(f64::from(clip.start_tick) + f64::from(tick - s));
    let y = |value: u16| bottom - f32::from(value) / 65535.0 * b.height();
    let at = |p: &Point| pos2(x(p.tick), y(p.value));
    for (side, len, range) in [
        (Side::In, fin, s..=s + fin),
        (Side::Out, fout, e - fout..=e),
    ] {
        if len == 0 {
            continue;
        }
        let range_pts: Vec<&Point> = pts.iter().filter(|p| range.contains(&p.tick)).collect();
        if range_pts.len() == 2 {
            let (first, last) = (range_pts[0], range_pts[1]);
            let (a, c, v) = match side {
                Side::In => (s, s + fin, last.value),
                Side::Out => (e - fout, e, first.value),
            };
            let line_pts =
                curve_points(clip, b, axis, s, a, c, v, curve(clip, side), side == Side::Out);
            body.add(Shape::line(line_pts, line));
        } else if range_pts.len() > 2 {
            let line_pts: Vec<Pos2> = range_pts.into_iter().map(at).collect();
            body.add(Shape::line(line_pts, line));
        }
    }
}

/// Paints the selected `clip`'s fade handles on its clip box `b`, `axis` placing its song ticks (module docs). Returns
/// their touch zones: none on a clip that takes no fades or a box under 2 × 1.2 U.
pub(super) fn handles(
    painter: &Painter,
    cx: &UiCtx,
    clip: &Clip,
    b: Rect,
    axis: TimeAxis,
) -> Vec<(Side, Rect)> {
    let (m, c) = (cx.m, &cx.theme.colors);
    let Some(((x_in, x_out), _)) =
        ends(clip, axis).filter(|_| b.width() >= m.u(MIN_BOX[0]) && b.height() >= m.u(MIN_BOX[1]))
    else {
        return Vec::new();
    };
    let ring = Rgba {
        a: FRAME_A,
        ..c.menu_fill
    };
    let (r, inset, half) = (m.u(DISC[0]), m.u(DISC[1]), m.u(ZONE[0]) / 2.0);
    let ys = b.top() - m.u(ZONE[1])..=b.top() + m.u(ZONE[2]);
    [(Side::In, x_in), (Side::Out, x_out)]
        .map(|(side, x)| {
            let at = pos2(x.clamp(b.left() + inset, b.right() - inset), b.top());
            painter.circle_filled(at, r + 1.0 / m.ppp(), ring.to_color32());
            painter.circle_filled(at, r, c.text.to_color32());
            let xs = (at.x - half).max(b.left())..=(at.x + half).min(b.right());
            (side, Rect::from_x_y_ranges(xs, ys.clone()))
        })
        .to_vec()
}

/// Paints the selected `clip`'s curve handles on its clip box `b`, `axis` placing its song ticks (module docs):
/// a dot on each fade's line half-way through it, where the bend sits — drawn with the length handles' look (a
/// `text` disc in a `menuFill` ring); a fade narrower than 21 pt shows none. Returns their touch zones with the
/// geometry a drag bends with: a 1 U square about the dot, inside the box. None on a clip that takes no fades or
/// a box under 2 × 1.2 U.
pub(super) fn curve_handles(
    painter: &Painter,
    cx: &UiCtx,
    clip: &Clip,
    b: Rect,
    axis: TimeAxis,
) -> Vec<(Side, Rect, CurveGeom)> {
    let (m, c) = (cx.m, &cx.theme.colors);
    if b.width() < m.u(MIN_BOX[0]) || b.height() < m.u(MIN_BOX[1]) {
        return Vec::new();
    }
    let Some(((x_in, x_out), _)) = ends(clip, axis) else {
        return Vec::new();
    };
    let Some((s, e, level)) = window(clip) else {
        return Vec::new();
    };
    let ring = Rgba {
        a: FRAME_A,
        ..c.menu_fill
    };
    let half = m.u(CURVE_ZONE) / 2.0;
    let pts = points::points(clip, VOL);
    let (fin, fout) = lengths_in(&pts, s, e, curves(clip));
    let mut zones = Vec::new();
    for (side, width) in [
        (Side::In, x_in - b.left()),
        (Side::Out, b.right() - x_out),
    ] {
        let (a, cc, v) = match side {
            Side::In => (s, s + fin, value_at(&pts, s + fin, level)),
            Side::Out => (e - fout, e, value_at(&pts, e - fout, level)),
        };
        if width < CURVE_HANDLE_MIN_FADE || cc <= a {
            continue;
        }
        let x = |tick: u32| axis.x(f64::from(clip.start_tick) + f64::from(tick - s));
        let span = f32::from(v) / 65535.0 * b.height();
        let gain = curve(clip, side).gain(0.5) as f32;
        let at = pos2((x(a) + x(cc)) / 2.0, b.bottom() - gain * span);
        painter.circle_filled(at, CURVE_HANDLE_D / 2.0 + 1.0 / m.ppp(), ring.to_color32());
        painter.circle_filled(at, CURVE_HANDLE_D / 2.0, c.text.to_color32());
        let zone = Rect::from_center_size(at, egui::Vec2::splat(m.u(CURVE_ZONE))).intersect(b);
        if zone.width() > 0.0 && zone.height() > 0.0 {
            zones.push((side, zone, CurveGeom { bottom: b.bottom(), span }));
        }
    }
    zones
}

/// The fade handle of clip `r` whose zone (of `zones`, as [`handles`] gave them) holds `p`: the nearest disc's where two
/// do.
pub(super) fn hit(zones: &[(ClipRef, Side, Rect)], r: ClipRef, p: Pos2) -> Option<Side> {
    (zones.iter())
        .filter(|z| z.0 == r && z.2.contains(p))
        .min_by(|a, b| {
            let d = |z: &&(ClipRef, Side, Rect)| (z.2.center().x - p.x).abs();
            d(a).total_cmp(&d(b))
        })
        .map(|z| z.1)
}

/// The curve handle of clip `r` whose zone (of `zones`, as [`curve_handles`] gave them) holds `p`: the nearest
/// dot's where two meet. The press, with the pointer's offset below the dot's centre.
pub(super) fn curve_hit(
    zones: &[(ClipRef, Side, Rect, CurveGeom)],
    r: ClipRef,
    p: Pos2,
) -> Option<CurvePress> {
    zones
        .iter()
        .filter(|z| z.0 == r && z.2.contains(p))
        .min_by(|a, b| {
            let d = |z: &&(ClipRef, Side, Rect, CurveGeom)| (z.2.center() - p).length_squared();
            d(a).total_cmp(&d(b))
        })
        .map(|z| CurvePress {
            side: z.1,
            geom: z.3,
            grab: p.y - z.2.center().y,
        })
}

/// A curve handle's drag.
pub(super) struct CurveDrag {
    r: ClipRef,
    side: Side,
    /// The clip box's bottom, and the fade line's height over it, in points, as the drag found them.
    bottom: f32,
    span: f32,
    /// The fade's shape, as the drag found it: the bend is worked out against it.
    shape: FadeShape,
    /// The pointer's offset below the handle's centre at the press.
    grab: f32,
    /// The bend as the drag found it.
    orig: f64,
    /// The bend it last left: anything else means the song changed under it (an undo), which ends it.
    last: f64,
    /// It made an ongoing edit, so its release makes the final one.
    edited: bool,
}

impl Clips {
    /// A touch on a fade handle's zone of clip `r` that moved: the handle's drag, the selection as before the touch.
    pub(super) fn start_fade(&mut self, app: &AppCtx, r: ClipRef, touch: &Touch, axis: TimeAxis) {
        self.selected = touch.prior;
        if let (Some(side), Some(clip)) = (touch.fade, find(app.song, r)) {
            self.fade = Some(FadeDrag {
                r,
                side,
                from: axis.tick(touch.origin.x),
                orig: clip.clone(),
                last: points::points(clip, VOL),
                edited: false,
            });
        }
    }

    /// Moves the dragged fade handle to the pointer (module docs).
    pub(super) fn follow_fade(&mut self, ui: &egui::Ui, app: &mut AppCtx, axis: TimeAxis) {
        // Every frame, for its latch: a press held over a focus loss is up, and moves nothing while it lasts.
        let down = primary_down_live(ui, Id::new("clip_fade"));
        let (pos, multi) = ui.input(|i| {
            let pos = (i.pointer.interact_pos()).filter(|_| down || !i.pointer.primary_down());
            (pos, i.multi_touch().is_some())
        });
        let Some(mut drag) = self.fade.take() else {
            return;
        };
        let Some(clip) = find_mut(app.song, drag.r).filter(|c| points::points(c, VOL) == drag.last)
        else {
            return;
        };
        if multi {
            if drag.edited {
                points::set_points(clip, VOL, points::points(&drag.orig, VOL));
                app.song_edited(true);
            }
            return;
        }
        let delta = pos.map(|p| axis.tick(p.x) - drag.from);
        if let Some(pts) = delta.and_then(|d| dragged(&drag.orig, drag.side, d))
            && pts != drag.last
        {
            points::set_points(clip, VOL, pts.clone());
            (drag.last, drag.edited) = (pts, true);
            app.song_edited(false);
        }
        if down {
            self.fade = Some(drag);
        } else if drag.edited {
            app.song_edited(true);
        }
    }

    /// A touch on a fade's curve handle that moved: the handle's drag, the selection as before the touch.
    pub(super) fn start_curve(&mut self, app: &AppCtx, r: ClipRef, touch: &Touch) {
        self.selected = touch.prior;
        if let (Some(press), Some(clip)) = (touch.curve, find(app.song, r)) {
            let orig = bend(clip, press.side);
            self.curve = Some(CurveDrag {
                r,
                side: press.side,
                bottom: press.geom.bottom,
                span: press.geom.span,
                shape: shape(clip, press.side),
                grab: press.grab,
                orig,
                last: orig,
                edited: false,
            });
        }
    }

    /// Moves the dragged curve handle to the pointer (module docs): up bends the fade faster, down slower.
    pub(super) fn follow_curve(&mut self, ui: &egui::Ui, app: &mut AppCtx) {
        // Every frame, for its latch: a press held over a focus loss is up, and moves nothing while it lasts.
        let down = primary_down_live(ui, Id::new("clip_fade_curve"));
        let (pos, multi) = ui.input(|i| {
            let pos = (i.pointer.interact_pos()).filter(|_| down || !i.pointer.primary_down());
            (pos, i.multi_touch().is_some())
        });
        let Some(mut drag) = self.curve.take() else {
            return;
        };
        let Some(clip) = find_mut(app.song, drag.r).filter(|c| bend(c, drag.side) == drag.last)
        else {
            return;
        };
        if multi {
            if drag.edited {
                set_curve(clip, drag.side, drag.orig);
                app.song_edited(true);
            }
            return;
        }
        let value = pos.map(|p| curve_at(drag.shape, drag.bottom, drag.span, p.y - drag.grab));
        if let Some(value) = value
            && set_curve(clip, drag.side, value)
        {
            drag.last = bend(clip, drag.side);
            drag.edited = true;
            app.song_edited(false);
        }
        if down {
            self.curve = Some(drag);
        } else if drag.edited {
            app.song_edited(true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::song::points::raw;
    use crate::song::{Lane, LaneKind, SamplerSlot};

    #[test]
    fn a_fade_handle_drag_sets_its_fade_on_the_vol_envelope_and_back_to_none_clears_it() {
        // A clip 3 beats long in a 4-beat loop (window ticks 0..384), at its slot's default Level L.
        let mut lane = Lane::new(LaneKind::Audio);
        let clip = lane.add_clip(0, 4.0);
        clip.visible_len_beats = 3.0;
        clip.file.sample = Some(Box::new(SamplerSlot::default()));
        let mut clip = clip.clone();
        let l = raw(SamplerSlot::default().params[0]);
        let drag = |clip: &mut Clip, side, delta| {
            let pts = dragged(clip, side, delta).expect("a clip that takes fades");
            points::set_points(clip, VOL, pts);
            let pts = points::points(clip, VOL);
            pts.iter().map(|p| (p.tick, p.value)).collect::<Vec<_>>()
        };
        // The fade-out handle half a beat left (a fraction of a tick rounds): from L down to 0 at the end, with L
        // held from the start so a play from there does not keep the 0 the last one ended on.
        assert_eq!(
            drag(&mut clip, Side::Out, -64.4),
            [(0, l), (320, l), (384, 0)]
        );
        // The fade-in handle a beat right: from 0 at the start up to the level there.
        let both = [(0, 0), (128, l), (320, l), (384, 0)];
        assert_eq!(drag(&mut clip, Side::In, 128.0), both);
        // Dragged on past the fade-out, it stops where that starts.
        assert_eq!(
            drag(&mut clip, Side::In, 1000.0),
            [(0, 0), (320, l), (384, 0)]
        );
        // Both handles back past their corners: no envelope at all.
        drag(&mut clip, Side::In, -1000.0);
        assert_eq!(drag(&mut clip, Side::Out, 1000.0), []);
        // A window that runs past its loop pass takes none.
        clip.visible_len_beats = 5.0;
        assert_eq!(dragged(&clip, Side::In, 128.0), None);
    }

    #[test]
    fn fade_shapes_gain_their_suhina_values_and_through_round_trips() {
        for shape in FadeShape::ALL {
            assert_eq!(shape.gain(0.0), 0.0);
            assert_eq!(shape.gain(1.0), 1.0);
            assert!(FadeCurve::through(shape, shape.gain(0.5)).abs() < 1e-12);
            assert_eq!(FadeCurve { shape, curve: 0.0 }.gain(0.5), shape.gain(0.5));
        }
        assert_eq!(FadeShape::Linear.gain(0.5), 0.5);
        assert!((FadeShape::EqualPower.gain(0.5) - std::f64::consts::FRAC_1_SQRT_2).abs() < 1e-12);
        assert_eq!(FadeShape::Fast.gain(0.5), 0.75);
        assert_eq!(FadeShape::Slow.gain(0.5), 0.25);
        assert_eq!(FadeShape::SCurve.gain(0.5), 0.5);
        assert_eq!(FadeShape::Cosine.gain(0.5), 0.5);
        // A bend starts the curve faster (+1) and slower (−1), within the curve's range.
        let bent = FadeCurve { shape: FadeShape::Linear, curve: 1.0 }.gain(0.5);
        assert!((bent - 0.5f64.powf(0.25)).abs() < 1e-12);
        assert!((FadeCurve::through(FadeShape::Linear, bent) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn a_fade_shape_is_stored_per_side_and_defaults_to_linear() {
        let mut lane = Lane::new(LaneKind::Audio);
        let clip = lane.add_clip(0, 4.0);
        let mut clip = clip.clone();
        assert_eq!(
            [shape(&clip, Side::In), shape(&clip, Side::Out)],
            [FadeShape::Linear, FadeShape::Linear]
        );
        assert!(set_shape(&mut clip, Side::Out, FadeShape::Slow));
        assert!(!set_shape(&mut clip, Side::Out, FadeShape::Slow));
        assert_eq!(shape(&clip, Side::Out), FadeShape::Slow);
        assert_eq!(shape(&clip, Side::In), FadeShape::Linear);
        assert_eq!(
            clip.file.fade_shapes,
            [FadeShape::Linear, FadeShape::Slow]
        );
    }

    #[test]
    fn a_fade_bend_is_stored_per_side_and_defaults_to_zero() {
        let mut lane = Lane::new(LaneKind::Audio);
        let clip = lane.add_clip(0, 4.0);
        let mut clip = clip.clone();
        assert_eq!(
            [bend(&clip, Side::In), bend(&clip, Side::Out)],
            [0.0, 0.0]
        );
        assert!(set_curve(&mut clip, Side::In, 0.5));
        assert!(!set_curve(&mut clip, Side::In, 0.5));
        assert_eq!(bend(&clip, Side::In), 0.5);
        assert_eq!(bend(&clip, Side::Out), 0.0);
        // Clamped to −1 … +1, and rounded to the thousandths the `HDFd` stores.
        assert!(set_curve(&mut clip, Side::Out, -2.0));
        assert_eq!(bend(&clip, Side::Out), -1.0);
        assert!(set_curve(&mut clip, Side::Out, 0.1234));
        assert_eq!(bend(&clip, Side::Out), 0.123);
        assert_eq!(clip.file.fade_curves, [0.5, 0.123]);
        // The curve the line follows is the shape, bent.
        assert_eq!(
            curve(&clip, Side::In),
            FadeCurve {
                shape: FadeShape::Linear,
                curve: 0.5
            }
        );
    }

    #[test]
    fn a_bent_fade_line_passes_through_its_curve_handle() {
        // A clip 3 beats long in a 4-beat loop, faded out over its last half beat (ticks 320..384).
        let mut lane = Lane::new(LaneKind::Audio);
        let clip = lane.add_clip(0, 4.0);
        clip.visible_len_beats = 3.0;
        clip.file.sample = Some(Box::new(SamplerSlot::default()));
        let mut clip = clip.clone();
        let l = raw(SamplerSlot::default().params[0]);
        let pts = dragged(&mut clip, Side::Out, -64.4).expect("a clip that takes fades");
        points::set_points(&mut clip, VOL, pts);
        // The fade-out runs over x 80..96 (32 pt a beat) of a 96 × 53 pt box.
        let b = Rect::from_min_max(pos2(0.0, 0.0), pos2(96.0, 53.0));
        let axis = TimeAxis { origin: 0.0, beat_w: 32.0 };
        let line = |clip: &Clip| {
            curve_points(clip, b, axis, 0, 320, 384, l, curve(clip, Side::Out), true)
        };
        let straight = line(&clip);
        let mid = straight[straight.len() / 2];
        // Bent +1, the line starts faster: half-way through it is above the straight line's middle; bent −1 it is
        // below. The ends do not move.
        set_curve(&mut clip, Side::Out, 1.0);
        let fast = line(&clip);
        assert_eq!((fast.first(), fast.last()), (straight.first(), straight.last()));
        assert!(fast[fast.len() / 2].y < mid.y);
        set_curve(&mut clip, Side::Out, -1.0);
        let slow = line(&clip);
        assert!(slow[slow.len() / 2].y > mid.y);
        // `curve_at` inverts the handle's height: the pointer at a bent line's middle reads the bend back (within
        // the points' rounding).
        let span = f32::from(l) / 65535.0 * b.height();
        let at = |y: f32| curve_at(FadeShape::Linear, b.bottom(), span, y);
        assert!(at(mid.y).abs() < 1e-6);
        assert!((at(fast[fast.len() / 2].y) - 1.0).abs() < 1e-6);
        assert!((at(slow[slow.len() / 2].y) + 1.0).abs() < 1e-6);
    }

    #[test]
    fn a_slow_fade_out_line_sags_below_the_straight_one() {
        // A clip 3 beats long in a 4-beat loop, faded out over its last half beat (ticks 320..384).
        let mut lane = Lane::new(LaneKind::Audio);
        let clip = lane.add_clip(0, 4.0);
        clip.visible_len_beats = 3.0;
        clip.file.sample = Some(Box::new(SamplerSlot::default()));
        let mut clip = clip.clone();
        let l = raw(SamplerSlot::default().params[0]);
        let pts = dragged(&mut clip, Side::Out, -64.4).expect("a clip that takes fades");
        points::set_points(&mut clip, VOL, pts);
        // The fade-out runs over x 80..96 (32 pt a beat) of a 96 × 53 pt box.
        let b = Rect::from_min_max(pos2(0.0, 0.0), pos2(96.0, 53.0));
        let axis = TimeAxis { origin: 0.0, beat_w: 32.0 };
        let line = |clip: &Clip| {
            curve_points(clip, b, axis, 0, 320, 384, l, curve(clip, Side::Out), true)
        };
        let straight = line(&clip);
        let (first, mid, last) = (
            straight.first().copied().expect("a first point"),
            straight[straight.len() / 2],
            straight.last().copied().expect("a last point"),
        );
        // The straight line falls evenly: its middle is half-way down, ending at the bottom.
        assert_eq!(first.x, 80.0);
        assert_eq!(last, pos2(96.0, 53.0));
        assert!((mid.y - (first.y + last.y) / 2.0).abs() < 1e-6);
        assert!(first.y < mid.y && mid.y < last.y);
        // The same fade as Slow stays low longer: its middle sits below the straight one's.
        set_shape(&mut clip, Side::Out, FadeShape::Slow);
        let slow = line(&clip);
        assert_eq!(slow.len(), straight.len());
        assert!(slow[slow.len() / 2].y > mid.y);
        assert_eq!(slow.first(), straight.first());
        assert_eq!(slow.last(), straight.last());
    }

    /// A clip 3 beats long in a 4-beat loop, faded out over its last half beat (ticks 320..384), at its
    /// slot's default Level `l`.
    fn faded_out_clip() -> (Clip, u16) {
        let mut lane = Lane::new(LaneKind::Audio);
        let clip = lane.add_clip(0, 4.0);
        clip.visible_len_beats = 3.0;
        clip.file.sample = Some(Box::new(SamplerSlot::default()));
        let mut clip = clip.clone();
        let l = raw(SamplerSlot::default().params[0]);
        let pts = dragged(&clip, Side::Out, -64.4).expect("a clip that takes fades");
        points::set_points(&mut clip, VOL, pts);
        (clip, l)
    }

    #[test]
    fn a_bent_fade_shape_is_sampled_into_its_vol_points_and_linear_drops_them() {
        let (mut clip, l) = faded_out_clip();
        assert_eq!(lengths(&clip), Some((0, 64)));
        assert!(set_shape(&mut clip, Side::Out, FadeShape::Slow));
        // One point per sixteenth of the 64-tick fade-out (320..384): 15 samples between its two ends.
        let pts = points::points(&clip, VOL);
        assert_eq!(pts.len(), 18);
        assert_eq!((pts[0].tick, pts[0].value), (0, l));
        assert_eq!((pts[1].tick, pts[1].value), (320, l));
        assert_eq!((pts[17].tick, pts[17].value), (384, 0));
        // Half-way through a Slow fade-out the gain is a quarter, not a half: the shape is in the points.
        let mid = pts.iter().find(|p| p.tick == 352).expect("the half-way sample");
        assert_eq!(mid.value, (0.25 * f64::from(l)).round() as u16);
        // The fade still reads as 64 ticks, samples and all.
        assert_eq!(lengths(&clip), Some((0, 64)));
        // Back to Linear, the samples go and the two end points stay.
        assert!(set_shape(&mut clip, Side::Out, FadeShape::Linear));
        assert_eq!(
            points::points(&clip, VOL)
                .iter()
                .map(|p| (p.tick, p.value))
                .collect::<Vec<_>>(),
            [(0, l), (320, l), (384, 0)]
        );
        assert!(!set_shape(&mut clip, Side::Out, FadeShape::Linear));
    }

    #[test]
    fn a_length_drag_keeps_a_bent_fade_sampled_and_leaves_no_stale_samples() {
        let (mut clip, l) = faded_out_clip();
        assert!(set_shape(&mut clip, Side::Out, FadeShape::Slow));
        // Lengthened half a beat: the fade-out runs 256..384, still sampled along the Slow curve.
        let pts = dragged(&clip, Side::Out, -64.0).expect("a clip that takes fades");
        points::set_points(&mut clip, VOL, pts);
        assert_eq!(lengths(&clip), Some((0, 128)));
        let pts = points::points(&clip, VOL);
        assert_eq!(pts.len(), 18);
        let mid = pts.iter().find(|p| p.tick == 320).expect("the half-way sample");
        assert_eq!(mid.value, (0.25 * f64::from(l)).round() as u16);
        // Shortened back: no sample stays past the new end at 320.
        let pts = dragged(&clip, Side::Out, 64.0).expect("a clip that takes fades");
        points::set_points(&mut clip, VOL, pts);
        assert_eq!(lengths(&clip), Some((0, 64)));
        let pts = points::points(&clip, VOL);
        assert!(pts.iter().all(|p| !(256 < p.tick && p.tick < 320)));
        assert_eq!(pts.len(), 19);
    }

    #[test]
    fn a_fade_bend_is_sampled_into_its_vol_points_and_back_to_zero_drops_them() {
        let (mut clip, l) = faded_out_clip();
        assert!(set_curve(&mut clip, Side::Out, 1.0));
        let pts = points::points(&clip, VOL);
        assert_eq!(pts.len(), 18);
        // Half-way through a Linear fade bent +1 the gain is 0.5^0.25, not a half.
        let mid = pts.iter().find(|p| p.tick == 352).expect("the half-way sample");
        assert_eq!(
            mid.value,
            (0.5f64.powf(0.25) * f64::from(l)).round() as u16
        );
        assert_eq!(lengths(&clip), Some((0, 64)));
        assert!(set_curve(&mut clip, Side::Out, 0.0));
        assert_eq!(points::points(&clip, VOL).len(), 3);
    }
}
