//! The playlist's header column, the mini mixer when expanded: one header row per track row, drawn in theme roles. A
//! primary row is its track colour at 82% over `moduleFill`, a sub-track row `controlFill`, each followed by the 1 px
//! `background` gap; the current channel's rows are drawn last.
//!
//! Suhina's header (`crates/ui/src/arrangement/arrangement_view/header.rs`, `header_layout.rs`), applied here
//! without changing what any control does:
//! - **Background**: the track colour at 82% over the header background (`--track-headerBackground` = the panel),
//!   82 being `header_color_strength`; the current track's over `--track-headerSelectedBackground` (#3E3E4C); a
//!   muted track's the muted grey #A9A6A0, its colour staying in the band.
//! - **Colour band**: the track colour down the header's left edge, 6 pt wide (`COLOR_BAND`).
//! - **Track-on toggle**: the track's number in a 30 × 16 button, light while the track is on, dimmed while muted
//!   (Suhina's `#track-on`, `[checked]` while on); it is the mute, param 2, as before.
//! - **`Solo`**: an "S" in a 26 × 16 button, the accent fill while soloed (`button[kind="solo"][checked]`).
//! - **Arm**: a red ring with a filled dot while armed (Suhina's `arm_button`: ring radius min(w, h) × 0.22,
//!   clamped 2.5–4.0, stroke 1.2).
//! - **Volume / pan**: Suhina's fields — a capsule filled from the left to the fader-curve place with the value on
//!   it, a flat field with centre ticks and a thin bar along its bottom — drawn by [`widgets::h_slider`]; the drag
//!   law and the params are untouched.
//! - **Icon cell** (primary and master rows): the left 1.5 U at full row height. Only the current channel's is filled
//!   with the channel colour (its fill grows with the header's press), its icon in `moduleFill`; every other icon is
//!   in the channel colour on the row. While the column is not fully expanded the cell's right edge holds two vertical
//!   level meters, and a channel whose sub-tracks are hidden shows a down triangle at its bottom.
//! - **Expanded** (c = 1 exactly, no fade): a horizontal stack over the row: header (flex) | mute 1.5 U | `Solo` 1.5 U
//!   | pan 2.75 U | level 6 U + a 0.25 U right margin. The master has no mute or `Solo`: `Unsolo All` takes their 3 U
//!   (1.25 U tall at most, centred), so its pan and level line up with the others'. A sub-track row is header (flex) |
//!   slider 8.75 U + 0.25 U. Behind the stack the row's name (8 pt, right and top, in the ink that reads on the
//!   header fill, middle-truncated keeping 5 characters).
//! - **Collapsed** (a collapsed track's thin row, #83, at c = 1): the name, vertically centred. A primary row keeps its
//!   mute and `Solo` in their places, mini (#100); the name starts past them.
//! - **Bindings** (the mixer strip's): level param 0 (reset 0.85312), pan 1 (reset 0.5), mute 2, `Solo` 3 (two-state
//!   tap, then smart solo: [`mixer::smart_solo`]); `Unsolo All` is [`mixer::unsolo_all`]; the sliders take the drag
//!   law of [`widgets::h_slider`]. A sub-track's slider shows only on an automation lane of a module param
//!   (instance ≠ 0), in `menuFill`, bound to that param with its reset value.
//!
//! The armed-record dot keeps its place; the sub-tracks triangle and the current sub-track's triangle show collapsed
//! too (they are neither controls nor labels); the expanded meters are drawn under the level slider, the left peak on
//! the lower bar.

use eframe::egui::{Align2, Color32, Id, Pos2, Rect, Sense, Shape, Stroke, Ui, UiBuilder, pos2, vec2};
use honeydew_audio::device::ModuleMeter;

use crate::icons::{draw_icon, icon_edge};
use crate::metrics::{FontSize, Metrics};
use crate::midi::links;
use crate::params::{CHANNEL_PARAMS, channel_level_db};
use crate::song::{AutomationTarget, ChannelKind, LaneKind, Song};
use crate::theme::{Rgba, channel_color};
use crate::ui::UiCtx;
use crate::ui::clips::{ink_on, mix};
use crate::ui::ctrl_menu::Touch;
use crate::ui::layout::{Kind, Node, NodeId, Size, layout};
use crate::ui::main_screen::{TrackRow, armed_dot};
use crate::ui::mixer;
use crate::ui::widgets::{self, Button, Control, ParamMenu, toggle_on};

/// The leaves of a row. The strip controls' ids are their channel param indices.
pub const LEVEL: NodeId = 0;
pub const PAN: NodeId = 1;
pub const MUTE: NodeId = 2;
pub const SOLO: NodeId = 3;
/// The header: the name area and the header's touch area.
pub const HEADER: NodeId = 4;
/// A sub-track row's automation slider.
pub const SLIDER: NodeId = 5;
/// The master row's `Unsolo All`.
pub const UNSOLO: NodeId = 6;
/// The record-arm toggle (a ring with a dot, Suhina's `arm` button).
pub const ARM: NodeId = 7;
/// The automation-lanes toggle (an envelope glyph, Suhina's `automation` button).
pub const AUTO: NodeId = 8;
/// The MIDI monitor toggle (its mode's name, Suhina's `monitor` button).
pub const MONITOR: NodeId = 9;
/// A send field to a return, in the channel's sends order.
pub const SEND0: NodeId = 10;
/// A second send field.
pub const SEND1: NodeId = 11;
/// The fold triangle (Suhina's `fold` slot, 20 pt).
pub const FOLD: NodeId = 12;
/// The cue toggle (a headphone glyph, Suhina's `cue` button, between Solo and Arm).
pub const CUE: NodeId = 13;

// Sizes in U.
/// The icon cell's width, which is also the collapsed column's.
pub const CELL_W: f32 = 1.5;
const SUB_SLIDER_W: f32 = 8.75;
/// `Unsolo All`'s height at most.
const UNSOLO_H: f32 = 1.25;
/// The level slider's (and the sub-track slider's) right margin.
const END_MARGIN: f32 = 0.25;
/// The name label's inset from the row's left and right edges (and t from its top and bottom).
const LABEL_INSET: f32 = 0.5;
/// The current sub-track's triangle: its height's half and its depth.
const CURRENT_TRIANGLE: f32 = 0.4;
/// Suhina's header: the track colour's strength over the header background (`header_color_strength` = 82),
/// the colour band's width (`COLOR_BAND` = 6 pt), the selected header's background
/// (`--track-headerSelectedBackground`) and a muted header's grey (`--track-headerMutedBackground`).
const HEADER_TINT: f32 = 0.82;
const COLOR_BAND: f32 = 6.0;
const MUTED_HEADER_GREY: Rgba = Rgba::hex(0xA9A6A0);
/// Suhina's header geometry (`header_layout.rs`, `arrangement_view.rs`, all points): the header row and the
/// field heights, the pan field's width, a send field's width and gap, the track-on toggle's width, the
/// solo/cue/arm buttons' (the narrow width in brackets), the fold slot, the header's vertical padding, the
/// heights where a header shows its mixer controls / routing / MIDI input, the least volume and name widths,
/// the meter's width and the lying meter's (returns and the master), and the gap the sheet puts before a
/// button (3 pt before the track-on toggle, 2 pt before the others).
const HEADER_ROW: f32 = 16.0;
const FIELD_H: f32 = 16.0;
const PAN_FIELD_W: f32 = 40.0;
const SEND_W: f32 = 64.0;
const SEND_GAP: f32 = 3.0;
const TRACK_ON_W: f32 = 30.0;
const TRACK_ON_W_NARROW: f32 = 24.0;
const BTN_W: f32 = 26.0;
const BTN_W_NARROW: f32 = 18.0;
const FOLD_W: f32 = 20.0;
const HEADER_PAD_Y: f32 = 4.0;
const SHOWS_MIXER: f32 = 40.0;
const LEAST_VOLUME: f32 = 72.0;
const LEAST_NAME: f32 = 48.0;
const METER_W: f32 = 10.0;

const GAP_BTN: f32 = 2.0;
const GAP_TRACK_ON: f32 = 3.0;
/// A header button's height: the header row (16 pt, 20 pt when the header is spacious).

/// A send field shows the return's letter and its level in dB: the level range it spans, -70…0 dB
/// (`SEND_RANGE`).
const SEND_DB_LOW: f64 = -70.0;

/// What a header's layout depends on besides its size (Suhina's `Header` in `header_layout.rs`).
#[derive(Clone, Copy, Debug, Default)]
pub struct HeaderFlags {
    /// The track can be armed for recording: it plays notes, or records audio.
    pub armable: bool,
    /// It plays notes: it has a MIDI monitor button where there is room.
    pub notes: bool,
    /// It has automation lanes: the automation button shows and hides them.
    pub lanes: bool,
    /// Sends to returns the header shows, at most two.
    pub sends: usize,
    /// A collapsed track: its row is thin and takes the one-line shape whatever its height.
    pub collapsed: bool,
}

/// The header flags for `row`'s channel, from the song.
pub fn header_flags(song: &Song, row: &TrackRow) -> HeaderFlags {
    let ch = &song.channels[row.channel];
    HeaderFlags {
        armable: ch.kind.plays_notes() || ch.kind == ChannelKind::AudioRecord,
        notes: ch.kind.plays_notes(),
        lanes: ch.lanes.len() > 1,
        sends: return_sends(song, row.channel).len().min(2),
        collapsed: row.collapsed,
    }
}

/// What a header row is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowKind {
    /// A channel's first track.
    Primary,
    /// The master's first track: no mute or `Solo`.
    Master,
    /// Any later track of a channel.
    Sub,
}

impl RowKind {
    pub fn of(song: &Song, row: &TrackRow) -> Self {
        match (row.lane, song.channels[row.channel].kind) {
            (0, ChannelKind::Master) => Self::Master,
            (0, _) => Self::Primary,
            _ => Self::Sub,
        }
    }
}

/// The parts of a header row in `row` (points; its width the column's, its height the row's less the 1 px gap):
/// [`HEADER`] alone unless `expanded` (c = 1), then Suhina's header shapes (`header_layout.rs`): a collapsed
/// row and any row under 40 pt is `Short`, one line of fold, automation, track-on, solo, arm, monitor, name
/// and a compact volume; a tall row is `Side` with the name first, the fold, automation, name and sends on
/// the first line and the buttons, volume and pan on the second; a tall narrow one is `Narrow`, the name on
/// the first line and the buttons and the volume on the second. The colour band takes the row's left 6 pt and
/// the meter its right 10 pt, both outside the laid-out content. Solved in device pixels by the stack rules
/// and returned in points.
pub fn parts(
    kind: RowKind,
    row: Rect,
    expanded: bool,
    flags: HeaderFlags,
    m: &Metrics,
) -> Vec<(NodeId, Rect)> {
    let ppp = m.ppp();
    if !expanded {
        let tree = Node::leaf(HEADER);
        return (layout(&tree, row * ppp, m.u_px()).into_iter())
            .map(|(id, r)| (id, r / ppp))
            .collect();
    }
    if kind == RowKind::Sub {
        let tree = Node::hstack([
            Node::leaf(HEADER),
            Node::leaf(SLIDER).w(Size::U(SUB_SLIDER_W)).mr(END_MARGIN),
        ]);
        return (layout(&tree, row * ppp, m.u_px()).into_iter())
            .map(|(id, r)| (id, r / ppp))
            .collect();
    }
    // Suhina's sizes, in points, for this row's height.
    let height = row.height();
    let (header_row, field, pad_y, gap) = header_geom(height);
    let tall = height >= SHOWS_MIXER && !flags.collapsed;
    // Points per U, for the point-sized leaves.
    let u_pt = m.u(1.0);
    let u = |pt: f32| Size::U(pt / u_pt);
    // The laid-out content: past the colour band and its pad, short of the meter and its pads.
    let content = Rect::from_x_y_ranges(
        row.left() + COLOR_BAND + 6.0..=row.right() - 6.0 - METER_W - 6.0,
        row.y_range(),
    );
    let pad_x = 6.0;
    let narrow = tall && content.width() < 222.0;
    let on = if narrow { TRACK_ON_W_NARROW } else { TRACK_ON_W };
    let btn = if narrow { BTN_W_NARROW } else { BTN_W };
    let monitor_w = if tall { 32.0 } else { 24.0 };
    let master = kind == RowKind::Master;
    // The buttons' total width, with the sheet's gaps: 3 pt before the track-on toggle, 2 pt before
    // the others. Cue sits between Solo and Arm, on every track but the master. The arm and monitor
    // buttons keep their room whether the track has them or not, so the buttons stand in the same
    // columns and the names start on one line down the track list (Suhina's newer header_layout.rs);
    // a button the track lacks keeps its place and is not drawn.
    let buttons_w = if master {
        GAP_TRACK_ON + on + GAP_BTN + btn
    } else {
        GAP_TRACK_ON + on + GAP_BTN + btn + GAP_BTN + btn + GAP_BTN + btn + GAP_BTN + monitor_w
    };
    // Name first where the volume still fits on the second line beside the buttons and the pan field.
    let name_first = tall
        && !narrow
        && content.width() - (FOLD_W + GAP_BTN) - buttons_w - pad_x - PAN_FIELD_W - 4.0
            >= LEAST_VOLUME;
    // The buttons, in order.
    let buttons = || {
        let mut items = Vec::new();
        if master {
            items.push(
                Node::leaf(UNSOLO)
                    .w(u(on + GAP_BTN + btn))
                    .h(u(header_row))
                    .ml(u(GAP_TRACK_ON)),
            );
        } else {
            items.push(Node::leaf(MUTE).w(u(on)).h(u(header_row)).ml(u(GAP_TRACK_ON)));
            items.push(Node::leaf(SOLO).w(u(btn)).h(u(header_row)).ml(u(GAP_BTN)));
            items.push(Node::leaf(CUE).w(u(btn)).h(u(header_row)).ml(u(GAP_BTN)));
            // The arm and monitor leaves are always placed, so the room is kept; strip() leaves a
            // button the track lacks undrawn.
            items.push(Node::leaf(ARM).w(u(btn)).h(u(header_row)).ml(u(GAP_BTN)));
            items.push(Node::leaf(MONITOR).w(u(monitor_w)).h(u(header_row)).ml(u(GAP_BTN)));
        }
        items
    };
    let fold_leaf = Node::leaf(FOLD).w(u(FOLD_W)).h(u(header_row));
    let auto_leaf = Node::leaf(AUTO).w(u(btn)).h(u(header_row)).ml(u(GAP_BTN));
    let name_leaf = Node::leaf(HEADER).h(u(header_row)).ml(u(pad_x));
    let sends: Vec<Node> = (0..flags.sends.min(2))
        .map(|i| {
            let id = if i == 0 { SEND0 } else { SEND1 };
            let ml = if i == 0 { pad_x } else { SEND_GAP };
            Node::leaf(id).w(u(SEND_W)).h(u(field)).ml(u(ml))
        })
        .collect();
    let volume_leaf = Node::leaf(LEVEL).h(u(header_row)).ml(u(pad_x));
    let pan_leaf = Node::leaf(PAN).w(u(PAN_FIELD_W)).h(u(header_row)).ml(u(4.0));
    let tree = if !tall {
        // Short: one line, the buttons, the name and a compact volume where the name leaves room for one.
        let mut line = vec![fold_leaf];
        if flags.lanes {
            line.push(auto_leaf);
        }
        line.extend(buttons());
        line.push(name_leaf);
        // The compact volume: 45 % of what the name leaves, clamped to 48–80 pt, only where the name
        // leaves 28 pt plus the pad plus 48 pt for it.
        let fixed = FOLD_W
            + if flags.lanes { GAP_BTN + btn } else { 0.0 }
            + buttons_w;
        let short_name = content.width() - fixed - pad_x;
        if short_name >= 28.0 + pad_x + 48.0 {
            let w = (short_name * 0.45).clamp(48.0, 80.0);
            line.push(Node::leaf(LEVEL).w(u(w)).h(u(header_row)).ml(u(pad_x)));
        }
        Node::hstack(line)
    } else if narrow {
        // Narrow: the name on the first line, the buttons and the volume on the second.
        let mut line1 = vec![fold_leaf, name_leaf];
        if flags.lanes {
            line1.push(auto_leaf);
        }
        let mut line2 = buttons();
        line2.push(volume_leaf);
        Node::vstack([
            Node::hstack(line1).h(u(header_row)),
            Node::hstack(line2).h(u(header_row)),
        ])
    } else if name_first {
        // Side, name first: the fold, automation, name and sends on the first line; the buttons,
        // volume and pan on the second, the buttons starting under the automation button.
        let mut line1 = vec![fold_leaf];
        if flags.lanes {
            line1.push(auto_leaf);
        }
        line1.push(name_leaf);
        line1.extend(sends);
        let mut line2 = buttons();
        if let Some(first) = line2.first_mut() {
            first.record.margins.l += (FOLD_W + GAP_BTN) / u_pt;
        }
        line2.push(volume_leaf);
        line2.push(pan_leaf);
        Node::vstack([
            Node::hstack(line1).h(u(header_row)),
            Node::hstack(line2).h(u(header_row)),
        ])
    } else {
        // Side, buttons first: the buttons, volume and pan on the first line; the automation, name
        // and sends on the second.
        let mut line1 = vec![fold_leaf];
        line1.extend(buttons());
        line1.push(volume_leaf);
        line1.push(pan_leaf);
        let mut line2 = Vec::new();
        if flags.lanes {
            line2.push(auto_leaf);
        }
        line2.push(name_leaf);
        line2.extend(sends);
        Node::vstack([
            Node::hstack(line1).h(u(header_row)),
            Node::hstack(line2).h(u(header_row)),
        ])
    };
    let mut tree = tree;
    if let Kind::VStack(children) = &mut tree.kind {
        // Two lines: the pad above the first and below the second, the gap between them, centred.
        let total = pad_y + header_row + gap + header_row + pad_y;
        let slack = (height - total).max(0.0) / 2.0;
        if let Some(first) = children.first_mut() {
            first.record.margins.t = (pad_y + slack) / u_pt;
            first.record.margins.b = gap / u_pt;
        }
        if let Some(last) = children.last_mut() {
            last.record.margins.b = (pad_y + slack) / u_pt;
        }
    }
    (layout(&tree, content * ppp, m.u_px()).into_iter())
        .map(|(id, r)| (id, r / ppp))
        .collect()
}


/// The header's touch area in `row` ([`parts`]): the whole row while collapsed or animating; at c = 1 the name
/// area (4.5 U on a sub-track's).
pub fn header_rect(
    kind: RowKind,
    row: Rect,
    expanded: bool,
    flags: HeaderFlags,
    m: &Metrics,
) -> Rect {
    (parts(kind, row, expanded, flags, m).into_iter())
        .find(|p| p.0 == HEADER)
        .map_or(row, |p| p.1)
}

/// A level meter's value for peak `p`: clamp(((20·log10 p + 60)/66)^1.6667, 0, 1), and 0 at or below 0.001.
pub fn meter(p: f32) -> f32 {
    if p.is_nan() || p <= 0.001 {
        return 0.0;
    }
    ((20.0 * p.log10() + 60.0) / 66.0)
        .max(0.0)
        .powf(1.6667)
        .min(1.0)
}

/// A header's row geometry for its height (`header_layout.rs`): the header row, the field, the vertical
/// pad and the gap between its two lines. Spacious at 60 pt, tiny under 20 pt.
fn header_geom(height: f32) -> (f32, f32, f32, f32) {
    let spacious = height >= 60.0;
    let tiny = height < 20.0;
    // 12 pt text in a 20 pt button/field (the field stays 20 pt for a touch target); a row of 48 pt or more (the Find X8's 53.33 pt) has
    // room for two of them, so it is roomy even though it is not spacious.
    let roomy = height >= 48.0;
    let header_row = if tiny {
        (height - 2.0).max(1.0)
    } else if roomy {
        20.0
    } else {
        HEADER_ROW
    };
    let field = if roomy { 20.0 } else { FIELD_H };
    let (pad_y, gap) = if tiny {
        (1.0, 4.0)
    } else if height < 48.0 {
        (2.0, 4.0)
    } else if spacious {
        (6.0, 10.0)
    } else {
        (HEADER_PAD_Y, 4.0)
    };
    (header_row, field, pad_y, gap)
}

/// Which way the fold triangle points: down while the track's sub-content shows, right otherwise —
/// a leaf (it has nothing to unfold) and a folded group both. The headers stand on the right, so a
/// folded group points into its header (Suhina's `fold`, `header.rs`, `direction = +1` for a group
/// with the headers right).
#[derive(Clone, Copy, PartialEq, Eq)]
enum FoldDir {
    Down,
    Right,
}

/// Suhina's headphone glyph (`headphones`): the band an arc over the top, a cup at each of its ends.
/// Sized from the rect, so it reads at a button's 16 points.
fn headphones(painter: &eframe::egui::Painter, rect: Rect, color: Color32) {
    let size = rect.height().min(rect.width()) * 0.62;
    let radius = size * 0.45;
    let center = rect.center() + vec2(0.0, size * 0.12);
    let band: Vec<Pos2> = (0..=12)
        .map(|i| {
            let angle = std::f32::consts::PI * (1.0 + i as f32 / 12.0);
            center + vec2(angle.cos() * radius, angle.sin() * radius)
        })
        .collect();
    painter.add(Shape::line(band, Stroke::new((size * 0.13).max(1.0), color)));
    let cup = vec2(size * 0.26, size * 0.42);
    for side in [-1.0f32, 1.0] {
        let at = center + vec2(side * radius, cup.y * 0.35);
        painter.rect_filled(Rect::from_center_size(at, cup), size * 0.06, color);
    }
}

/// The fold triangle in its slot: 7 pt wide, 4 pt tall.
fn fold_triangle(rect: Rect, dir: FoldDir) -> Vec<Pos2> {
    let center = rect.center();
    let (wide, tall) = (7.0, 4.0);
    match dir {
        FoldDir::Down => vec![
            pos2(center.x - wide / 2.0, center.y - tall / 2.0),
            pos2(center.x + wide / 2.0, center.y - tall / 2.0),
            pos2(center.x, center.y + tall / 2.0),
        ],
        FoldDir::Right => vec![
            pos2(center.x - tall / 2.0, center.y - wide / 2.0),
            pos2(center.x - tall / 2.0, center.y + wide / 2.0),
            pos2(center.x + tall / 2.0, center.y),
        ],
    }
}

/// The vertical meter at a header's right edge: two 4 pt bars with a 2 pt gap, green below -3 dB and gold
/// above it, filled from the bottom by the meter value. -3 dB lands at 0.783 of `meter()`'s range.
fn header_meter(painter: &eframe::egui::Painter, rect: Rect, peaks: [f32; 2], c: &crate::theme::ThemeColors) {
    const HOT: f32 = 0.783;
    for (i, p) in peaks.into_iter().enumerate() {
        let fill = meter(p);
        if fill <= 0.0 {
            continue;
        }
        let x = rect.left() + i as f32 * 6.0;
        let green = fill.min(HOT) * rect.height();
        let gold = (fill - HOT).max(0.0) * rect.height();
        painter.rect_filled(
            Rect::from_min_size(pos2(x, rect.bottom() - green), vec2(4.0, green)),
            0.0,
            c.meter_normal.to_color32(),
        );
        if gold > 0.0 {
            painter.rect_filled(
                Rect::from_min_size(pos2(x, rect.bottom() - green - gold), vec2(4.0, gold)),
                0.0,
                c.meter_hot.to_color32(),
            );
        }
    }
}

/// A channel's sends to returns: (the send's index in `file.sends`, the target channel's index).
pub fn return_sends(song: &Song, channel: usize) -> Vec<(usize, usize)> {
    let Some(ch) = song.channels.get(channel) else {
        return Vec::new();
    };
    ch.file
        .sends
        .iter()
        .enumerate()
        .filter_map(|(i, s)| {
            let target = song.channels.iter().position(|c| c.id == s.target_channel_id)?;
            (song.channels[target].kind == ChannelKind::EffectTrack).then_some((i, target))
        })
        .collect()
}

/// The column's state for one frame.
#[derive(Clone, Copy, Debug)]
pub struct Column<'a> {
    /// The column's left edge and width (1.5 U + 12c U), in points.
    pub left: f32,
    pub width: f32,
    /// c = 1: the controls and labels show.
    pub expanded: bool,
    /// The current track, (channel, lane): its channel's cell is filled and its rows drawn last.
    pub current: (usize, usize),
    /// The current cell's vertical scale, from the header's press feedback (1 at rest).
    pub press: f32,
    /// Multitrack recording is on: an armed Audio Record channel shows its dot.
    pub multitrack: bool,
    /// This frame's meters (the channel strip's are instance 0), if the audio runs.
    pub meters: Option<&'a [ModuleMeter]>,
}

/// What the column's controls did this frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Output {
    /// The params the user changed, already written to the song: (channel, target, value). The host sends each as
    /// `SetParam`, a param edit.
    pub changes: Vec<(usize, AutomationTarget, f32)>,
    /// A bound control's press or parameter-menu pick, for the app's recent control.
    pub touch: Option<(usize, Touch)>,
    /// A track-menu op the header's fold or automation button asked for: (channel, lane, op). The app carries
    /// it out (`TrackOp::ToggleCollapsed`, `TrackOp::ToggleZip`).
    pub track_op: Option<(usize, usize, crate::ui::track_menu::TrackOp)>,
    /// A file flag the header toggled itself (record arm, input monitoring): the song changed, with no undo
    /// step and no engine rebuild, like a channel param edit.
    pub song_changed: bool,
}

/// Draws the header rows `rows` (each with its top edge; `row_h` points each, the last pixel the gap) of `col`,
/// clipped to `clip`, and runs their controls on `song`'s params.
pub fn show(
    ui: &mut Ui,
    cx: &UiCtx,
    song: &mut Song,
    rows: &[(TrackRow, f32)],
    row_h: f32,
    col: &Column,
    clip: Rect,
) -> Output {
    let (m, c) = (cx.m, &cx.theme.colors);
    let mut ui = ui.new_child(UiBuilder::new().max_rect(clip));
    ui.set_clip_rect(clip.intersect(ui.clip_rect()));
    let mut out = Output::default();
    let soloed = mixer::any_soloed(song);
    let mut unsolo = false;
    let current = col.current.0;
    // The current channel's rows last, on top of the others.
    let order = (rows.iter().filter(|r| r.0.channel != current))
        .chain(rows.iter().filter(|r| r.0.channel == current));
    for &(row, top) in order {
        let rect = Rect::from_x_y_ranges(
            col.left..=col.left + col.width,
            top..=top + row_h * row.rows() - 1.0 / m.ppp(),
        );
        let kind = RowKind::of(song, &row);
        let channel = channel_color(song.channels[row.channel].hue, cx.theme);
        let ink = channel.to_color32();
        let is_current = row.channel == current;
        let painter = ui.painter().clone();
        // Suhina's header fill: the track colour at 82% over the header background; the current track's
        // over the selected background, a muted track's the muted grey, its colour staying in the band.
        let muted = song.channels[row.channel].params.0[2] > 0.5;
        let fill = match kind {
            RowKind::Sub => c.control_fill,
            _ if muted => MUTED_HEADER_GREY,
            _ if is_current => mix(c.header_selected, channel, HEADER_TINT),
            _ => mix(c.module_fill, channel, HEADER_TINT),
        };
        painter.rect_filled(rect, 0.0, fill.to_color32());
        // Suhina's colour band: 6 pt of the track colour down the header's left edge.
        painter.rect_filled(
            Rect::from_x_y_ranges(rect.left()..=rect.left() + COLOR_BAND, rect.y_range()),
            0.0,
            ink,
        );
        let peaks = meter_peaks(col.meters, row.channel);
        let name_ink = ink_on(fill, cx.theme).to_color32();
        let ch = &song.channels[row.channel];
        // A group is a channel with lanes to fold; its fold triangle is down while its lanes show.
        let group = ch.lanes.len() > 1;
        let zipped = ch.zipped;
        let flags = header_flags(song, &row);
        if kind == RowKind::Sub {
            if (row.channel, row.lane) == col.current {
                let (x, y, d) = (rect.left(), rect.center().y, m.u(CURRENT_TRIANGLE));
                let points = vec![pos2(x, y - d), pos2(x + d, y), pos2(x, y + d)];
                let menu_fill = c.menu_fill.to_color32();
                painter.add(Shape::convex_polygon(points, menu_fill, Stroke::NONE));
            }
        } else if !col.expanded {
            let cell = rect.with_max_x(rect.left() + m.u(CELL_W));
            let icon_ink = if is_current {
                let grown = vec2(cell.width(), cell.height() * col.press);
                painter.rect_filled(Rect::from_center_size(cell.center(), grown), 0.0, ink);
                c.module_fill.to_color32()
            } else {
                ink
            };
            // Smaller on a collapsed track's thin row (#83).
            let scale = (cell.height() / icon_edge(1.0, m)).min(1.0);
            draw_icon(&painter, cell, row.icon, icon_ink, scale, m);
            if col.multitrack && row.armed {
                // Suhina's arm: a red ring with the dot filled while armed, in the theme's recording red.
                let (center, radius) = armed_dot(cell, m);
                let red = c.recording.to_color32();
                painter.circle_stroke(center, radius, Stroke::new(1.2, red));
                painter.circle_filled(center, radius, red);
            }
            if ch.lanes.len() > 1 && ch.zipped {
                painter.add(subtracks_triangle(cell, icon_ink, m));
            }
            for bar in collapsed_meters(cell, peaks, m) {
                painter.rect_filled(bar, 0.0, icon_ink);
            }
        } else {
            // The meter at the header's right edge: two 4 pt bars with a 2 pt gap, green below -3 dB and
            // gold above it.
            let (header_row, field, pad_y, gap) = header_geom(rect.height());
            let meter_h = if rect.height() >= SHOWS_MIXER {
                header_row + gap + field
            } else {
                header_row
            }
            .min(rect.height() - 2.0 * pad_y)
            .max(0.0);
            let meter_rect = Rect::from_center_size(
                pos2(rect.right() - 6.0 - METER_W / 2.0, rect.center().y),
                vec2(METER_W, meter_h),
            );
            header_meter(&painter, meter_rect, peaks, c);
        }
        if !col.expanded {
            continue;
        }
        let ch = &song.channels[row.channel];
        let name = match kind {
            RowKind::Sub => ch.lanes[row.lane].label.as_str(),
            _ => display_name(&ch.name, ch.kind),
        };
        let placed = parts(kind, rect, true, flags, m);
        if row.collapsed {
            let mini: Vec<_> = (placed.iter().copied())
                .filter(|p| p.0 == MUTE || p.0 == SOLO)
                .collect();
            let mut label = rect.shrink2(vec2(m.u(LABEL_INSET), m.t()));
            if let Some(&(_, solo)) = mini.last() {
                label.min.x = solo.right() + m.u(LABEL_INSET);
            }
            widgets::truncated(
                &painter,
                label,
                Align2::RIGHT_CENTER,
                name,
                m.font_id(FontSize::Pt12),
                name_ink,
                5,
            );
            strip(&mut ui, cx, song, row, &mini, ink, fill, &mut out);
            continue;
        }
        if kind == RowKind::Sub {
            // A sub-track row's name, as before: right and top, in the header fill's ink, at the one 12 pt size.
            let label = rect.shrink2(vec2(m.u(LABEL_INSET), m.t()));
            widgets::truncated(
                &painter,
                label,
                Align2::RIGHT_TOP,
                name,
                m.font_id(FontSize::Pt12),
                name_ink,
                5,
            );
            sub_slider(&mut ui, cx, song, row, &placed, ink, &mut out);
            continue;
        }
        // The fold triangle in its slot: down while the track's sub-content shows, right otherwise — a
        // leaf is always right, even on a tall row, and a folded group points right too, into its header
        // on the right (Suhina's screenshot shows its leaf tracks that way).
        if let Some(&(_, fold)) = placed.iter().find(|p| p.0 == FOLD) {
            let dir = if group && !zipped {
                FoldDir::Down
            } else {
                FoldDir::Right
            };
            let points = fold_triangle(fold, dir);
            let tri_ink = mix(fill, ink_on(fill, cx.theme), 0.75).to_color32();
            painter.add(Shape::convex_polygon(points, tri_ink, Stroke::NONE));
        }
        // The name: the track-type icon, then the name left-aligned in the ink that reads on the fill.
        if let Some(&(_, name_rect)) = placed.iter().find(|p| p.0 == HEADER) {
            // One size for all header text (Camila): 12 pt, the name included, truncated where
            // it does not fit rather than shrunk.
            let font = FontSize::Pt12;
            let icon_rect = Rect::from_min_size(
                pos2(name_rect.left(), name_rect.center().y - 8.0),
                vec2(16.0, 16.0),
            );
            let scale = (16.0 / icon_edge(1.0, m)).min(1.0);
            draw_icon(&painter, icon_rect, row.icon, name_ink, scale, m);
            let text_rect = name_rect.with_min_x(name_rect.left() + 16.0 + 3.0);
            widgets::truncated(
                &painter,
                text_rect,
                Align2::LEFT_CENTER,
                name,
                m.font_id(font),
                name_ink,
                5,
            );
        }
        strip(&mut ui, cx, song, row, &placed, ink, fill, &mut out);
        if let Some(&(_, r)) = placed.iter().find(|p| p.0 == UNSOLO) {
            let r =
                Rect::from_center_size(r.center(), vec2(r.width(), r.height().min(m.u(UNSOLO_H))));
            let id = control_id(row.channel, UNSOLO);
            unsolo |= mixer::unsolo_button(&mut ui, cx, id, r, soloed);
        }
    }
    let solo = |t: &AutomationTarget| t.instance_id == 0 && t.param == 3;
    let solo_taps: Vec<usize> = (out.changes.iter())
        .filter(|c| solo(&c.1))
        .map(|c| c.0)
        .collect();
    let target = AutomationTarget {
        instance_id: 0,
        param: 3,
    };
    for x in solo_taps {
        let more = mixer::smart_solo(song, x).into_iter();
        out.changes.extend(more.map(|(c, v)| (c, target, v)));
    }
    if unsolo {
        let cleared = mixer::unsolo_all(song).into_iter();
        out.changes.extend(cleared.map(|c| (c, target, 0.0)));
    }
    out
}


fn display_name(name: &str, kind: ChannelKind) -> &str {
    match (name, kind) {
        ("", ChannelKind::Master) => "MASTER",
        ("", ChannelKind::EffectTrack) => "AUX",
        ("", _) => "CHANNEL",
        (name, _) => name,
    }
}

/// The channel strip's (instance 0) left and right peaks this frame: none without meters.
pub(crate) fn meter_peaks(meters: Option<&[ModuleMeter]>, channel: usize) -> [f32; 2] {
    let found = (meters.into_iter().flatten())
        .find(|mm| mm.key.channel == channel && mm.key.instance_id == 0);
    found.map_or([0.0; 2], |mm| [mm.value.peak_left, mm.value.peak_right])
}

/// The collapsed meters of `cell`: [`vertical_meters`] from top + 8t to bottom − 8t.
fn collapsed_meters(cell: Rect, peaks: [f32; 2], m: &Metrics) -> Vec<Rect> {
    let t = m.t();
    vertical_meters(cell.shrink2(vec2(0.0, 8.0 * t)), peaks, t)
}

/// Two meter bars t wide at `span`'s right edge (x = right − 3t and right − 2t, the left peak first), each filled from
/// its bottom up its height by its meter value. Empty bars are left out.
pub(crate) fn vertical_meters(span: Rect, peaks: [f32; 2], t: f32) -> Vec<Rect> {
    let (top, bottom) = (span.top(), span.bottom());
    (peaks.into_iter().enumerate())
        .filter(|&(_, p)| meter(p) > 0.0)
        .map(|(i, p)| {
            let x = span.right() - (3.0 - i as f32) * t;
            let y = bottom - (bottom - top).max(0.0) * meter(p);
            Rect::from_x_y_ranges(x..=x + t, y..=bottom)
        })
        .collect()
}

/// The down triangle in `cell` while the channel's sub-tracks are hidden: base from (cx − 2t, bottom − 4t) to
/// (cx + 2t, bottom − 4t), apex at (cx, bottom − 2t).
fn subtracks_triangle(cell: Rect, color: Color32, m: &Metrics) -> Shape {
    let (x, b, t) = (cell.center().x, cell.bottom(), m.t());
    let points = vec![
        pos2(x - 2.0 * t, b - 4.0 * t),
        pos2(x + 2.0 * t, b - 4.0 * t),
        pos2(x, b - 2.0 * t),
    ];
    Shape::convex_polygon(points, color, Stroke::NONE)
}

/// The id of `channel`'s control `leaf`.
fn control_id(channel: usize, leaf: NodeId) -> Id {
    Id::new("mini_mixer").with((channel, leaf))
}

/// Mute, `Solo`, pan, level and the level meters of a primary or master row, bound to its channel's strip params.
/// The mute is Suhina's track-on toggle (the track's number), `Solo` its accent-lit button; both keep their
/// params and ids, only their faces changed.
#[allow(clippy::too_many_arguments)]
/// Mute, `Solo`, pan and level of a primary or master row, bound to its channel's strip params. The mute
/// is Suhina's track-on toggle (the track's number, lit in `control_selected` while on), `Solo` its
/// accent-lit button; both keep their params and ids, only their faces changed. The arm, monitor and
/// automation buttons and the send fields are Suhina's header controls, bound to the channel's file flags
/// and sends; the fold asks for the track-menu op. The meter no longer lives in the level slider: it is
/// the header's right-edge bars, drawn in [`show`].
#[allow(clippy::too_many_arguments)]
fn strip(
    ui: &mut Ui,
    cx: &UiCtx,
    song: &mut Song,
    row: TrackRow,
    placed: &[(NodeId, Rect)],
    ink: Color32,
    fill: Rgba,
    out: &mut Output,
) {
    let (m, c) = (cx.m, &cx.theme.colors);
    let channel = row.channel;
    // Whether this track has an arm and a monitor button; a leaf the track lacks keeps its place
    // in the layout but is not drawn (Suhina's newer header_layout.rs).
    let flags = header_flags(song, &row);
    // The sends to returns, with the return's letter for the tile and its file id for the param.
    let sends: Vec<(usize, i32, char)> = return_sends(song, channel)
        .into_iter()
        .map(|(i, target)| {
            let name = display_name(&song.channels[target].name, song.channels[target].kind);
            let letter = name.chars().next().unwrap_or('?');
            (i, song.channels[target].id, letter)
        })
        .collect();
    let ch = &mut song.channels[channel];
    let linked = links::links(&ch.file.cc_links);
    let params = &mut ch.params.0;
    let file = &mut ch.file;
    let zipped = ch.zipped;
    let group = ch.lanes.len() > 1;
    for &(leaf, r) in placed {
        let id = control_id(channel, leaf);
        match leaf {
            MUTE => {
                // Suhina's track-on toggle: the track's number, lit in `control_selected` while the
                // track is on, dimmed while muted. It is the mute, param 2, as before.
                let on = params[2] < 0.5;
                let number = (channel + 1).to_string();
                let menu = ParamMenu::bound(links::has(&linked, 0, MUTE as i32));
                let b = Button {
                    font: FontSize::Pt12,
                    fill_on: c.control_selected.to_color32(),
                    fill_off: c.control_fill.to_color32(),
                    text_on: c.background.to_color32(),
                    text_off: Some(mix(c.text, c.background, 0.5).to_color32()),
                    menu,
                    ..Button::new(id, r, &number, false, c)
                };
                if widgets::button(ui, cx, &b, on).clicked() {
                    params[2] = if on { 1.0 } else { 0.0 };
                    out.changes.push((
                        channel,
                        AutomationTarget {
                            instance_id: 0,
                            param: MUTE as i32,
                        },
                        params[2],
                    ));
                }
                if let Some(touch) = Touch::new(
                    AutomationTarget {
                        instance_id: 0,
                        param: MUTE as i32,
                    },
                    widgets::signal(ui, id),
                ) {
                    out.touch = Some((channel, touch));
                }
            }
            SOLO => {
                let on = toggle_on(params[3]);
                let menu = ParamMenu::bound(links::has(&linked, 0, SOLO as i32));
                let b = Button {
                    font: FontSize::Pt12,
                    fill_on: c.accent.to_color32(),
                    fill_off: c.control_fill.to_color32(),
                    text_on: c.text_on_accent.to_color32(),
                    text_off: Some(c.text_secondary.to_color32()),
                    menu,
                    ..Button::new(id, r, "S", false, c)
                };
                if widgets::button(ui, cx, &b, on).clicked() {
                    params[3] = if on { 0.0 } else { 1.0 };
                    out.changes.push((
                        channel,
                        AutomationTarget {
                            instance_id: 0,
                            param: SOLO as i32,
                        },
                        params[3],
                    ));
                }
                if let Some(touch) = Touch::new(
                    AutomationTarget {
                        instance_id: 0,
                        param: SOLO as i32,
                    },
                    widgets::signal(ui, id),
                ) {
                    out.touch = Some((channel, touch));
                }
            }
            PAN => {
                let menu = ParamMenu::bound(links::has(&linked, 0, PAN as i32));
                let pan = |v| CHANNEL_PARAMS[1].display_text(v);
                let control = Control {
                    menu,
                    ..Control::new(id, r, "", ink, 0.5)
                };
                if widgets::h_slider(ui, cx, &control, &mut params[1], pan).changed() {
                    out.changes.push((
                        channel,
                        AutomationTarget {
                            instance_id: 0,
                            param: PAN as i32,
                        },
                        params[1],
                    ));
                }
                if let Some(touch) = Touch::new(
                    AutomationTarget {
                        instance_id: 0,
                        param: PAN as i32,
                    },
                    widgets::signal(ui, id),
                ) {
                    out.touch = Some((channel, touch));
                }
            }
            LEVEL => {
                // Honeydew change (#171): their value texts, for the drag bubble.
                let menu = ParamMenu::bound(links::has(&linked, 0, LEVEL as i32));
                let level = |v| CHANNEL_PARAMS[0].display_text(v);
                let mut control = Control {
                    menu,
                    ..Control::new(id, r, "", ink, widgets::UNITY)
                };
                control.fill_map =
                    Some(|v| widgets::volume_position(f64::from(channel_level_db(v))));
                if widgets::h_slider(ui, cx, &control, &mut params[0], level).changed() {
                    out.changes.push((
                        channel,
                        AutomationTarget {
                            instance_id: 0,
                            param: LEVEL as i32,
                        },
                        params[0],
                    ));
                }
                if let Some(touch) = Touch::new(
                    AutomationTarget {
                        instance_id: 0,
                        param: LEVEL as i32,
                    },
                    widgets::signal(ui, id),
                ) {
                    out.touch = Some((channel, touch));
                }
            }
            CUE => {
                // Suhina's cue button: a headphone glyph, lit in control_selected while cueing. The
                // toggle lives in the channel's file state like arm and monitor; the audio engine does
                // not route it to the headphones yet.
                let cued = file.cue;
                let response = ui.interact(r, id, Sense::click());
                let (fill, glyph_ink) = if cued {
                    (c.control_selected, c.background)
                } else if response.hovered() {
                    (c.menu_fill, c.text_secondary)
                } else {
                    (c.control_fill, c.text_secondary)
                };
                ui.painter().rect_filled(r, 0.0, fill.to_color32());
                headphones(ui.painter(), r, glyph_ink.to_color32());
                if response.clicked() {
                    file.cue = !cued;
                    out.song_changed = true;
                }
            }
            ARM => {
                // A button the track lacks keeps its place and is not drawn.
                if !flags.armable {
                    continue;
                }
                // Suhina's arm button: a ring with a dot, lit in the recording colours while armed.
                let armed = file.record_armed;
                let response = ui.interact(r, id, Sense::click());
                let (fill, ring_ink) = if armed {
                    (c.recording_background, c.recording)
                } else if response.hovered() {
                    (c.menu_fill, c.text_secondary)
                } else {
                    (c.control_fill, c.text_secondary)
                };
                ui.painter().rect_filled(r, 0.0, fill.to_color32());
                let radius = (r.width().min(r.height()) * 0.22).clamp(2.5, 4.0);
                let center = r.center();
                ui.painter()
                    .circle_stroke(center, radius, Stroke::new(1.2, ring_ink.to_color32()));
                if armed {
                    ui.painter().circle_filled(center, radius, c.recording.to_color32());
                }
                if response.clicked() {
                    file.record_armed = !armed;
                    out.song_changed = true;
                }
            }
            AUTO => {
                // Suhina's automation button: an envelope glyph, lit in `control_active` while the
                // track's automation lanes show.
                let open = !zipped;
                let response = ui.interact(r, id, Sense::click());
                let (fill, glyph_ink) = if open {
                    (c.control_active, c.text)
                } else if response.hovered() {
                    (c.menu_fill, c.text_secondary)
                } else {
                    (c.control_fill, c.text_secondary)
                };
                ui.painter().rect_filled(r, 0.0, fill.to_color32());
                let g = r.shrink2(vec2(4.0, 4.0));
                let line = vec![
                    g.left_bottom(),
                    pos2(g.left() + g.width() * 0.35, g.top()),
                    pos2(g.left() + g.width() * 0.65, g.top()),
                    g.right_bottom(),
                ];
                ui.painter()
                    .add(Shape::line(line, Stroke::new(1.0, glyph_ink.to_color32())));
                if response.clicked() {
                    out.track_op = Some((
                        channel,
                        row.lane,
                        crate::ui::track_menu::TrackOp::ToggleZip,
                    ));
                }
            }
            MONITOR => {
                // A button the track lacks keeps its place and is not drawn.
                if !flags.notes {
                    continue;
                }
                // Suhina's monitor button: its mode's name, lit in `control_active` while monitoring.
                // Honeydew's monitoring is a flag, so the modes are `On` and `Off`.
                let on = file.input_monitoring;
                let response = ui.interact(r, id, Sense::click());
                let (fill, text_ink) = if on {
                    (c.control_active, c.text)
                } else if response.hovered() {
                    (c.menu_fill, c.text_secondary)
                } else {
                    (c.control_fill, c.text_secondary)
                };
                ui.painter().rect_filled(r, 0.0, fill.to_color32());
                ui.painter().text(
                    r.center(),
                    Align2::CENTER_CENTER,
                    if on { "On" } else { "Off" },
                    m.font_id(FontSize::Pt12),
                    text_ink.to_color32(),
                );
                if response.clicked() {
                    file.input_monitoring = !on;
                    out.song_changed = true;
                }
            }
            SEND0 | SEND1 => {
                // Suhina's send tile: the return's letter and the level in dB over a small rail along
                // the bottom. The drag law is the rack's send slider's (the level is param
                // `0x2000 + target`), so the tile is painted over the slider's own face.
                let Some(&(send_i, target_id, letter)) =
                    sends.get(if leaf == SEND0 { 0 } else { 1 })
                else {
                    continue;
                };
                let menu = ParamMenu::bound(links::has(&linked, 0, 0x2000 + target_id));
                let display = |v| CHANNEL_PARAMS[0].display_text(v);
                let control = Control {
                    menu,
                    ..Control::new(id, r, "", ink, 0.8531)
                };
                let send = &mut file.sends[send_i];
                let changed =
                    widgets::h_slider(ui, cx, &control, &mut send.level, display).changed();
                let level = send.level;
                // Suhina's `send_field` draws no tile background: the letter, value and rail sit
                // straight on the header fill, so the overpaint is the header fill, not controlFill.
                send_tile(
                    ui.painter(),
                    r,
                    letter,
                    level,
                    fill,
                    ink_on(fill, cx.theme),
                    c.text_hint,
                    m,
                );
                let target = AutomationTarget {
                    instance_id: 0,
                    param: 0x2000 + target_id,
                };
                if changed {
                    out.changes.push((channel, target, level));
                }
                if let Some(touch) = Touch::new(target, widgets::signal(ui, id)) {
                    out.touch = Some((channel, touch));
                }
            }
            FOLD => {
                // The fold triangle is drawn in [`show`]; the click asks for the track-menu op: a
                // group folds its lanes, a leaf collapses its row (Suhina's `fold` labels).
                let response = ui.interact(r, id, Sense::click());
                if response.clicked() {
                    let op = if group {
                        crate::ui::track_menu::TrackOp::ToggleZip
                    } else {
                        crate::ui::track_menu::TrackOp::ToggleCollapsed
                    };
                    out.track_op = Some((channel, row.lane, op));
                }
            }
            _ => {}
        }
    }
}

/// Suhina's send tile (`send_field`): the return's letter and the level in dB over a small rail along
/// the bottom, the rail's fill by the level over -70…0 dB.
fn send_tile(
    painter: &eframe::egui::Painter,
    rect: Rect,
    letter: char,
    level: f32,
    bg: Rgba,
    pointer: Rgba,
    hint: Rgba,
    m: &Metrics,
) {
    painter.rect_filled(rect, 0.0, bg.to_color32());
    let rail = Rect::from_min_max(
        pos2(rect.left() + 4.0, rect.bottom() - 3.0),
        pos2(rect.right() - 4.0, rect.bottom() - 1.5),
    );
    let quiet = mix(bg, pointer, 0.25);
    painter.rect_filled(rail, 1.0, quiet.to_color32());
    let position = if level > 0.0 {
        ((f64::from(channel_level_db(level)) - SEND_DB_LOW) / (0.0 - SEND_DB_LOW)) as f32
    } else {
        0.0
    }
    .clamp(0.0, 1.0);
    let fill = Rect::from_min_size(rail.min, vec2(rail.width() * position, rail.height()));
    if fill.width() >= 1.0 {
        painter.rect_filled(fill, 1.0, mix(quiet, pointer, 0.4).to_color32());
    }
    let text = rect.translate(vec2(0.0, -1.0));
    let font = m.font_id(FontSize::Pt12);
    painter.text(
        text.left_center(),
        Align2::LEFT_CENTER,
        letter.to_string(),
        font.clone(),
        hint.to_color32(),
    );
    painter.text(
        text.right_center(),
        Align2::RIGHT_CENTER,
        CHANNEL_PARAMS[0].display_text(level),
        font,
        pointer.to_color32(),
    );
}


/// A sub-track row's slider: only on an automation lane of a module param (instance ≠ 0), drawn with a `menuFill` track
/// and thumb rim, showing the param's live value and setting it, reset to the param's reset value.
fn sub_slider(
    ui: &mut Ui,
    cx: &UiCtx,
    song: &mut Song,
    row: TrackRow,
    placed: &[(NodeId, Rect)],
    ink: Color32,
    out: &mut Output,
) {
    let ch = &mut song.channels[row.channel];
    let lane = &ch.lanes[row.lane];
    let Some(target) = lane
        .target
        .filter(|t| lane.kind == LaneKind::Automation && t.instance_id != 0)
    else {
        return;
    };
    let Some(&(_, r)) = placed.iter().find(|p| p.0 == SLIDER) else {
        return;
    };
    let Some(spec) = crate::app::auto_record::spec(ch, target) else {
        return;
    };
    let linked = links::links(&ch.file.cc_links);
    let Some(value) = ch.param_mut(target) else {
        return;
    };
    let id = Id::new("mini_mixer").with((row.channel, row.lane, SLIDER));
    let control = Control {
        menu: ParamMenu::bound(links::has(&linked, target.instance_id, target.param)),
        ..Control::new(id, r, "", ink, spec.reset)
    };
    // The slider's track and thumb rim are `controlFill`: lend it `menuFill` in that role.
    // ponytail: a theme clone per drawn sub-track slider; a slider colour option if it ever shows in a profile.
    let mut theme = cx.theme.clone();
    theme.colors.control_fill = theme.colors.menu_fill;
    let menu_cx = UiCtx {
        theme: &theme,
        m: cx.m,
    };
    if widgets::h_slider(ui, &menu_cx, &control, value, |v| spec.display_text(v)).changed() {
        out.changes.push((row.channel, target, *value));
        if let Some(module) = ch.rack.get_mut(target.instance_id) {
            crate::panels::couple_param(module, target.param);
        }
    }
    if let Some(touch) = Touch::new(target, widgets::signal(ui, id)) {
        out.touch = Some((row.channel, touch));
    }
}

#[cfg(test)]
mod tests;
