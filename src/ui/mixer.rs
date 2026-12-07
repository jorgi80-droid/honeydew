//! The mixer view: one 4.35 U strip per channel, master first, in a row that scrolls sideways.
//!
//! Suhina's mixer strip (`MUSE-PACK/areas/mixer.md`, `mixer_strip.rs`): top to bottom, name (16 pt), output
//! (16 pt), device list (16 pt a row), pan field (22 pt), dB readout (12 pt), fader with the scale left and
//! the meter right, the input block on an audio track (52 pt), toggles (18 pt), sends (22 pt). Each part
//! appears once the strip is at least as tall as its height step (96/122/148/166/192/236/260 pt); below 96 pt
//! the fader gives way to a compact volume field. The strip is 116 pt wide (4.35 U); a 5 pt colour band runs
//! down its left edge. All text is 12 pt (Camila's one-size rule, over Suhina's 11/10/9 px).
//!
//! Gestures: the fader and the pan field take the slider laws ([`widgets`]), track-on, `Solo`, `Cue` and Arm
//! the tap; soloing never clears a strip outside the tapped channel and the channels it sends to
//! ([`smart_solo`]). The master's toggles row holds the metronome, the A–B crossfader (face-only: Honeydew
//! has no crossfader model) and `Unsolo All` ([`unsolo_all`]). A tap anywhere else on a strip makes its
//! channel current ([`MixerState::selected`]). A touch that starts off the controls (or on a toggle, which
//! takes no drags) scrolls the row by the editors' [`scroller`] law: still within 0.5 U of the touch-down,
//! then 1:1, a fifth past either end, a fling on release and a spring back from past an end; a short one that
//! stays calm is a strip tap. The wheel steps a strip per half strip of travel.
//!
//! A strip edits its channel's `RPRM` params in the song (0 Level, 1 Pan, 2 Mute, 3 Solo) and [`show`]
//! returns each edit as `(channel, param index, value)`. The app sends it on as
//! `SetParam { channel, instance_id: 0, index, value }`: instance 0 is the channel strip. A strip control's
//! press or parameter menu pick is the app's recent control ([`MixerState::touch`]); its menu's
//! `Unlink from MIDI CC` follows the channel's `CCLK`. Sends edit their level as param `0x2000 + target`
//! (the header's send law). Cue, Arm and the monitor are the channel file's flags, not params: they are
//! written straight to the song, with no undo step and — [`show`] returns params only — no song-changed
//! signal to the host, so a lone flag tap is not marked dirty until the next param edit.
//!
//! The level in dB: over the fader in the 12 pt readout ([`CHANNEL_PARAMS`]' Level text, `-inf.` at the
//! bottom of its law). The meter is peak-only: [`MeterSnapshot`] carries no RMS, so the RMS overlay Suhina
//! draws cannot be drawn here (that needs an audio-engine change, out of scope).
//!
//! The master's live peak in dB (#143, a Honeydew addition): in its name slot while it is over −60 dB, held a second and then
//! falling at the meters' release ([`Peak`]). The slot turns the record red once the peak goes over 0 dBFS, until a
//! tap on the master strip off its controls.

use eframe::egui::{Align2, Id, Pos2, Rect, Sense, Stroke, Ui, UiBuilder, Vec2, pos2, vec2};
use honeydew_audio::device::{ModuleMeter, RELEASE_DB_PER_S};

use crate::metrics::{FontSize, Metrics};
use crate::midi::links;
use crate::params::{CHANNEL_PARAMS, Fmt, Sign, channel_level_db};
use crate::song::{AutomationTarget, ChannelKind, Song};
use crate::theme::{DISABLED_ALPHA, RECORD_COLOR, channel_color};
use crate::ui::UiCtx;
use crate::ui::clips::{ink_on, mix};
use crate::ui::ctrl_menu::Touch;
use crate::ui::fine_tune;
use crate::ui::layout::{Node, NodeId, Size, layout};
use crate::ui::mini_mixer::{self, return_sends};
use crate::ui::scroller::{self, Axis, Scroller, X, Zones};
use crate::ui::widgets::{self, Button, Control, ParamMenu};

/// Strip width in U, which is also the scroll unit (the wheel's step): 116 pt at 100% (U = 26.67 pt).
pub const STRIP_W: f32 = 4.35;
/// How long the master's peak readout holds a peak (s) before it falls.
const PEAK_HOLD: f64 = 1.0;
/// How long a strip meter's peak-hold line holds a peak (s): Suhina's 1.5 s.
const PEAK_HOLD_STRIP: f64 = 1.5;
/// The meter's hot threshold, as a fraction of its height: −3 dB lands at 0.783 of
/// [`mini_mixer::meter`]'s range (the header meter's `HOT`).
const METER_HOT: f32 = 0.783;
/// Suhina's height steps (pt, `MUSE-PACK/areas/mixer.md`): the strip height at which each part appears.
const FADER_AT: f32 = 96.0;
const PAN_AT: f32 = 122.0;
const SENDS_AT: f32 = 148.0;
const NAME_AT: f32 = 166.0;
const OUTPUT_AT: f32 = 192.0;
const INPUT_AT: f32 = 236.0;
const DEVICES_AT: f32 = 260.0;
/// The parts' heights (pt), and the gap under each.
const NAME_H: f32 = 16.0;
const NAME_GAP: f32 = 2.0;
const OUTPUT_H: f32 = 16.0;
const OUTPUT_GAP: f32 = 4.0;
const DEVICE_ROW_H: f32 = 16.0;
const LEAST_DEVICES_H: f32 = 4.0 * DEVICE_ROW_H;
const DEVICES_GAP: f32 = 4.0;
const PAN_H: f32 = 22.0;
const PAN_GAP: f32 = 4.0;
const READOUT_H: f32 = 12.0;
const READOUT_GAP: f32 = 2.0;
const TOGGLES_H: f32 = 18.0;
const SENDS_H: f32 = 22.0;
const SENDS_GAP: f32 = 4.0;
const COMPACT_H: f32 = 12.0;
const COMPACT_GAP: f32 = 4.0;
/// The input block's parts (pt): caption 12, source dropdown 16, monitor 18, 3 pt between them.
const INPUT_CAPTION_H: f32 = 12.0;
const INPUT_SOURCE_H: f32 = 16.0;
const INPUT_MONITOR_H: f32 = 18.0;
const INPUT_GAP: f32 = 3.0;
const INPUT_BLOCK_H: f32 = INPUT_CAPTION_H + INPUT_GAP + INPUT_SOURCE_H + INPUT_GAP + INPUT_MONITOR_H;
const INPUT_GAP_TOGGLES: f32 = 4.0;
/// The scale's width, the meter's width (two 6 pt bars and a 2 pt gap), and the colour band's width (pt).
const SCALE_W: f32 = 14.0;
const METER_W: f32 = 14.0;
const BAND_W: f32 = 5.0;
/// The content's left inset (pt): the colour band, and 1 pt clear of it. The name bar spans the full width.
const CONTENT_INSET: f32 = 6.0;
/// The fader's least and tallest heights (pt) while the device list shows.
const LEAST_FADER: f32 = 48.0;
const TALLEST_FADER_WITH_DEVICES: f32 = 140.0;
/// The toggle row's gap (pt) between buttons, and the metronome's and `Unsolo All`'s widths (pt) on Main.
const TOGGLE_GAP: f32 = 2.0;
const METRONOME_W: f32 = 28.0;
const UNSOLO_W: f32 = 64.0;
/// A send field's rail: 1.5 pt tall, 4 pt in from each end, 1.5 pt up from the field's bottom.
const SEND_RAIL_H: f32 = 1.5;

/// The leaves of a strip. The four controls' ids are their channel param indices.
const FADER: NodeId = 0;
const PAN: NodeId = 1;
const MUTE: NodeId = 2;
const SOLO: NodeId = 3;
/// The flex spacer that holds the toggles at the bottom while the fader is gone (compact height).
const SPACER: NodeId = 5;
/// The name slot: the top 16 pt, the strip's width, shown at 166 pt and up.
const NAME: NodeId = 6;
/// The master's `Unsolo All`, in the toggles row where the other strips have track-on, Solo, Cue, Arm.
const UNSOLO: NodeId = 7;
/// The output row ("→" and "Main"), the device list, the dB readout, the fader scale, the meter.
const OUTPUT: NodeId = 8;
const DEVICES: NodeId = 9;
const READOUT: NodeId = 10;
const SCALE: NodeId = 11;
const METER: NodeId = 12;
/// Cue, Arm, the two send fields, the input block's caption, source and monitor, Main's crossfader and
/// metronome, the compact volume.
const CUE: NodeId = 13;
const ARM: NodeId = 14;
const SEND0: NodeId = 15;
const SEND1: NodeId = 16;
const INPUT_CAPTION: NodeId = 17;
const INPUT_SOURCE: NodeId = 18;
const MONITOR: NodeId = 19;
const CROSSFADER: NodeId = 20;
const METRONOME: NodeId = 21;
const COMPACT: NodeId = 22;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MixerState {
    /// How far the row is scrolled, in points: 0 ..= the last strip at the right edge, or past either end while a
    /// touch pulls it there and its spring brings it back.
    pub scroll: f32,
    /// The channel whose strip was tapped. A strip tap off its controls selects its channel.
    pub selected: Option<usize>,
    /// Wheel travel not yet turned into a step, in points: less than half a strip.
    pub wheel: f32,
    /// The pointer is over an overlay: the wheel is not the mixer's. The host sets it each frame.
    pub covered: bool,
    /// A strip control's touch (instance 0, its param), with the strip's channel: the host takes it.
    pub touch: Option<(usize, Touch)>,
    /// The row's scroll controller: the touch it has, its fling and spring.
    scroller: Scroller,
    /// The master's peak readout.
    peak: Peak,
    /// One meter hold per channel, by channel index: its held peaks and whether it clipped since the last
    /// tap on its meter. Grown as channels are added; a channel removed keeps its slot.
    meters: Vec<MeterHold>,
}

/// A strip meter's held state: the held peak per side, and whether a peak went over 0 dBFS since the last
/// tap on the meter (which turns its clip light out).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct MeterHold {
    peak: [Peak; 2],
    clipped: bool,
}

/// The master's held peak (#143): its level (linear), when it was taken (s), and whether a peak went over 0 dBFS since
/// the last tap on the master strip.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Peak {
    level: f32,
    at: f64,
    clipped: bool,
}

impl Peak {
    /// Takes this frame's `peak` at `now` (s) and returns the level to show: the held one, fallen at the meters'
    /// release once `hold` (s) is over, unless `peak` is louder.
    fn update(&mut self, peak: f32, now: f64, hold: f64) -> f32 {
        let fall = (now - self.at - hold).max(0.0) as f32;
        let shown = self.level * 10f32.powf(-RELEASE_DB_PER_S / 20.0 * fall);
        self.clipped |= peak > 1.0;
        if peak < shown {
            return shown;
        }
        (self.level, self.at) = (peak, now);
        peak
    }
}

/// A strip `h_pt` points tall, at `u_pt` points per U: the name bar (16 pt, full width, handled by
/// [`place_strip`]) over the content — output, device list, pan field, readout, the fader row (scale, fader,
/// meter), the input block, the toggles row, the sends row — each hidden below its height step; below 96 pt
/// a compact volume field and a spacer hold the toggles at the bottom. The fader is the flex row: it takes
/// what the fixed parts leave, at least 48 pt, and while the device list shows at most 140 pt, the list
/// taking the rest (at least four 16 pt rows where the height allows; under that the list hides and the fader
/// takes its room). The master's toggles row holds the metronome, the crossfader and `Unsolo All` instead.
fn strip_tree(h_pt: f32, u_pt: f32, master: bool, armable: bool, reserve_input: bool) -> Node {
    let u = |pt: f32| Size::U(pt / u_pt);
    let gap = |pt: f32| pt / u_pt;
    let show_fader = h_pt >= FADER_AT;
    let show_pan = h_pt >= PAN_AT;
    let show_sends = h_pt >= SENDS_AT;
    let show_output = h_pt >= OUTPUT_AT;
    let show_input = reserve_input && h_pt >= INPUT_AT;
    let show_devices = h_pt >= DEVICES_AT;
    // The fixed heights below the name, without the fader and the device list.
    let mut fixed = 0.0;
    if show_output {
        fixed += OUTPUT_H + OUTPUT_GAP;
    }
    if show_pan {
        fixed += PAN_H + PAN_GAP;
    }
    if show_fader {
        fixed += READOUT_H + READOUT_GAP;
    }
    if show_input {
        fixed += INPUT_BLOCK_H + INPUT_GAP_TOGGLES;
    }
    fixed += TOGGLES_H;
    if show_sends {
        fixed += SENDS_GAP + SENDS_H;
    }
    let content_h = h_pt - if h_pt >= NAME_AT { NAME_H + NAME_GAP } else { 0.0 };
    let rest = (content_h - fixed).max(0.0);
    // The fader's height and the list's, where the list shows: the list's gap under it is part of the
    // room the two share.
    let (fader_h, devices_h) = if show_devices {
        let both = rest - DEVICES_GAP;
        let fader = (both - LEAST_DEVICES_H).clamp(LEAST_FADER, TALLEST_FADER_WITH_DEVICES);
        let list = both - fader;
        if list >= DEVICE_ROW_H {
            (fader, list)
        } else {
            // Too low for even one device row (an audio strip at 260 pt): the fader takes the room.
            (rest, 0.0)
        }
    } else {
        (rest, 0.0)
    };
    // The fader's height is the flex row's share: `rest` less the list, which is `fader_h` by construction.
    let _ = fader_h;
    let mut rows: Vec<Node> = Vec::new();
    if show_output {
        rows.push(Node::leaf(OUTPUT).h(u(OUTPUT_H)).margins(0.0, 0.0, gap(OUTPUT_GAP), 0.0));
    }
    if devices_h > 0.0 {
        rows.push(Node::leaf(DEVICES).h(u(devices_h)).margins(0.0, 0.0, gap(DEVICES_GAP), 0.0));
    }
    if show_pan {
        rows.push(Node::leaf(PAN).h(u(PAN_H)).margins(0.0, 0.0, gap(PAN_GAP), 0.0));
    }
    if show_fader {
        rows.push(Node::leaf(READOUT).h(u(READOUT_H)).margins(0.0, 0.0, gap(READOUT_GAP), 0.0));
        rows.push(Node::hstack([
            Node::leaf(SCALE).w(u(SCALE_W)),
            Node::leaf(FADER),
            Node::leaf(METER).w(u(METER_W)),
        ]));
    } else {
        rows.push(Node::leaf(COMPACT).h(u(COMPACT_H)).margins(0.0, 0.0, gap(COMPACT_GAP), 0.0));
        rows.push(Node::leaf(SPACER));
    }
    if show_input {
        rows.push(
            Node::vstack([
                Node::leaf(INPUT_CAPTION)
                    .h(u(INPUT_CAPTION_H))
                    .margins(0.0, 0.0, gap(INPUT_GAP), 0.0),
                Node::leaf(INPUT_SOURCE)
                    .h(u(INPUT_SOURCE_H))
                    .margins(0.0, 0.0, gap(INPUT_GAP), 0.0),
                Node::leaf(INPUT_MONITOR).h(u(INPUT_MONITOR_H)),
            ])
            .h(u(INPUT_BLOCK_H))
            .margins(0.0, 0.0, gap(INPUT_GAP_TOGGLES), 0.0),
        );
    }
    // The toggles row is 18 pt; the sends row 22 pt, 4 pt under it.
    if master {
        rows.push(
            Node::hstack([
                Node::leaf(METRONOME).w(u(METRONOME_W)),
                Node::leaf(CROSSFADER).ml(gap(TOGGLE_GAP)),
                Node::leaf(UNSOLO).w(u(UNSOLO_W)).ml(gap(TOGGLE_GAP)),
            ])
            .h(u(TOGGLES_H)),
        );
    } else {
        // Solo, Cue and Arm take a fifth each on an armable track (a quarter each without Arm) and
        // track-on the rest, 2 pt apart.
        let share = if armable { 20.0 } else { 25.0 };
        let mut toggles = vec![
            Node::leaf(MUTE),
            Node::leaf(SOLO).w(Size::Percent(share)).ml(gap(TOGGLE_GAP)),
            Node::leaf(CUE).w(Size::Percent(share)).ml(gap(TOGGLE_GAP)),
        ];
        if armable {
            toggles.push(Node::leaf(ARM).w(Size::Percent(share)).ml(gap(TOGGLE_GAP)));
        }
        rows.push(Node::hstack(toggles).h(u(TOGGLES_H)));
    }
    if show_sends {
        rows.push(
            Node::hstack([
                Node::leaf(SEND0),
                Node::leaf(SEND1).ml(gap(SENDS_GAP)),
            ])
            .h(u(SENDS_H))
            .margins(gap(SENDS_GAP), 0.0, 0.0, 0.0),
        );
    }
    Node::vstack(rows)
}

/// The rects (points) of the parts a strip in `rect` shows, in drawing order, spacers left out. The name bar
/// spans the strip's full width; the rest sits past the colour band.
fn place_strip(
    rect: Rect,
    u_px: f32,
    u_pt: f32,
    master: bool,
    armable: bool,
    reserve_input: bool,
) -> Vec<(NodeId, Rect)> {
    let ppp = u_px / u_pt;
    let name = rect.height() >= NAME_AT;
    let name_part = if name { NAME_H + NAME_GAP } else { 0.0 };
    let content = Rect::from_min_size(
        pos2(rect.left() + CONTENT_INSET, rect.top() + name_part),
        vec2(
            (rect.width() - CONTENT_INSET).max(0.0),
            (rect.height() - name_part).max(0.0),
        ),
    );
    let mut placed: Vec<(NodeId, Rect)> = layout(
        &strip_tree(rect.height(), u_pt, master, armable, reserve_input),
        content * ppp,
        u_px,
    )
    .into_iter()
    .filter(|(id, _)| *id != SPACER)
    .map(|(id, r)| (id, r / ppp))
    .collect();
    if name {
        placed.insert(
            0,
            (
                NAME,
                Rect::from_min_size(rect.min, vec2(rect.width(), NAME_H)),
            ),
        );
    }
    placed
}

/// A strip's name for the name bar and the output row: its name, or the kind's fallback.
fn display_name(name: &str, kind: ChannelKind) -> &str {
    match (name, kind) {
        ("", ChannelKind::Master) => "MASTER",
        ("", ChannelKind::EffectTrack) => "AUX",
        ("", _) => "CHANNEL",
        (name, _) => name,
    }
}

/// The track-on label: the return's letter on a send channel, else the track's number (1-based, in mixer order).
fn track_label(song: &Song, channel: usize) -> String {
    let ch = &song.channels[channel];
    if ch.kind == ChannelKind::EffectTrack {
        display_name(&ch.name, ch.kind)
            .chars()
            .next()
            .unwrap_or('?')
            .to_string()
    } else {
        (channel + 1).to_string()
    }
}

/// The output row's name: the bus channel's name, or "Main" (the bus is −1, or the channel is gone).
/// Face-only: the row shows it, picking another output is not wired.
fn output_name(song: &Song, channel: usize) -> String {
    let bus = song.channels[channel].output_bus;
    if bus == -1 {
        return "Main".to_owned();
    }
    song.channels
        .iter()
        .find(|c| c.id == bus)
        .map_or("Main".to_owned(), |c| {
            display_name(&c.name, c.kind).to_owned()
        })
}

/// Scrolls the row by the touches over `rect` that no strip control takes ([`scroller`]: the toggles take only taps,
/// so their drags scroll too), and steps it by the wheel; the row is `content` points long. Returns where a strip tap
/// went down.
fn scroll_row(ui: &Ui, state: &mut MixerState, rect: Rect, content: f32, u: f32) -> Option<Pos2> {
    let mut axes = [
        Axis {
            pos: f64::from(state.scroll),
            zoom: 1.0,
            range: [0.0, f64::from(content)],
            zoom_range: [1.0; 2],
            view: rect.x_range(),
        },
        Axis::OFF,
    ];
    let zones = Zones {
        touch: [rect, Rect::NOTHING],
        ..Zones::NONE
    };
    let opts = scroller::Options {
        covered: state.covered,
        follow: false,
    };
    let id = ui.id().with("mixer");
    let report = (state.scroller).update(ui, id, u, &zones, &mut axes, opts);
    // One strip per half strip of accumulated wheel travel, so a trackpad's many small events don't each step (any
    // wheel event stops a fling, in the scroller).
    // ponytail: the remainder (< half a strip) waits for the next event however late; clear it after a pause
    // if stale travel is ever noticed.
    let wheel = ui.input(|i| i.raw_scroll_delta);
    if wheel != Vec2::ZERO && !state.covered && ui.rect_contains_pointer(rect) {
        let unit = STRIP_W * u;
        state.wheel += wheel.x + wheel.y;
        let steps = (state.wheel / (unit / 2.0)).trunc();
        state.wheel -= steps * unit / 2.0;
        if steps != 0.0 {
            let x = &mut axes[X];
            x.pos = (x.pos - f64::from(steps * unit)).clamp(x.range[0], x.max());
        }
    }
    state.scroll = axes[X].pos as f32;
    report.tap.filter(|t| !t.long).map(|t| t.at)
}

/// Draws the mixer in `rect`, each strip with its channel strip's `meters` (instance 0) while the audio runs, and returns
/// the channel params the user changed this frame, already written to `song`, as `(channel, param index, new value)`.
/// Sends report as param `0x2000 + target channel id`, like the header's send fields.
pub fn show(
    ui: &mut Ui,
    cx: &UiCtx,
    song: &mut Song,
    state: &mut MixerState,
    rect: Rect,
    meters: Option<&[ModuleMeter]>,
) -> Vec<(usize, i32, f32)> {
    let (m, colors) = (cx.m, &cx.theme.colors);
    let unit = m.u(STRIP_W);
    // Before the strips' controls: the row gets the touches that start between them, and the drags of the toggles.
    let base = ui.id().with("mixer");
    let content = song.channels.len() as f32 * unit;
    let tap = scroll_row(ui, state, rect, content, m.u(1.0));
    let soloed = any_soloed(song);
    let mut unsolo = false;
    let [left, right] = mini_mixer::meter_peaks(meters, 0);
    let peak = state.peak.update(left.max(right), ui.input(|i| i.time), PEAK_HOLD);
    // Over −60 dB, where the meters' law starts; it falls to there even with no more input to repaint for.
    let peak = (mini_mixer::meter(peak) > 0.0).then(|| {
        ui.ctx().request_repaint();
        Fmt::new(1, " dB")
            .sign(Sign::Positive)
            .apply(f64::from(20.0 * peak.log10()))
    });
    // While any strip shows the input block, every strip keeps its room, so the controls stay in line.
    let reserve_input = song
        .channels
        .iter()
        .any(|c| c.kind == ChannelKind::AudioRecord);
    if state.meters.len() < song.channels.len() {
        state.meters.resize_with(song.channels.len(), MeterHold::default);
    }

    ui.painter()
        .rect_filled(rect, 0.0, colors.module_fill.to_color32());
    let mut ui = ui.new_child(UiBuilder::new().max_rect(rect));
    ui.set_clip_rect(rect.intersect(ui.clip_rect()));
    let mut changes = Vec::new();
    // In rack order, which a playlist move leaves alone: the file order is the mixer's.
    for (p, i) in song.rack_order().into_iter().enumerate() {
        let left = rect.left() + p as f32 * unit - state.scroll;
        if left >= rect.right() || left + unit <= rect.left() {
            continue;
        }
        let strip = Rect::from_min_size(pos2(left, rect.top()), vec2(unit, rect.height()));
        let channel_rgba = channel_color(song.channels[i].hue, cx.theme);
        let color = channel_rgba.to_color32();
        let master = song.channels[i].kind == ChannelKind::Master;
        let armable = song.channels[i].kind.plays_notes()
            || song.channels[i].kind == ChannelKind::AudioRecord;
        let audio = song.channels[i].kind == ChannelKind::AudioRecord;
        let track_no = track_label(song, i);
        let out_name = output_name(song, i);
        // The sends to returns, with the return's letter and its file id: (letter, target id, send index).
        let send_info: Vec<(char, i32, usize)> = return_sends(song, i)
            .into_iter()
            .map(|(send_i, target)| {
                let name = display_name(
                    &song.channels[target].name,
                    song.channels[target].kind,
                );
                (
                    name.chars().next().unwrap_or('?'),
                    song.channels[target].id,
                    send_i,
                )
            })
            .collect();
        let peaks = mini_mixer::meter_peaks(meters, i);
        let channel = &mut song.channels[i];
        let name = display_name(&channel.name, channel.kind);
        let muted = channel.params.0[2] > 0.5;
        let links = links::links(&channel.file.cc_links);
        let params = &mut channel.params.0;
        let file = &mut channel.file;
        let placed = place_strip(strip, m.u_px(), m.u(1.0), master, armable, reserve_input);
        // The colour band down the strip's left edge: Suhina's `color_picker::fill` — the raw
        // track colour, 55 % of it over `control.background` while muted.
        ui.painter().rect_filled(
            Rect::from_x_y_ranges(strip.left()..=strip.left() + BAND_W, strip.y_range()),
            0.0,
            if muted {
                mix(colors.control_fill, channel_rgba, 0.55).to_color32()
            } else {
                color
            },
        );
        // A tap on the strip that no control is under: track-on, Solo, Cue, Arm, the fader, the pan field,
        // the compact volume, the sends, the monitor and the device list take their own taps; the meter's
        // tap clears its clip light as well as selecting.
        if let Some(p) = tap
            && strip.contains(p)
            && !(placed.iter()).any(|&(leaf, r)| {
                matches!(
                    leaf,
                    FADER | PAN | MUTE | SOLO | CUE | ARM | UNSOLO | SEND0 | SEND1 | MONITOR | COMPACT
                        | DEVICES
                ) && r.contains(p)
            })
        {
            state.selected = Some(i);
            state.peak.clipped &= !master;
        }
        let mut fader_rect = Rect::NOTHING;
        let mut reported: Option<(i32, f32)> = None;
        for (leaf, r) in placed {
            let (id, r) = (base.with((i, leaf)), r);
            // Each control is bound to its strip's channel param `leaf` (instance 0).
            let control = |label, default| Control {
                menu: ParamMenu::bound(links::has(&links, 0, leaf as i32)),
                fine_tune: fine_tune::channel_param(leaf as i32),
                ..Control::new(id, r, label, color, default)
            };
            match leaf {
                // The name bar: the track colour at 82% over the panel, the muted grey while off, in
                // the ink that reads on it, 12 pt left, 4 pt in, truncated keeping 5 tail characters;
                // the level while the fader is held, else the master's peak. Red on the master after an over.
                NAME => {
                    let fader = ui.ctx().read_response(base.with((i, FADER)));
                    let level = CHANNEL_PARAMS[0].display_text(params[0]);
                    let held = fader.is_some_and(|f| f.is_pointer_button_down_on());
                    let text = match &peak {
                        _ if held => level.as_str(),
                        Some(peak) if master => peak,
                        _ => name,
                    };
                    // Suhina's `color_picker::fill`: the raw track colour while on, 55 % of it
                    // over `control.background` while muted — not the Arrangement header's
                    // 82 % tint.
                    let fill = if master && state.peak.clipped {
                        RECORD_COLOR
                    } else if muted {
                        mix(colors.control_fill, channel_rgba, 0.55)
                    } else {
                        channel_rgba
                    };
                    ui.painter().rect_filled(r, 0.0, fill.to_color32());
                    let ink = if master && state.peak.clipped {
                        colors.background.to_color32()
                    } else {
                        ink_on(fill, cx.theme).to_color32()
                    };
                    widgets::truncated(
                        ui.painter(),
                        r.shrink2(vec2(4.0, 0.0)),
                        Align2::LEFT_CENTER,
                        text,
                        m.font_id(FontSize::Pt12),
                        ink,
                        5,
                    );
                }
                // Face-only: "→" and the output's name. Picking another output is not wired.
                OUTPUT => {
                    let font = m.font_id(FontSize::Pt12);
                    ui.painter().text(
                        pos2(r.left() + 4.0, r.center().y),
                        Align2::LEFT_CENTER,
                        "→",
                        font.clone(),
                        colors.text_hint.to_color32(),
                    );
                    widgets::truncated(
                        ui.painter(),
                        r.with_min_x(r.left() + 16.0),
                        Align2::LEFT_CENTER,
                        &out_name,
                        font,
                        colors.text.to_color32(),
                        5,
                    );
                }
                // One 16 pt row per device in chain order, clipped where the list ends; "No devices"
                // when the chain is empty. A click selects the track (picking the device itself is
                // face-only: Honeydew has no strip device selection to wire it to).
                DEVICES => {
                    let clip = r.intersect(ui.clip_rect());
                    let painter = ui.painter().with_clip_rect(clip);
                    let modules = &channel.rack.modules;
                    if modules.is_empty() {
                        widgets::truncated(
                            &painter,
                            r.shrink2(vec2(4.0, 0.0)),
                            Align2::LEFT_CENTER,
                            "No devices",
                            m.font_id(FontSize::Pt12),
                            colors.text_hint.to_color32(),
                            5,
                        );
                    }
                    for (idx, module) in modules.iter().enumerate() {
                        let row = Rect::from_min_size(
                            pos2(r.left(), r.top() + idx as f32 * DEVICE_ROW_H),
                            vec2(r.width(), DEVICE_ROW_H),
                        );
                        if !row.intersects(clip) {
                            continue;
                        }
                        if row.top() >= r.bottom() {
                            break;
                        }
                        let response = ui.interact(
                            row.intersect(clip),
                            base.with((i, DEVICES, idx)),
                            Sense::click(),
                        );
                        if response.clicked() {
                            state.selected = Some(i);
                        }
                        let enabled =
                            module.params.first().copied().unwrap_or(1.0) > 0.5;
                        let ink = if enabled {
                            colors.text.to_color32()
                        } else {
                            colors.text_hint.to_color32()
                        };
                        let font = m.font_id(FontSize::Pt12);
                        widgets::truncated(
                            &painter,
                            row.shrink2(vec2(4.0, 0.0)),
                            Align2::LEFT_CENTER,
                            module.title(),
                            font,
                            ink,
                            5,
                        );
                        if module.file.plugin.is_some() {
                            painter.text(
                                row.shrink2(vec2(4.0, 0.0)).right_center(),
                                Align2::RIGHT_CENTER,
                                "plug-in",
                                m.font_id(FontSize::Pt12),
                                colors.text_hint.to_color32(),
                            );
                        }
                    }
                }
                // Suhina's pan field, as the header's: a flat field with centre ticks and a thin bar
                // along its bottom, the value centred on it. The drag law is the slider's, as before.
                PAN => {
                    let c = control("", 0.5);
                    let pan = |v| CHANNEL_PARAMS[1].display_text(v);
                    if widgets::h_slider(&mut ui, cx, &c, &mut params[1], pan).changed() {
                        reported = Some((PAN as i32, params[1]));
                    }
                }
                // The dB readout over the fader, 12 pt centred: the Level text (`-inf.` at the bottom
                // of its law; the law's floor is −60 dB, so Suhina's "below −70 dB" never reads).
                READOUT => {
                    let text = CHANNEL_PARAMS[0].display_text(params[0]);
                    ui.painter().text(
                        r.center(),
                        Align2::CENTER_CENTER,
                        text,
                        m.font_id(FontSize::Pt12),
                        colors.text.to_color32(),
                    );
                }
                // The scale beside the fader is drawn by Worker's A helper, over the fader's track.
                SCALE => {}
                // Reset to 0.85312, unity, not the 0.8531 a new channel stores.
                FADER => {
                    fader_rect = r;
                    let c = control("", widgets::UNITY);
                    let level = |v| CHANNEL_PARAMS[0].display_text(v);
                    if widgets::fader(&mut ui, cx, &c, &mut params[0], level).changed() {
                        reported = Some((FADER as i32, params[0]));
                    }
                    widgets::fader_scale(&mut ui, cx, widgets::fader_track(r, m));
                }
                // Two 6 pt bars with a 2 pt gap over the fader's track, green below −3 dB and gold
                // above it, the held peak a 1 px line for 1.5 s, a 3 px clip light on top that a click
                // turns out. Peak-only: MeterSnapshot carries no RMS, so Suhina's full-strength RMS
                // overlay over the 45% peak cannot be drawn (needs an audio-engine change).
                METER => {
                    let now = ui.input(|i| i.time);
                    let hold = &mut state.meters[i];
                    let mut held = [0.0f32; 2];
                    for (s, p) in peaks.into_iter().enumerate() {
                        held[s] = hold.peak[s].update(p, now, PEAK_HOLD_STRIP);
                    }
                    if peaks.iter().any(|&p| p > 1.0) {
                        hold.clipped = true;
                    }
                    let response = ui.interact(r, id, Sense::click());
                    if response.clicked() {
                        hold.clipped = false;
                    }
                    let clipped = hold.clipped;
                    let painter = ui.painter();
                    let track = widgets::fader_track(fader_rect, m);
                    let light = Rect::from_min_size(
                        pos2(r.left(), r.top()),
                        vec2(r.width(), 3.0),
                    );
                    painter.rect_filled(
                        light,
                        0.0,
                        if clipped {
                            RECORD_COLOR.to_color32()
                        } else {
                            colors.control_fill.to_color32()
                        },
                    );
                    let bars = Rect::from_min_max(
                        pos2(r.left(), track.top().max(light.bottom() + 1.0)),
                        pos2(r.right(), track.bottom()),
                    );
                    for (s, p) in peaks.into_iter().enumerate() {
                        let x = bars.left() + s as f32 * 8.0;
                        let fill = mini_mixer::meter(p);
                        let green = fill.min(METER_HOT) * bars.height();
                        let gold = (fill - METER_HOT).max(0.0) * bars.height();
                        if green > 0.0 {
                            painter.rect_filled(
                                Rect::from_min_size(
                                    pos2(x, bars.bottom() - green),
                                    vec2(6.0, green),
                                ),
                                0.0,
                                colors.meter_normal.to_color32(),
                            );
                        }
                        if gold > 0.0 {
                            painter.rect_filled(
                                Rect::from_min_size(
                                    pos2(x, bars.bottom() - green - gold),
                                    vec2(6.0, gold),
                                ),
                                0.0,
                                colors.meter_hot.to_color32(),
                            );
                        }
                        let held_fill = mini_mixer::meter(held[s]);
                        if held_fill > 0.0 {
                            let y = bars.bottom() - held_fill * bars.height();
                            let ink = if held_fill > METER_HOT {
                                colors.meter_hot
                            } else {
                                colors.meter_normal
                            };
                            painter.rect_filled(
                                Rect::from_min_size(pos2(x, y), vec2(6.0, 1.0)),
                                0.0,
                                ink.to_color32(),
                            );
                        }
                    }
                    if peaks
                        .iter()
                        .chain(held.iter())
                        .any(|&p| mini_mixer::meter(p) > 0.0)
                    {
                        ui.ctx().request_repaint();
                    }
                }
                // The compact volume, below 96 pt: the level field with its value on it, dragged as a
                // slider on the fader curve, as the header's level field. Bound to Level (param 0).
                COMPACT => {
                    let mut c = Control {
                        menu: ParamMenu::bound(links::has(&links, 0, FADER as i32)),
                        fine_tune: true,
                        ..Control::new(id, r, "", color, widgets::UNITY)
                    };
                    c.fill_map = Some(|v| {
                        widgets::volume_position(f64::from(channel_level_db(v)))
                    });
                    let level = |v| CHANNEL_PARAMS[0].display_text(v);
                    if widgets::h_slider(&mut ui, cx, &c, &mut params[0], level).changed() {
                        reported = Some((FADER as i32, params[0]));
                    }
                }
                // Suhina's track-on toggle: the track's number (a return's letter), lit in
                // `control_selected` while the track is on, dimmed while muted. It is the mute, param 2.
                MUTE => {
                    let on = params[2] < 0.5;
                    let menu = ParamMenu::bound(links::has(&links, 0, MUTE as i32));
                    let b = Button {
                        font: FontSize::Pt12,
                        fill_on: colors.control_selected.to_color32(),
                        fill_off: colors.control_fill.to_color32(),
                        text_on: colors.background.to_color32(),
                        text_off: Some(
                            mix(colors.text, colors.background, 0.5).to_color32(),
                        ),
                        menu,
                        ..Button::new(id, r, &track_no, false, colors)
                    };
                    if widgets::button(&mut ui, cx, &b, on).clicked() {
                        params[2] = if on { 1.0 } else { 0.0 };
                        reported = Some((MUTE as i32, params[2]));
                    }
                }
                // The mixer's Solo is a text toggle, "S", 12 pt (Camila's one-size rule). Note: a text
                // toggle has no fill, so the on state is lit text rather than Suhina's accent fill.
                SOLO => {
                    let c = Control {
                        label_font: FontSize::Pt12,
                        ..control("S", 0.0)
                    };
                    if widgets::text_toggle(&mut ui, cx, &c, &mut params[3]).changed() {
                        reported = Some((SOLO as i32, params[3]));
                    }
                }
                // Cue: the text "C", 12 pt, lit in `control_selected` while cueing. A file flag, not a
                // param: written straight to the song (see the module docs).
                CUE => {
                    let cued = file.cue;
                    let response = ui.interact(r, id, Sense::click());
                    let (fill, ink) = if cued {
                        (colors.control_selected, colors.background)
                    } else if response.hovered() {
                        (colors.menu_fill, colors.text_secondary)
                    } else {
                        (colors.control_fill, colors.text_secondary)
                    };
                    ui.painter().rect_filled(r, 0.0, fill.to_color32());
                    ui.painter().text(
                        r.center(),
                        Align2::CENTER_CENTER,
                        "C",
                        m.font_id(FontSize::Pt12),
                        ink.to_color32(),
                    );
                    if response.clicked() {
                        file.cue = !cued;
                    }
                }
                // Arm: Suhina's ring with a dot, lit in the recording colours while armed. Only on an
                // armable track; the leaf is not placed otherwise.
                ARM => {
                    let armed = file.record_armed;
                    let response = ui.interact(r, id, Sense::click());
                    let (fill, ring_ink) = if armed {
                        (colors.recording_background, colors.recording)
                    } else if response.hovered() {
                        (colors.menu_fill, colors.text_secondary)
                    } else {
                        (colors.control_fill, colors.text_secondary)
                    };
                    ui.painter().rect_filled(r, 0.0, fill.to_color32());
                    let radius = (r.width().min(r.height()) * 0.22).clamp(2.5, 4.0);
                    let center = r.center();
                    ui.painter().circle_stroke(
                        center,
                        radius,
                        Stroke::new(1.2, ring_ink.to_color32()),
                    );
                    if armed {
                        ui.painter()
                            .circle_filled(center, radius, colors.recording.to_color32());
                    }
                    if response.clicked() {
                        file.record_armed = !armed;
                    }
                }
                // A send field to a return: the return's letter and the level in dB over a small rail
                // along the bottom, as the header's send tile. The drag law is the header's (the level
                // is param `0x2000 + target`). No return sends: "A −inf / B −inf", face-only.
                SEND0 | SEND1 => {
                    let idx = if leaf == SEND0 { 0 } else { 1 };
                    match send_info.get(idx) {
                        Some(&(letter, target_id, send_i)) => {
                            let menu = ParamMenu::bound(links::has(
                                &links,
                                0,
                                0x2000 + target_id,
                            ));
                            let display = |v| CHANNEL_PARAMS[0].display_text(v);
                            let c = Control {
                                menu,
                                ..Control::new(id, r, "", color, 0.8531)
                            };
                            let send = &mut file.sends[send_i];
                            let changed = widgets::h_slider(
                                &mut ui,
                                cx,
                                &c,
                                &mut send.level,
                                display,
                            )
                            .changed();
                            let level = send.level;
                            send_face(
                                ui.painter(),
                                r,
                                letter,
                                level,
                                colors,
                                cx.theme,
                                m,
                            );
                            if changed {
                                reported = Some((0x2000 + target_id, level));
                            }
                        }
                        None => {
                            let letter = if idx == 0 { 'A' } else { 'B' };
                            send_face(
                                ui.painter(),
                                r,
                                letter,
                                0.0,
                                colors,
                                cx.theme,
                                m,
                            );
                        }
                    }
                }
                // The input block's caption. On a non-audio strip the block keeps its room, empty.
                INPUT_CAPTION => {
                    if audio {
                        ui.painter().text(
                            r.shrink2(vec2(4.0, 0.0)).left_center(),
                            Align2::LEFT_CENTER,
                            "Audio From",
                            m.font_id(FontSize::Pt12),
                            colors.text_hint.to_color32(),
                        );
                    }
                }
                // The input source dropdown, face-only: Honeydew has no audio-input model to pick from.
                INPUT_SOURCE => {
                    if audio {
                        ui.painter().rect_filled(r, 0.0, colors.control_fill.to_color32());
                        ui.painter().text(
                            r.shrink2(vec2(4.0, 0.0)).left_center(),
                            Align2::LEFT_CENTER,
                            "—",
                            m.font_id(FontSize::Pt12),
                            colors.text.to_color32(),
                        );
                    }
                }
                // The monitor, On/Off: Honeydew's monitoring is a flag, where Suhina's is In/Auto/Off.
                MONITOR => {
                    if audio {
                        let on = file.input_monitoring;
                        let response = ui.interact(r, id, Sense::click());
                        let (fill, ink) = if on {
                            (colors.control_active, colors.text)
                        } else if response.hovered() {
                            (colors.menu_fill, colors.text_secondary)
                        } else {
                            (colors.control_fill, colors.text_secondary)
                        };
                        ui.painter().rect_filled(r, 0.0, fill.to_color32());
                        ui.painter().text(
                            r.center(),
                            Align2::CENTER_CENTER,
                            if on { "On" } else { "Off" },
                            m.font_id(FontSize::Pt12),
                            ink.to_color32(),
                        );
                        if response.clicked() {
                            file.input_monitoring = !on;
                        }
                    }
                }
                // Main's A–B crossfader, face-only: Honeydew has no crossfader model.
                CROSSFADER => {
                    let painter = ui.painter();
                    painter.rect_filled(r, 0.0, colors.control_fill.to_color32());
                    let font = m.font_id(FontSize::Pt12);
                    painter.text(
                        pos2(r.left() + 4.0, r.center().y),
                        Align2::LEFT_CENTER,
                        "A",
                        font.clone(),
                        colors.text_hint.to_color32(),
                    );
                    painter.text(
                        pos2(r.right() - 4.0, r.center().y),
                        Align2::RIGHT_CENTER,
                        "B",
                        font,
                        colors.text_hint.to_color32(),
                    );
                    let handle = Rect::from_center_size(
                        r.center(),
                        vec2(8.0, (r.height() - 4.0).max(0.0)),
                    );
                    painter.rect_filled(
                        handle,
                        1.0,
                        colors.control_selected.to_color32(),
                    );
                }
                // Main's metronome, face-only: no clean toggle exists here (the level and the flag
                // live in the app's settings and audio engine, not in this view).
                METRONOME => {
                    ui.painter().rect_filled(r, 0.0, colors.control_fill.to_color32());
                    ui.painter().text(
                        r.center(),
                        Align2::CENTER_CENTER,
                        "M",
                        m.font_id(FontSize::Pt12),
                        colors.text_hint.to_color32(),
                    );
                }
                UNSOLO => {
                    unsolo |= unsolo_button(&mut ui, cx, id, r, soloed);
                }
            }
            if let Some((param, value)) = reported.take() {
                changes.push((i, param, value));
            }
            // A bound control's press or parameter-menu pick, for the app's recent control. Cue, Arm
            // and the monitor are file flags, not params, and take no touch.
            let touch_param = match leaf {
                SEND0 => send_info.first().map(|&(_, target, _)| 0x2000 + target),
                SEND1 => send_info.get(1).map(|&(_, target, _)| 0x2000 + target),
                FADER | PAN | MUTE | SOLO => Some(leaf as i32),
                COMPACT => Some(FADER as i32),
                _ => None,
            };
            if let Some(param) = touch_param {
                let target = AutomationTarget {
                    instance_id: 0,
                    param,
                };
                if let Some(touch) = Touch::new(target, widgets::signal(&ui, id)) {
                    state.touch = Some((i, touch));
                }
            }
        }
    }
    let solo_taps: Vec<usize> = (changes.iter()).filter(|c| c.1 == 3).map(|c| c.0).collect();
    for x in solo_taps {
        changes.extend(smart_solo(song, x).into_iter().map(|(c, v)| (c, 3, v)));
    }
    if unsolo {
        changes.extend(unsolo_all(song).into_iter().map(|c| (c, 3, 0.0)));
    }
    #[cfg(any(target_arch = "wasm32", test))]
    crate::app::live::mixer(
        &ui,
        cx,
        song,
        (rect, unit, state.scroll),
        base,
        state.covered,
    );
    changes
}

/// A send field's face, as the header's send tile ([`mini_mixer`]): the return's letter left and the level
/// in dB right, over a 1.5 pt rail along the bottom filled by the level over −70…0 dB. Straight on the
/// strip's background, with no tile of its own.
fn send_face(
    painter: &eframe::egui::Painter,
    rect: Rect,
    letter: char,
    level: f32,
    colors: &crate::theme::ThemeColors,
    theme: &crate::theme::Theme,
    m: &Metrics,
) {
    let bg = colors.module_fill;
    let pointer = ink_on(bg, theme);
    let rail = Rect::from_min_max(
        pos2(rect.left() + 4.0, rect.bottom() - 3.0),
        pos2(rect.right() - 4.0, rect.bottom() - SEND_RAIL_H),
    );
    let quiet = mix(bg, pointer, 0.25);
    painter.rect_filled(rail, 1.0, quiet.to_color32());
    let position = if level > 0.0 {
        ((f64::from(channel_level_db(level)) - -70.0) / (0.0 - -70.0)) as f32
    } else {
        0.0
    }
    .clamp(0.0, 1.0);
    let fill = Rect::from_min_size(rail.min, vec2(rail.width() * position, rail.height()));
    if fill.width() >= 1.0 {
        painter.rect_filled(fill, 1.0, mix(quiet, pointer, 0.4).to_color32());
    }
    let text = rect.translate(vec2(0.0, -1.0));
    // One size for all strip text (Camila): 12 pt.
    let font = m.font_id(FontSize::Pt12);
    painter.text(
        text.left_center(),
        Align2::LEFT_CENTER,
        letter.to_string(),
        font.clone(),
        colors.text_hint.to_color32(),
    );
    painter.text(
        text.right_center(),
        Align2::RIGHT_CENTER,
        CHANNEL_PARAMS[0].display_text(level),
        font,
        pointer.to_color32(),
    );
}

/// A Solo value that solos its channel: the mix rule's > 0.5.
fn soloed(v: f32) -> bool {
    v > 0.5
}

/// Whether a non-master channel is soloed: `Unsolo All` takes input only then.
pub fn any_soloed(song: &Song) -> bool {
    (song.channels.iter()).any(|c| c.kind != ChannelKind::Master && soloed(c.params.0[3]))
}

/// The channels `x` reaches through routing, transitively, as indices: the targets of all its sends (enabled or not, at
/// any level) and of its drum pads' sends, then theirs. Never the master, never `x` itself.
fn downstream(song: &Song, x: usize) -> Vec<usize> {
    let index =
        |id: i32| (song.channels.iter()).position(|c| c.id == id && c.kind != ChannelKind::Master);
    let targets = |i: usize| {
        let c = &song.channels[i];
        let sends = c.file.sends.iter().map(|s| s.target_channel_id);
        let pads = (c.drum_kit.iter()).flat_map(|kit| kit.slots.iter().map(|s| s.file.send_target));
        sends.chain(pads).filter_map(index).collect::<Vec<_>>()
    };
    let (mut found, mut next) = (Vec::new(), vec![x]);
    while let Some(i) = next.pop() {
        for t in targets(i) {
            if t != x && !found.contains(&t) {
                found.push(t);
                next.push(t);
            }
        }
    }
    found
}

/// Smart solo, after a `Solo` tap (the main mixer's or an expanded track header's) set channel `x`'s Solo: the solos it
/// changes besides, already written to `song`, as (channel, value).
/// - Turned on: unless a channel upstream of `x` (one that reaches it, [`downstream`]) is soloed, every channel `x`
///   reaches is soloed too.
/// - Turned off: unless an upstream channel is soloed, when some of the reached channels are soloed and some not, they
///   are all soloed and the tap is refused (`x` stays soloed; a second tap unsolos); otherwise they are all unsoloed.
///   This unsolos a bus that another soloed channel also feeds.
///
/// Each change is an ordinary Solo change; drum-pad solos are never touched.
pub fn smart_solo(song: &mut Song, x: usize) -> Vec<(usize, f32)> {
    if song.channels[x].kind == ChannelKind::Master {
        return Vec::new();
    }
    let on = soloed(song.channels[x].params.0[3]);
    let upstream = (0..song.channels.len()).any(|u| {
        u != x && soloed(song.channels[u].params.0[3]) && downstream(song, u).contains(&x)
    });
    if upstream {
        return Vec::new();
    }
    let down = downstream(song, x);
    let solos: Vec<bool> = (down.iter())
        .map(|&d| soloed(song.channels[d].params.0[3]))
        .collect();
    let mixed = solos.contains(&true) && solos.contains(&false);
    let (to, refuse) = match (on, mixed) {
        (true, _) => (1.0, false),
        (false, true) => (1.0, true),
        (false, false) => (0.0, false),
    };
    let mut changes = Vec::new();
    for d in down.into_iter().chain(refuse.then_some(x)) {
        let solo = &mut song.channels[d].params.0[3];
        if *solo != to {
            *solo = to;
            changes.push((d, to));
        }
    }
    changes
}

/// `Unsolo All`: every soloed non-master channel's Solo goes to 0. The channels it changed.
pub fn unsolo_all(song: &mut Song) -> Vec<usize> {
    let mut changed = Vec::new();
    for (i, c) in song.channels.iter_mut().enumerate() {
        if c.kind != ChannelKind::Master && soloed(c.params.0[3]) {
            c.params.0[3] = 0.0;
            changed.push(i);
        }
    }
    changed
}

/// The `Unsolo All` text button in `rect` (`moduleFill`, a `text` label): it never latches, and takes input only while
/// `enabled` (a non-master channel is soloed). Disabled, it is drawn at the disabled alpha. Whether it was tapped.
pub fn unsolo_button(ui: &mut Ui, cx: &UiCtx, id: Id, rect: Rect, enabled: bool) -> bool {
    let c = &cx.theme.colors;
    let b = Button {
        // One size for all header text (Camila): 12 pt.
        font: FontSize::Pt12,
        fill_off: c.module_fill.to_color32(),
        disabled: !enabled,
        ..Button::new(id, rect, "Unsolo All", false, c)
    };
    let mut ui = ui.new_child(UiBuilder::new().max_rect(rect));
    if !enabled {
        ui.multiply_opacity(DISABLED_ALPHA);
    }
    widgets::button(&mut ui, cx, &b, false).clicked()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::metrics::{DEFAULT_UI_SCALE, FontSize, Metrics};
    use crate::song::{ChannelParams, SynthKind};
    use crate::theme::theme_by_id;
    use crate::ui::ctrl_menu::CtrlAction;
    use crate::ui::layout::rect_of;
    use crate::ui::offscreen::key_tap;
    use eframe::egui::epaint::ClippedShape;
    use eframe::egui::{
        self, Color32, Context, Event, Modifiers, MouseWheelUnit, PointerButton, Pos2, RawInput,
        Shape,
    };

    /// `U` at ppp 1.
    const U: f32 = 32.0;
    const UNIT: f32 = STRIP_W * U;
    /// The wheel travel that steps the row by one strip.
    const HALF: f32 = UNIT / 2.0;

    fn ids(h: f32, master: bool) -> Vec<NodeId> {
        ids_with(h, master, !master, false)
    }

    fn ids_with(h: f32, master: bool, armable: bool, reserve_input: bool) -> Vec<NodeId> {
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(UNIT, h));
        place_strip(rect, U, U, master, armable, reserve_input)
            .into_iter()
            .map(|(id, _)| id)
            .collect()
    }

    #[test]
    fn each_part_hides_at_its_height_threshold() {
        // At its threshold a part shows; one point shorter, it hides. Heights in points (U = 32).
        // The full strip, top to bottom: name, output, devices, pan, readout, scale, fader, meter,
        // track-on, Solo, Cue, Arm, the two sends.
        let all = [
            NAME, OUTPUT, DEVICES, PAN, READOUT, SCALE, FADER, METER, MUTE, SOLO, CUE, ARM,
            SEND0, SEND1,
        ];
        assert_eq!(ids(400.0, false), all);
        assert_eq!(ids(260.0, false), all);
        assert_eq!(
            ids(259.0, false),
            [NAME, OUTPUT, PAN, READOUT, SCALE, FADER, METER, MUTE, SOLO, CUE, ARM, SEND0, SEND1]
        );
        assert_eq!(
            ids(192.0, false),
            [NAME, OUTPUT, PAN, READOUT, SCALE, FADER, METER, MUTE, SOLO, CUE, ARM, SEND0, SEND1]
        );
        assert_eq!(
            ids(191.0, false),
            [NAME, PAN, READOUT, SCALE, FADER, METER, MUTE, SOLO, CUE, ARM, SEND0, SEND1]
        );
        assert_eq!(
            ids(166.0, false),
            [NAME, PAN, READOUT, SCALE, FADER, METER, MUTE, SOLO, CUE, ARM, SEND0, SEND1]
        );
        assert_eq!(
            ids(165.0, false),
            [PAN, READOUT, SCALE, FADER, METER, MUTE, SOLO, CUE, ARM, SEND0, SEND1]
        );
        assert_eq!(
            ids(148.0, false),
            [PAN, READOUT, SCALE, FADER, METER, MUTE, SOLO, CUE, ARM, SEND0, SEND1]
        );
        assert_eq!(
            ids(147.0, false),
            [PAN, READOUT, SCALE, FADER, METER, MUTE, SOLO, CUE, ARM]
        );
        assert_eq!(
            ids(122.0, false),
            [PAN, READOUT, SCALE, FADER, METER, MUTE, SOLO, CUE, ARM]
        );
        assert_eq!(
            ids(121.0, false),
            [READOUT, SCALE, FADER, METER, MUTE, SOLO, CUE, ARM]
        );
        assert_eq!(
            ids(96.0, false),
            [READOUT, SCALE, FADER, METER, MUTE, SOLO, CUE, ARM]
        );
        // Below 96 pt the fader gives way to the compact volume.
        assert_eq!(ids(95.0, false), [COMPACT, MUTE, SOLO, CUE, ARM]);
        assert_eq!(ids(46.0, false), [COMPACT, MUTE, SOLO, CUE, ARM]);
        // Without Arm the toggles are track-on, Solo and Cue.
        assert_eq!(
            ids_with(400.0, false, false, false),
            [
                NAME, OUTPUT, DEVICES, PAN, READOUT, SCALE, FADER, METER, MUTE, SOLO, CUE,
                SEND0, SEND1
            ]
        );
        // The input block is reserved on every strip once any strip shows it.
        assert_eq!(
            ids_with(400.0, false, true, true),
            [
                NAME,
                OUTPUT,
                DEVICES,
                PAN,
                READOUT,
                SCALE,
                FADER,
                METER,
                INPUT_CAPTION,
                INPUT_SOURCE,
                MONITOR,
                MUTE,
                SOLO,
                CUE,
                ARM,
                SEND0,
                SEND1
            ]
        );
        // But not below its step.
        assert_eq!(
            ids_with(235.0, false, true, true),
            [NAME, OUTPUT, PAN, READOUT, SCALE, FADER, METER, MUTE, SOLO, CUE, ARM, SEND0, SEND1]
        );
    }

    #[test]
    fn the_strip_column_follows_the_suhina_steps() {
        // 12 U at U = 32 (384 pt): the name bar spans the full 139.2 pt width; the rest sits 6 pt in,
        // past the colour band. Fixed parts and their gaps: output 16+4, devices 118+4, pan 22+4,
        // readout 12+2, fader 140 (the flex row), toggles 18, sends 4+22.
        let placed = place_strip(
            Rect::from_min_size(Pos2::ZERO, vec2(UNIT, 12.0 * U)),
            U,
            U,
            false,
            true,
            false,
        );
        let at = |id| rect_of(&placed, id).unwrap();
        let r = |x0, y0, x1, y1| Rect::from_min_max(pos2(x0, y0), pos2(x1, y1));
        assert_eq!(at(NAME), r(0.0, 0.0, 139.2, 16.0));
        assert_eq!(at(OUTPUT), r(6.0, 18.0, 139.0, 34.0));
        assert_eq!(at(DEVICES), r(6.0, 38.0, 139.0, 156.0));
        assert_eq!(at(PAN), r(6.0, 160.0, 139.0, 182.0));
        assert_eq!(at(READOUT), r(6.0, 186.0, 139.0, 198.0));
        // The level row: scale 14 pt, fader flex, meter 14 pt.
        assert_eq!(at(SCALE), r(6.0, 200.0, 20.0, 340.0));
        assert_eq!(at(FADER), r(20.0, 200.0, 125.0, 340.0));
        assert_eq!(at(METER), r(125.0, 200.0, 139.0, 340.0));
        // The toggles: track-on the rest, Solo, Cue and Arm a fifth each, 2 pt apart.
        assert_eq!(at(MUTE), r(6.0, 340.0, 53.0, 358.0));
        assert_eq!(at(SOLO), r(55.0, 340.0, 81.0, 358.0));
        assert_eq!(at(CUE), r(83.0, 340.0, 110.0, 358.0));
        assert_eq!(at(ARM), r(112.0, 340.0, 139.0, 358.0));
        // The sends: two fields side by side, 4 pt apart.
        assert_eq!(at(SEND0), r(6.0, 362.0, 70.0, 384.0));
        assert_eq!(at(SEND1), r(74.0, 362.0, 139.0, 384.0));
        // With the input block reserved the fader loses its height first: 138 pt, the list 64 pt.
        let reserved = place_strip(
            Rect::from_min_size(Pos2::ZERO, vec2(UNIT, 12.0 * U)),
            U,
            U,
            false,
            true,
            true,
        );
        let at = |id| rect_of(&reserved, id).unwrap();
        assert_eq!(at(DEVICES), r(6.0, 38.0, 139.0, 102.0));
        assert_eq!(at(FADER), r(20.0, 146.0, 125.0, 284.0));
        assert_eq!(at(INPUT_CAPTION), r(6.0, 284.0, 139.0, 296.0));
        assert_eq!(at(INPUT_SOURCE), r(6.0, 299.0, 139.0, 315.0));
        assert_eq!(at(INPUT_MONITOR), r(6.0, 318.0, 139.0, 336.0));
        assert_eq!(at(MUTE), r(6.0, 340.0, 53.0, 358.0));
    }

    #[test]
    fn the_master_strip_has_metronome_crossfader_and_unsolo_all_in_the_toggles_row() {
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(UNIT, 12.0 * U));
        assert_eq!(
            ids(12.0 * U, true),
            [
                NAME, OUTPUT, DEVICES, PAN, READOUT, SCALE, FADER, METER, METRONOME,
                CROSSFADER, UNSOLO, SEND0, SEND1
            ]
        );
        assert_eq!(
            ids(95.0, true),
            [COMPACT, METRONOME, CROSSFADER, UNSOLO]
        );
        let (master, other) = (
            place_strip(rect, U, U, true, false, false),
            place_strip(rect, U, U, false, true, false),
        );
        for id in [NAME, OUTPUT, DEVICES, PAN, READOUT, SCALE, FADER, METER, SEND0, SEND1] {
            assert_eq!(rect_of(&master, id), rect_of(&other, id), "{id}");
        }
        // Metronome 28 pt, `Unsolo All` 64 pt, the crossfader the rest, 2 pt apart.
        let at = |id| rect_of(&master, id).unwrap();
        let r = |x0, y0, x1, y1| Rect::from_min_max(pos2(x0, y0), pos2(x1, y1));
        assert_eq!(at(METRONOME), r(6.0, 340.0, 34.0, 358.0));
        assert_eq!(at(CROSSFADER), r(36.0, 340.0, 73.0, 358.0));
        assert_eq!(at(UNSOLO), r(75.0, 340.0, 139.0, 358.0));
    }

    #[test]
    fn a_solo_tap_follows_the_smart_solo_rules() {
        // A (1) and D (4) send to the bus B (2), B to the bus C (3); E (5) sends nowhere.
        let mut song = Song::default();
        for kind in [
            ChannelKind::Instrument,
            ChannelKind::EffectTrack,
            ChannelKind::EffectTrack,
            ChannelKind::Instrument,
            ChannelKind::Instrument,
        ] {
            song.add_channel(kind);
        }
        let id = |song: &Song, i: usize| song.channels[i].id;
        for (from, to) in [(1, 2), (2, 3), (4, 2)] {
            let target = id(&song, to);
            song.channels[from].file.sends[0].target_channel_id = target;
        }
        let solos = |song: &Song| {
            song.channels
                .iter()
                .map(|c| c.params.0[3])
                .collect::<Vec<_>>()
        };
        // A tap sets the tapped Solo; smart solo follows.
        let tap = |song: &mut Song, x: usize| {
            let solo = &mut song.channels[x].params.0[3];
            *solo = if *solo > 0.5 { 0.0 } else { 1.0 };
            smart_solo(song, x)
        };
        // On: A's buses come on with it; E (nothing downstream) alone.
        assert_eq!(tap(&mut song, 1), [(2, 1.0), (3, 1.0)]);
        assert_eq!(solos(&song), [0.0, 1.0, 1.0, 1.0, 0.0, 0.0]);
        // B has a soloed upstream (A): only B goes off.
        assert!(tap(&mut song, 2).is_empty());
        assert_eq!(solos(&song), [0.0, 1.0, 0.0, 1.0, 0.0, 0.0]);
        // A off with its downstream mixed: refused, everything downstream soloed, A stays on; a second tap unsolos.
        assert_eq!(tap(&mut song, 1), [(2, 1.0), (1, 1.0)]);
        assert_eq!(solos(&song), [0.0, 1.0, 1.0, 1.0, 0.0, 0.0]);
        assert_eq!(tap(&mut song, 1), [(2, 0.0), (3, 0.0)]);
        assert_eq!(solos(&song), [0.0; 6]);
        // A and D both soloed: unsoloing A unsolos the shared buses all the same.
        tap(&mut song, 1);
        tap(&mut song, 4);
        assert_eq!(tap(&mut song, 1), [(2, 0.0), (3, 0.0)]);
        assert_eq!(solos(&song), [0.0, 0.0, 0.0, 0.0, 1.0, 0.0]);
        // A drum pad's send reaches its target too.
        let mut song = Song::default();
        song.add_channel(ChannelKind::Drums);
        song.add_channel(ChannelKind::EffectTrack);
        let bus = id(&song, 2);
        let kit = song.channels[1]
            .drum_kit
            .get_or_insert_with(Default::default);
        kit.slots.push(Default::default());
        kit.slots[0].file.send_target = bus;
        assert_eq!(tap(&mut song, 1), [(2, 1.0)]);
        // `Unsolo All` clears every non-master Solo.
        assert!(any_soloed(&song));
        assert_eq!(unsolo_all(&mut song), [1, 2]);
        assert!(!any_soloed(&song));
    }

    #[test]
    fn the_row_scrolls_until_its_last_strip_meets_the_right_edge() {
        // max = rangeEnd − W, never below 0: the row's axis in the scroller, `strips` strips long.
        let max_scroll = |strips: usize, view_w: f32| {
            let axis = Axis {
                pos: 0.0,
                zoom: 1.0,
                range: [0.0, f64::from(strips as f32 * UNIT)],
                zoom_range: [1.0; 2],
                view: eframe::egui::Rangef::new(0.0, view_w),
            };
            axis.max() as f32
        };
        assert_eq!(max_scroll(10, 3.5 * UNIT), 6.5 * UNIT);
        assert_eq!(max_scroll(10, 3.0 * UNIT), 7.0 * UNIT);
        assert_eq!(max_scroll(3, 3.5 * UNIT), 0.0);
        assert_eq!(max_scroll(0, 0.5 * UNIT), 0.0);
    }

    // Offscreen: the view in a real context, driven by synthetic pointer events.

    /// The view: 3.5 strips by 12 U at (20, 10).
    const VIEW: Rect = Rect {
        min: pos2(20.0, 10.0),
        max: pos2(20.0 + 3.5 * UNIT, 10.0 + 12.0 * U),
    };

    struct Rig {
        ctx: Context,
        song: Song,
        state: MixerState,
        /// The rect the mixer is drawn in.
        view: Rect,
        time: f64,
        /// Every change reported since the rig was made.
        changes: Vec<(usize, i32, f32)>,
        /// What the last frame painted.
        shapes: Vec<ClippedShape>,
        /// Held through every frame.
        modifiers: Modifiers,
        /// The last frame asked for the next one at once.
        repaint: bool,
        /// The meters each frame gets.
        meters: Vec<ModuleMeter>,
    }

    impl Rig {
        /// The master and `extra` more channels.
        fn new(extra: usize) -> Self {
            let mut song = Song::default();
            for _ in 0..extra {
                song.add_channel(ChannelKind::Synth(SynthKind::MiniSynth));
            }
            let mut rig = Self {
                ctx: Context::default(),
                song,
                state: MixerState::default(),
                view: VIEW,
                time: 0.0,
                changes: Vec::new(),
                shapes: Vec::new(),
                modifiers: Modifiers::NONE,
                repaint: false,
                meters: Vec::new(),
            };
            rig.frame(vec![]);
            rig
        }

        fn frame(&mut self, events: Vec<Event>) {
            self.time += 1.0 / 60.0;
            let raw = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))),
                time: Some(self.time),
                events,
                modifiers: self.modifiers,
                ..Default::default()
            };
            let (theme, m) = (
                theme_by_id(0),
                Metrics::from_pixels_per_point(1.0, DEFAULT_UI_SCALE),
            );
            let cx = UiCtx {
                theme: &theme,
                m: &m,
            };
            let (song, state, changes) = (&mut self.song, &mut self.state, &mut self.changes);
            let (view, meters) = (self.view, Some(&self.meters[..]));
            let out = self.ctx.run(raw, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    changes.extend(show(ui, &cx, song, state, view, meters));
                });
            });
            self.shapes = out.shapes;
            self.repaint = out.viewport_output[&egui::ViewportId::ROOT].repaint_delay
                == std::time::Duration::ZERO;
        }

        /// Frames with no input for `secs` seconds.
        fn idle(&mut self, secs: f64) {
            let end = self.time + secs;
            while self.time < end {
                self.frame(vec![]);
            }
        }

        fn press(&mut self, pos: Pos2) {
            self.frame(vec![Event::PointerMoved(pos)]);
            self.button(pos, true);
        }

        fn move_to(&mut self, pos: Pos2) {
            self.frame(vec![Event::PointerMoved(pos)]);
        }

        /// The circles the last frame painted with their centre in `rect`: (centre, fill).
        fn dots(&self, rect: Rect) -> Vec<(Pos2, Color32)> {
            let circles = self.shapes.iter().filter_map(|s| match &s.shape {
                Shape::Circle(c) if rect.contains(c.center) => Some((c.center, c.fill)),
                _ => None,
            });
            circles.collect()
        }

        /// The texts the last frame painted centred in `rect`: (text, colour, font size).
        fn texts(&self, rect: Rect) -> Vec<(String, Color32, f32)> {
            let texts = self.shapes.iter().filter_map(|s| match &s.shape {
                Shape::Text(t) if rect.contains(t.visual_bounding_rect().center()) => {
                    let format = &t.galley.job.sections[0].format;
                    Some((
                        t.galley.text().to_owned(),
                        format.color,
                        format.font_id.size,
                    ))
                }
                _ => None,
            });
            texts.collect()
        }

        /// The texts the last frame painted centred in `rect`: (text, where, font size).
        fn text_rects(&self, rect: Rect) -> Vec<(String, Rect, f32)> {
            let texts = self.shapes.iter().filter_map(|s| match &s.shape {
                Shape::Text(t) if rect.contains(t.visual_bounding_rect().center()) => Some((
                    t.galley.text().to_owned(),
                    t.visual_bounding_rect(),
                    t.galley.job.sections[0].format.font_id.size,
                )),
                _ => None,
            });
            texts.collect()
        }

        fn button(&mut self, pos: Pos2, pressed: bool) {
            self.frame(vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            }]);
        }

        fn click(&mut self, pos: Pos2) {
            self.frame(vec![Event::PointerMoved(pos)]);
            self.button(pos, true);
            self.button(pos, false);
        }

        /// One wheel event of `dy` points (negative scrolls the row towards its end).
        fn wheel(&mut self, dy: f32) {
            self.frame(vec![Event::MouseWheel {
                unit: MouseWheelUnit::Point,
                delta: vec2(0.0, dy),
                modifiers: Default::default(),
            }]);
        }

        /// Presses at `from`, moves through `offsets` from there, releases.
        fn drag(&mut self, from: Pos2, offsets: &[egui::Vec2]) {
            self.frame(vec![Event::PointerMoved(from)]);
            self.button(from, true);
            for &d in offsets {
                self.frame(vec![Event::PointerMoved(from + d)]);
            }
            self.button(from + *offsets.last().unwrap(), false);
        }

        /// Part `id` of strip `i` at the current scroll, in points.
        fn part(&self, i: usize, id: NodeId) -> Rect {
            self.part_with(i, id, i != 0, false)
        }

        /// Part `id` of strip `i`, with its armable flag and input reservation given.
        fn part_with(&self, i: usize, id: NodeId, armable: bool, reserve: bool) -> Rect {
            let (view, scroll) = (self.view, self.state.scroll);
            let left = view.left() + i as f32 * UNIT - scroll;
            let strip = Rect::from_min_size(pos2(left, view.top()), vec2(UNIT, view.height()));
            rect_of(&place_strip(strip, U, U, i == 0, armable, reserve), id).expect("shown")
        }
    }

    #[test]
    fn the_strips_follow_the_rack_order_which_a_playlist_move_leaves_alone() {
        // Three MiniSynths, then a send: the send's strip comes right after the master's (file kind order).
        let mut rig = Rig::new(3);
        rig.song.add_channel(ChannelKind::EffectTrack);
        rig.song.channels[4].name = "FX 1".into();
        // Wide enough for all five.
        rig.view = Rect::from_min_size(VIEW.min, vec2(5.0 * UNIT, VIEW.height()));
        let names = |rig: &mut Rig| -> Vec<String> {
            rig.frame(vec![]);
            (0..5)
                .map(|p| {
                    let slot = rig.part(p, NAME);
                    rig.texts(slot)
                        .first()
                        .map(|t| t.0.clone())
                        .unwrap_or_default()
                })
                .collect()
        };
        let want = ["MASTER", "FX 1", "MiniSynth", "MiniSynth 2", "MiniSynth 3"];
        assert_eq!(names(&mut rig), want);
        // MiniSynth 3 to the top of the playlist and the master below it: the strips stay.
        assert!(rig.song.set_playlist(&[3, 0, 1, 2, 4]));
        assert_eq!(names(&mut rig), want);
        // Read channels keep the order they were read in, whatever their ids: the synths read in reverse.
        for (name, read) in [("MiniSynth 3", 5), ("MiniSynth 2", 6), ("MiniSynth", 7)] {
            let c = rig
                .song
                .channels
                .iter_mut()
                .find(|c| c.name == name)
                .unwrap();
            c.file.rack_order = crate::song::Raw(Some(read));
        }
        let read = ["MASTER", "FX 1", "MiniSynth 3", "MiniSynth 2", "MiniSynth"];
        assert_eq!(names(&mut rig), read);
    }

    #[test]
    fn dragging_a_fader_writes_the_level_and_reports_it() {
        let mut rig = Rig::new(2);
        // Down a quarter of the range: the thumb follows the pointer along the track, the fader less 0.5 U at each
        // end (and 0.875 U more when it is 6.5 U tall).
        let fader = rig.part(1, FADER);
        let ends = if fader.height() >= 6.5 * U { 2.75 } else { 1.0 };
        let quarter = (fader.height() - ends * U) / 4.0;
        rig.drag(fader.center(), &[vec2(0.0, 10.0), vec2(0.0, quarter)]);
        let level = rig.song.channels[1].params.level();
        assert!((level - (0.8531 - 0.25)).abs() < 1e-5, "{level}");
        assert!(!rig.changes.is_empty());
        assert!(
            rig.changes
                .iter()
                .all(|&(ch, index, _)| (ch, index) == (1, 0))
        );
        assert_eq!(rig.changes.last(), Some(&(1, 0, level)));
        // The other strips kept their defaults.
        assert_eq!(rig.song.channels[0].params, ChannelParams::default());
        assert_eq!(rig.song.channels[2].params, ChannelParams::default());
    }

    #[test]
    fn dragging_the_pan_field_writes_param_1() {
        let mut rig = Rig::new(1);
        // The pan field's track: the leaf less 0.5 U at each end (101.2 pt): a quarter of it right
        // is a quarter of the range.
        let pan = rig.part(1, PAN);
        let quarter = (pan.width() - U) / 4.0;
        rig.drag(
            pan.center(),
            &[vec2(10.0, 0.0), vec2(quarter, 0.0)],
        );
        let pan = rig.song.channels[1].params.pan();
        assert!((pan - 0.75).abs() < 1e-5, "{pan}");
        assert_eq!(rig.changes.last(), Some(&(1, 1, pan)));
    }

    /// The pointer travel that moves strip `i`'s fader by its whole range: its track's length.
    fn fader_track(rig: &Rig, i: usize) -> f32 {
        let fader = rig.part(i, FADER);
        let ends = if fader.height() >= 6.5 * U { 2.75 } else { 1.0 };
        fader.height() - ends * U
    }

    #[test]
    fn ctrl_drags_the_fader_and_the_pan_field_a_quarter_as_far() {
        let mut rig = Rig::new(1);
        rig.modifiers = Modifiers::COMMAND;
        let quarter = fader_track(&rig, 1) / 4.0;
        rig.drag(
            rig.part(1, FADER).center(),
            &[vec2(0.0, 10.0), vec2(0.0, quarter)],
        );
        let level = rig.song.channels[1].params.level();
        assert!((level - (0.8531 - 0.0625)).abs() < 1e-5, "{level}");
        // A quarter of the pan field's track right is 0.25 of the range at full rate.
        let pan = rig.part(1, PAN);
        let quarter = (pan.width() - U) / 4.0;
        rig.drag(
            pan.center(),
            &[vec2(10.0, 0.0), vec2(quarter, 0.0)],
        );
        let pan = rig.song.channels[1].params.pan();
        assert!((pan - 0.5625).abs() < 1e-5, "{pan}");
    }

    /// Two touch-downs on `at` a frame apart, the first released: the second one resets.
    fn double_tap(rig: &mut Rig, at: Pos2) {
        rig.click(at);
        rig.button(at, true);
        rig.button(at, false);
    }

    #[test]
    fn a_double_tap_resets_the_fader_to_unity_and_the_pan_to_the_centre() {
        let mut rig = Rig::new(2);
        let quarter = fader_track(&rig, 2) / 4.0;
        rig.drag(
            rig.part(2, FADER).center(),
            &[vec2(0.0, 10.0), vec2(0.0, quarter)],
        );
        let pan = rig.part(2, PAN);
        rig.drag(
            pan.center(),
            &[vec2(10.0, 0.0), vec2(200.0, 0.0)],
        );
        rig.changes.clear();
        rig.idle(0.5);
        // Slow taps are taps only: they change nothing.
        rig.click(rig.part(2, FADER).center());
        rig.idle(0.3);
        rig.click(rig.part(2, FADER).center());
        assert!(rig.changes.is_empty());
        rig.idle(0.5);
        // 0.85312, the Level reset value, which is not quite the 0.8531 a new channel stores.
        let (fader, pan) = (rig.part(2, FADER).center(), rig.part(2, PAN).center());
        double_tap(&mut rig, fader);
        assert_eq!(rig.song.channels[2].params.level(), widgets::UNITY);
        assert_eq!(rig.changes, [(2, 0, 0.85312)]);
        double_tap(&mut rig, pan);
        assert_eq!(rig.song.channels[2].params.pan(), 0.5);
        assert_eq!(rig.changes, [(2, 0, 0.85312), (2, 1, 0.5)]);
    }

    #[test]
    fn track_on_and_solo_taps_follow_the_two_state_law() {
        // Drawn on for any value but 0; a tap writes 1 from exactly 0 and 0 from anything else, 0.5 (a file's) too.
        let mut rig = Rig::new(1);
        rig.song.channels[1].params.0[2] = 0.5;
        rig.song.channels[1].params.0[3] = 0.5;
        rig.frame(vec![]);
        let (track_on, solo) = (rig.part(1, MUTE), rig.part(1, SOLO));
        let theme = theme_by_id(0);
        let size = Metrics::from_pixels_per_point(1.0, DEFAULT_UI_SCALE)
            .font_id(FontSize::Pt12)
            .size;
        // Track-on shows the track's number; muted (0.5) it is dim, Solo "S" dim too.
        let dim = theme.colors.text.to_color32().gamma_multiply(0.25);
        assert_eq!(rig.texts(track_on)[0].0, "2");
        assert_eq!(rig.texts(solo), [("S".to_owned(), dim, size)]);
        rig.click(track_on.center());
        rig.click(solo.center());
        assert_eq!(rig.changes, [(1, 2, 0.0), (1, 3, 0.0)]);
        rig.click(solo.center());
        assert_eq!(rig.changes[2], (1, 3, 1.0));
    }

    #[test]
    fn solo_is_not_exclusive() {
        let mut rig = Rig::new(2);
        let solos =
            |rig: &Rig| -> Vec<f32> { (rig.song.channels.iter()).map(|c| c.params.0[3]).collect() };
        rig.click(rig.part(1, SOLO).center());
        rig.click(rig.part(2, SOLO).center());
        assert_eq!(rig.changes, [(1, 3, 1.0), (2, 3, 1.0)]);
        assert_eq!(solos(&rig), [0.0, 1.0, 1.0]);
        // Unsoloing one leaves the other soloed.
        rig.click(rig.part(1, SOLO).center());
        assert_eq!(solos(&rig), [0.0, 0.0, 1.0]);
        assert_eq!(rig.changes.len(), 3);
    }

    #[test]
    fn mute_and_solo_clicks_flip_params_2_and_3() {
        let mut rig = Rig::new(1);
        let (mute, solo) = (rig.part(1, MUTE).center(), rig.part(1, SOLO).center());
        rig.click(mute);
        assert_eq!(rig.changes, [(1, 2, 1.0)]);
        rig.click(solo);
        rig.click(mute);
        assert_eq!(rig.changes, [(1, 2, 1.0), (1, 3, 1.0), (1, 2, 0.0)]);
        assert_eq!(rig.song.channels[1].params.0[..4], [0.8531, 0.5, 0.0, 1.0]);
        // The master's row holds `Unsolo All`: it unsolos channel 1, and the master's params stay.
        rig.click(rig.part(0, UNSOLO).center());
        assert_eq!(rig.changes[3..], [(1, 3, 0.0)]);
        assert_eq!(rig.song.channels[0].params, ChannelParams::default());
        // With nothing soloed it takes no input.
        rig.click(rig.part(0, UNSOLO).center());
        assert_eq!(rig.changes.len(), 4);
    }

    #[test]
    fn a_strip_controls_press_is_its_channel_param_touch() {
        let mut rig = Rig::new(2);
        let press = |rig: &mut Rig, i, id| {
            rig.state.touch = None;
            let at = rig.part(i, id).center();
            rig.frame(vec![Event::PointerMoved(at)]);
            rig.button(at, true);
            let touch = rig.state.touch.take();
            rig.button(at, false);
            touch.map(|(channel, t)| (channel, t.target.instance_id, t.target.param, t.pick))
        };
        // Instance 0, the strip's param: Level, Pan, Mute, Solo.
        assert_eq!(press(&mut rig, 2, FADER), Some((2, 0, 0, None)));
        assert_eq!(press(&mut rig, 1, PAN), Some((1, 0, 1, None)));
        assert_eq!(press(&mut rig, 1, MUTE), Some((1, 0, 2, None)));
        assert_eq!(press(&mut rig, 0, FADER), Some((0, 0, 0, None)));
        // The output row is face-only: no control.
        assert_eq!(press(&mut rig, 1, OUTPUT), None);
        assert_eq!(rig.state.touch, None);
    }

    #[test]
    fn a_strip_controls_menu_unlinks_only_a_param_its_channel_links() {
        let mut rig = Rig::new(2);
        // Channel 1's CCLK links CC 20 to its Pan (instance 0, param 1); channel 2 links nothing.
        crate::midi::links::link(&mut rig.song.channels[1].file.cc_links, 20, 0, 1);
        let unlink = |rig: &mut Rig, i, part| {
            let at = rig.part(i, part).center();
            let button = |pressed| Event::PointerButton {
                pos: at,
                button: PointerButton::Secondary,
                pressed,
                modifiers: Default::default(),
            };
            rig.frame(vec![Event::PointerMoved(at)]);
            rig.frame(vec![button(true)]);
            rig.frame(vec![button(false)]);
            rig.frame(vec![]);
            let screen = Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0));
            let texts = rig.text_rects(screen);
            let item = texts.iter().find(|(t, ..)| t == "Unlink from MIDI CC");
            let item = item.expect("menu open").1.center();
            // The secondary press was a touch of its own.
            rig.state.touch = None;
            rig.frame(vec![Event::PointerMoved(item)]);
            rig.button(item, true);
            rig.button(item, false);
            let touch = rig.state.touch.take();
            rig.frame(key_tap(egui::Key::Escape, Default::default()));
            touch.map(|(channel, t)| (channel, t.target.param, t.pick))
        };
        assert_eq!(
            unlink(&mut rig, 1, PAN),
            Some((1, 1, Some(CtrlAction::UnlinkMidiCc)))
        );
        // Dimmed on channel 2, and on channel 1's Level: nothing picked.
        assert_eq!(unlink(&mut rig, 2, PAN), None);
        assert_eq!(unlink(&mut rig, 1, FADER), None);
    }

    #[test]
    fn level_and_pan_offer_fine_tune_control_and_mute_and_solo_do_not() {
        let mut rig = Rig::new(2);
        let offers = |rig: &mut Rig, part| {
            let at = rig.part(1, part).center();
            let button = |pressed| Event::PointerButton {
                pos: at,
                button: PointerButton::Secondary,
                pressed,
                modifiers: Default::default(),
            };
            rig.frame(vec![Event::PointerMoved(at)]);
            rig.frame(vec![button(true)]);
            rig.frame(vec![button(false)]);
            rig.frame(vec![]);
            let screen = Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0));
            let texts = rig.text_rects(screen);
            let has = |label: &str| texts.iter().any(|(t, ..)| t == label);
            assert!(has("Add automation track"), "the menu is open");
            let offered = has("Fine tune control");
            rig.frame(key_tap(egui::Key::Escape, Default::default()));
            rig.frame(vec![]);
            offered
        };
        assert!(offers(&mut rig, FADER));
        assert!(offers(&mut rig, PAN));
        assert!(!offers(&mut rig, MUTE));
        assert!(!offers(&mut rig, SOLO));
    }

    #[test]
    fn a_tap_off_the_controls_makes_its_strip_current() {
        let mut rig = Rig::new(2);
        assert_eq!(rig.state.selected, None);
        // The output row, the name slot, beside the fader, and the master's crossfader (face-only).
        let beside = |rig: &Rig, i| {
            let fader = rig.part(i, FADER);
            pos2(fader.left() - 8.0, fader.center().y)
        };
        for (at, i) in [
            (rig.part(2, OUTPUT).center(), 2),
            (rig.part(1, NAME).center(), 1),
            (beside(&rig, 2), 2),
            (rig.part(0, CROSSFADER).center(), 0),
            (rig.part(1, OUTPUT).center(), 1),
        ] {
            rig.click(at);
            assert_eq!(rig.state.selected, Some(i), "{at:?}");
        }
        assert!(rig.changes.is_empty());
        // A tap on a control is the control's: Mute flips, the strip stays as it was.
        rig.click(rig.part(2, MUTE).center());
        rig.click(rig.part(2, SOLO).center());
        rig.click(rig.part(2, FADER).center());
        rig.click(rig.part(2, PAN).center());
        assert_eq!(rig.state.selected, Some(1));
        assert_eq!(rig.changes, [(2, 2, 1.0), (2, 3, 1.0)]);
    }

    /// Strip 1's name slot at scroll 0: no control, so a touch there is the row's.
    fn between() -> Pos2 {
        pos2(VIEW.left() + 1.5 * UNIT, VIEW.top() + 0.3 * U)
    }

    #[test]
    fn a_strip_tap_is_released_within_0_5_u_before_0_3_s() {
        let mut rig = Rig::new(2);
        let from = between();
        // 10 points sideways and 12 down (15.6 from the touch-down, inside the 16 of 0.5 U): still a tap.
        rig.press(from);
        rig.move_to(from + vec2(10.0, 12.0));
        rig.button(from + vec2(10.0, 12.0), false);
        assert_eq!(rig.state.selected, Some(1));
        // Held 0.27 s (0.25 s and the release frame): still a tap.
        let output = rig.part(2, OUTPUT).center();
        rig.press(output);
        rig.idle(0.25);
        rig.button(output, false);
        assert_eq!(rig.state.selected, Some(2));
        // Held 0.3 s: a long tap, which the mixer ignores.
        let output = rig.part(1, OUTPUT).center();
        rig.press(output);
        rig.idle(0.3);
        rig.button(output, false);
        assert_eq!(rig.state.selected, Some(2));
        // Out of the calm zone and back: a scroll, not a tap.
        rig.press(output);
        rig.move_to(output + vec2(17.0, 0.0));
        rig.move_to(output);
        rig.button(output, false);
        assert_eq!(rig.state.selected, Some(2));
        assert!(rig.changes.is_empty());
    }

    #[test]
    fn a_tap_pressed_and_released_in_one_frame_is_a_strip_tap() {
        // A trackpad's tap-to-click delivers both edges together.
        let mut rig = Rig::new(2);
        let tap = |rig: &mut Rig, at: Pos2| {
            rig.frame(vec![
                Event::PointerMoved(at),
                Event::PointerButton {
                    pos: at,
                    button: PointerButton::Primary,
                    pressed: true,
                    modifiers: Default::default(),
                },
                Event::PointerButton {
                    pos: at,
                    button: PointerButton::Primary,
                    pressed: false,
                    modifiers: Default::default(),
                },
            ]);
        };
        let (name, mute) = (rig.part(2, NAME).center(), rig.part(1, MUTE).center());
        tap(&mut rig, name);
        assert_eq!(rig.state.selected, Some(2));
        // On a control it is the control's.
        tap(&mut rig, mute);
        assert_eq!(rig.state.selected, Some(2));
        assert_eq!(rig.changes, [(1, 2, 1.0)]);
    }

    #[test]
    fn a_touch_held_still_for_a_second_still_scrolls() {
        // A finger, as a touch screen sends it: touch events with the pointer events. Held still this long, egui
        // takes it for a long touch and drops the press from the row's response.
        let mut rig = Rig::new(9);
        let from = between();
        let touch = |phase, pos| Event::Touch {
            device_id: egui::TouchDeviceId(0),
            id: egui::TouchId(0),
            phase,
            pos,
            force: None,
        };
        let button = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        rig.frame(vec![
            touch(egui::TouchPhase::Start, from),
            Event::PointerMoved(from),
            button(from, true),
        ]);
        rig.idle(1.0);
        for dx in [-17.0, -117.0] {
            let at = from + vec2(dx, 0.0);
            rig.frame(vec![
                touch(egui::TouchPhase::Move, at),
                Event::PointerMoved(at),
            ]);
        }
        assert_eq!(rig.state.scroll, 117.0);
        let at = from + vec2(-117.0, 0.0);
        rig.frame(vec![
            touch(egui::TouchPhase::End, at),
            button(at, false),
            Event::PointerGone,
        ]);
        assert_eq!(rig.state.selected, None);
    }

    #[test]
    fn a_touch_scrolls_the_row_past_0_5_u_and_then_follows_one_to_one() {
        // Ten strips in 3.5.
        let mut rig = Rig::new(9);
        let from = between();
        rig.press(from);
        // Up to 0.5 U (16 points) sideways, and any distance up or down: still.
        for d in [vec2(-10.0, 0.0), vec2(-16.0, 0.0), vec2(-16.0, 100.0)] {
            rig.move_to(from + d);
            assert_eq!(rig.state.scroll, 0.0, "{d:?}");
        }
        // Past it, each move moves the row by as much, both ways.
        for (dx, scroll) in [(-18.0, 2.0), (-58.0, 42.0), (-50.0, 34.0), (-53.0, 37.0)] {
            rig.move_to(from + vec2(dx, 0.0));
            assert_eq!(rig.state.scroll, scroll, "{dx}");
        }
        // The last move was 3 points, no more than 0.125 U: no fling, and the row rests where it was let go.
        rig.button(from + vec2(-53.0, 0.0), false);
        rig.idle(1.0);
        assert_eq!(rig.state.scroll, 37.0);
        assert!(!rig.repaint);
        assert_eq!(rig.state.selected, None);
        // The strips take their input where they are drawn now.
        rig.click(rig.part(3, MUTE).center());
        assert_eq!(rig.changes, [(3, 2, 1.0)]);
    }

    #[test]
    fn past_either_end_the_row_follows_a_fifth_and_springs_back_when_let_go() {
        let mut rig = Rig::new(9);
        let from = between();
        rig.press(from);
        // 17 points right of the touch-down at scroll 0: all of it past the start, a fifth of it shown.
        rig.move_to(from + vec2(17.0, 0.0));
        assert!(
            (rig.state.scroll + 3.4).abs() < 1e-4,
            "{}",
            rig.state.scroll
        );
        rig.move_to(from + vec2(67.0, 0.0));
        assert!(
            (rig.state.scroll + 13.4).abs() < 1e-4,
            "{}",
            rig.state.scroll
        );
        // Back the same way: 67 points of finger to the start, then 1:1.
        rig.move_to(from + vec2(-10.0, 0.0));
        assert!(
            (rig.state.scroll - 10.0).abs() < 1e-4,
            "{}",
            rig.state.scroll
        );
        rig.move_to(from + vec2(60.0, 0.0));
        rig.move_to(from + vec2(62.0, 0.0));
        let over = rig.state.scroll;
        assert!((over + 12.4).abs() < 1e-4, "{over}");
        // Let go: the overshoot shrinks by 10 % a frame, the release frame included, and the row comes to rest at 0.
        rig.button(from + vec2(62.0, 0.0), false);
        assert!((rig.state.scroll - 0.9 * over).abs() < 1e-4);
        rig.frame(vec![]);
        assert!((rig.state.scroll - 0.81 * over).abs() < 1e-4);
        // Still springing 0.2 s on, long after the input: the spring asks for its frames.
        rig.idle(0.2);
        assert!(rig.state.scroll < -1.0, "{}", rig.state.scroll);
        assert!(rig.repaint);
        rig.idle(2.0);
        assert_eq!(rig.state.scroll, 0.0);
        assert!(!rig.repaint);
        // The far end: 10 strips in 3.5 stop with the last at the right edge, 6.5 strips in.
        for _ in 0..20 {
            rig.wheel(-HALF);
        }
        assert_eq!(rig.state.scroll, 6.5 * UNIT);
        rig.press(from);
        rig.move_to(from + vec2(-17.0, 0.0));
        rig.move_to(from + vec2(-117.0, 0.0));
        assert!((rig.state.scroll - (6.5 * UNIT + 23.4)).abs() < 1e-3);
        rig.button(from + vec2(-117.0, 0.0), false);
        rig.idle(2.0);
        assert_eq!(rig.state.scroll, 6.5 * UNIT);
    }

    #[test]
    fn a_flick_flings_the_row_slowing_by_0_9_a_frame() {
        // Twenty strips.
        let mut rig = Rig::new(19);
        let from = between();
        rig.press(from);
        rig.move_to(from + vec2(-20.0, 0.0));
        rig.move_to(from + vec2(-50.0, 0.0));
        assert_eq!(rig.state.scroll, 50.0);
        // The last move was 30 points: v = 30 a frame, ×0.9 before each frame's step.
        rig.button(from + vec2(-50.0, 0.0), false);
        assert!(
            (rig.state.scroll - 77.0).abs() < 1e-3,
            "{}",
            rig.state.scroll
        );
        rig.frame(vec![]);
        assert!(
            (rig.state.scroll - 101.3).abs() < 1e-3,
            "{}",
            rig.state.scroll
        );
        // Still flying 0.2 s on, long after the input: the fling asks for its frames.
        rig.idle(0.2);
        assert!(rig.repaint);
        // 30 × 0.9 / 0.1 = 270 in all, less a tail below 0.01 once v drops under 0.001.
        rig.idle(3.0);
        assert!(
            (rig.state.scroll - 320.0).abs() < 0.01,
            "{}",
            rig.state.scroll
        );
        assert!(!rig.repaint);
        assert_eq!(rig.state.selected, None);
    }

    #[test]
    fn a_last_move_of_more_than_0_125_u_flings() {
        // 0.125 U is 4 points: a last move of 4 lets the row rest, one of 5 flings it (v = 5, ×0.9 a frame).
        for (last, after) in [(4.0, 21.0), (5.0, 26.5)] {
            let mut rig = Rig::new(19);
            let from = between();
            rig.press(from);
            rig.move_to(from + vec2(-17.0, 0.0));
            rig.move_to(from + vec2(-17.0 - last, 0.0));
            rig.button(from + vec2(-17.0 - last, 0.0), false);
            assert!(
                (rig.state.scroll - after).abs() < 1e-4,
                "{last}: {}",
                rig.state.scroll
            );
        }
    }

    #[test]
    fn a_fling_into_an_end_springs_back_to_it() {
        let mut rig = Rig::new(19);
        let from = between();
        rig.press(from);
        rig.move_to(from + vec2(-17.0, 0.0));
        rig.move_to(from + vec2(-57.0, 0.0));
        rig.move_to(from + vec2(-17.0, 0.0));
        // At 17 after a 40-point move right: the fling (36 on the first frame) runs past the start.
        assert_eq!(rig.state.scroll, 17.0);
        rig.button(from + vec2(-17.0, 0.0), false);
        assert_eq!(rig.state.scroll, -19.0);
        rig.idle(3.0);
        assert_eq!(rig.state.scroll, 0.0);
        assert!(!rig.repaint);
    }

    #[test]
    fn a_touch_down_or_a_wheel_event_stops_a_fling() {
        let flung = || {
            let mut rig = Rig::new(19);
            let from = between();
            rig.press(from);
            rig.move_to(from + vec2(-20.0, 0.0));
            rig.move_to(from + vec2(-50.0, 0.0));
            rig.button(from + vec2(-50.0, 0.0), false);
            let before = rig.state.scroll;
            rig.frame(vec![]);
            assert!(rig.state.scroll > before);
            rig
        };
        // A touch-down on a control.
        let mut rig = flung();
        let pan = pos2(VIEW.left() + 2.5 * UNIT, rig.part(2, PAN).center().y);
        rig.press(pan);
        let held = rig.state.scroll;
        rig.idle(0.5);
        assert_eq!(rig.state.scroll, held);
        rig.button(pan, false);
        rig.idle(0.5);
        assert_eq!(rig.state.scroll, held);
        // A wheel event too small to step.
        let mut rig = flung();
        rig.wheel(-1.0);
        let held = rig.state.scroll;
        rig.idle(0.5);
        assert_eq!(rig.state.scroll, held);
    }

    #[test]
    fn the_wheel_accumulates_and_steps_a_strip_per_half_strip() {
        let mut rig = Rig::new(9);
        rig.frame(vec![Event::PointerMoved(VIEW.center())]);
        // Trackpad-sized events add up: 3 × 20 is short of 64, the fourth passes it.
        for _ in 0..3 {
            rig.wheel(-20.0);
        }
        assert_eq!(rig.state.scroll, 0.0);
        rig.wheel(-20.0);
        assert_eq!(rig.state.scroll, UNIT);
        // The 16 left over count towards the next step: 16 + 48 = 64.
        rig.wheel(-47.0);
        assert_eq!(rig.state.scroll, UNIT);
        rig.wheel(-1.0);
        assert_eq!(rig.state.scroll, 2.0 * UNIT);
        // Opposite events cancel instead of each stepping.
        for _ in 0..4 {
            rig.wheel(40.0);
            rig.wheel(-40.0);
        }
        assert_eq!(rig.state.scroll, 2.0 * UNIT);
        // A flick of 2.5 half strips steps two strips and keeps the half.
        rig.wheel(2.5 * HALF);
        assert_eq!(rig.state.scroll, 0.0);
        rig.wheel(-2.5 * HALF);
        assert_eq!(rig.state.scroll, 2.0 * UNIT);
        // Sideways events scroll too.
        rig.frame(vec![Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: vec2(-HALF, 0.0),
            modifiers: Default::default(),
        }]);
        assert_eq!(rig.state.scroll, 3.0 * UNIT);
        // Outside the view the wheel does nothing, and adds nothing.
        rig.frame(vec![Event::PointerMoved(pos2(5.0, 5.0))]);
        rig.wheel(-HALF);
        assert_eq!(rig.state.scroll, 3.0 * UNIT);
    }

    #[test]
    fn the_track_on_button_shows_the_track_number_lit_while_on() {
        let mut rig = Rig::new(1);
        let theme = theme_by_id(0);
        let track_on = rig.part(1, MUTE);
        let size = Metrics::from_pixels_per_point(1.0, DEFAULT_UI_SCALE)
            .font_id(FontSize::Pt12)
            .size;
        // Mute = 0: the number in the background ink on the lit `control_selected` fill.
        assert_eq!(rig.song.channels[1].params.0[2], 0.0);
        assert_eq!(
            rig.texts(track_on),
            [(
                "2".to_owned(),
                theme.colors.background.to_color32(),
                size
            )]
        );
        // A click mutes: Mute = 1, and the number goes dim on `control_fill`.
        rig.click(track_on.center());
        assert_eq!(rig.changes, [(1, 2, 1.0)]);
        assert_eq!(rig.song.channels[1].params.0[2], 1.0);
        let dim = mix(theme.colors.text, theme.colors.background, 0.5).to_color32();
        assert_eq!(rig.texts(track_on), [("2".to_owned(), dim, size)]);
        // And back.
        rig.click(track_on.center());
        assert_eq!(rig.changes, [(1, 2, 1.0), (1, 2, 0.0)]);
        assert_eq!(
            rig.texts(track_on),
            [(
                "2".to_owned(),
                theme.colors.background.to_color32(),
                size
            )]
        );
    }

    #[test]
    fn solo_is_a_12_pt_text_toggle_dim_until_on() {
        let mut rig = Rig::new(1);
        let theme = theme_by_id(0);
        let solo = rig.part(1, SOLO);
        let text = theme.colors.text.to_color32();
        let size = Metrics::from_pixels_per_point(1.0, DEFAULT_UI_SCALE)
            .font_id(FontSize::Pt12)
            .size;
        let dim = text.gamma_multiply(0.25);
        // Off: dim `S`, and no pill.
        assert_eq!(rig.texts(solo), [("S".to_owned(), dim, size)]);
        assert!(rig.dots(solo).is_empty());
        // On: lit.
        rig.click(solo.center());
        assert_eq!(rig.changes, [(1, 3, 1.0)]);
        assert_eq!(rig.texts(solo), [("S".to_owned(), text, size)]);
        assert!(rig.dots(solo).is_empty());
    }

    /// 12 pt at U = 32.
    const NAME_SIZE: f32 = 24.0;

    #[test]
    fn a_long_channel_name_is_truncated_keeping_its_last_5_characters() {
        let mut rig = Rig::new(1);
        let full = "A channel name far too long for its strip";
        rig.song.channels[1].name = full.to_owned();
        rig.frame(vec![]);
        let slot = rig.part(1, NAME);
        let texts = rig.text_rects(slot);
        let [(shown, at, size)] = &texts[..] else {
            panic!("one name: {texts:?}");
        };
        let (head, tail) = shown
            .split_once("...")
            .unwrap_or_else(|| panic!("{shown}: no ..."));
        assert!(full.starts_with(head) && head.len() > 5, "{shown}");
        assert_eq!(tail, "strip", "{shown}");
        assert_eq!(*size, NAME_SIZE);
        // Left-aligned in the slot, 4 pt in, and no wider than the slot.
        assert!(
            (at.left() - slot.left() - 4.0).abs() < 1.0,
            "{at:?} {slot:?}"
        );
        assert!(at.right() <= slot.right() + 1.0, "{at:?} {slot:?}");
    }

    #[test]
    fn a_short_channel_name_is_drawn_whole_left_aligned_in_its_slot() {
        let rig = Rig::new(1);
        for i in [0, 1] {
            let (slot, name) = (rig.part(i, NAME), &rig.song.channels[i].name);
            let texts = rig.text_rects(slot);
            let [(shown, at, size)] = &texts[..] else {
                panic!("one name: {texts:?}");
            };
            assert_eq!(shown, name);
            assert_eq!(*size, NAME_SIZE);
            assert!(
                (at.left() - slot.left() - 4.0).abs() < 1.0,
                "{at:?} {slot:?}"
            );
        }
    }

    #[test]
    fn the_name_is_in_the_readable_ink_on_its_raw_fill() {
        let theme = theme_by_id(0);
        let mut rig = Rig::new(1);
        rig.frame(vec![]);
        for i in [0, 1] {
            let channel = &rig.song.channels[i];
            let fill = channel_color(channel.hue, &theme);
            let ink = ink_on(fill, &theme).to_color32();
            let texts = rig.texts(rig.part(i, NAME));
            assert_eq!(
                texts,
                [(channel.name.clone(), ink, NAME_SIZE)],
                "strip {i}"
            );
        }
        // Below the name step the name bar is gone: the strip starts with the pan field.
        rig.view = Rect::from_min_size(VIEW.min, vec2(VIEW.width(), 165.0));
        rig.frame(vec![]);
        assert_eq!(ids(165.0, false)[0], PAN);
    }

    #[test]
    fn each_strip_meters_its_channel_over_the_fader_track() {
        use honeydew_audio::MeterSnapshot;
        use honeydew_audio::device::ModuleKey;
        let theme = theme_by_id(0);
        let mut rig = Rig::new(1);
        let meter = |channel, peak_left, peak_right| ModuleMeter {
            key: ModuleKey {
                channel,
                instance_id: 0,
            },
            value: MeterSnapshot {
                peak_left,
                peak_right,
                ..MeterSnapshot::default()
            },
            analysis: Vec::new(),
        };
        // The master at full scale on the left alone; channel 1 at −30 dB on both sides.
        let quiet = 10_f32.powf(-1.5);
        rig.meters = vec![meter(0, 1.0, 0.0), meter(1, quiet, quiet)];
        rig.frame(vec![]);
        // Two 6 pt bars with a 2 pt gap, over the fader's track (the 140 pt fader inset 0.5 U at
        // each end: the track is 108 pt), filled from the bottom by the meter law; the held peak a
        // 1 px line at the fill's top. 0 dB is (60/66)^1.6667 ≈ 0.853 up the track.
        let full = crate::ui::mini_mixer::meter(1.0);
        assert!((full - widgets::UNITY).abs() < 1e-3, "{full}");
        let bars = |i: usize| {
            let fader = rig.part(i, FADER);
            let track = widgets::fader_track(
                fader,
                &Metrics::from_pixels_per_point(1.0, DEFAULT_UI_SCALE),
            );
            let meter_rect = rig.part(i, METER);
            let (normal, hot) = (
                theme.colors.meter_normal.to_color32(),
                theme.colors.meter_hot.to_color32(),
            );
            let rects = rig.shapes.iter().filter_map(|s| match &s.shape {
                Shape::Rect(r)
                    if (r.fill == normal || r.fill == hot)
                        && r.rect.left() >= meter_rect.left()
                        && r.rect.right() <= meter_rect.right() + 1.0 =>
                {
                    Some((r.rect, r.fill))
                }
                _ => None,
            });
            (rects.collect::<Vec<_>>(), track, meter_rect)
        };
        let near = |a: f32, b: f32| (a - b).abs() < 1.5;
        let (master, track, meter_rect) = bars(0);
        // The left bar only: the green part, the gold part above −3 dB, and the held-peak line.
        assert_eq!(master.len(), 3, "{master:?}");
        let (normal, hot) = (
            theme.colors.meter_normal.to_color32(),
            theme.colors.meter_hot.to_color32(),
        );
        let top = track.bottom() - track.height() * full;
        let hot_top = track.bottom() - track.height() * METER_HOT;
        let mut by_y: Vec<_> = master.clone();
        by_y.sort_by(|a, b| {
            a.0.top()
                .partial_cmp(&b.0.top())
                .unwrap()
                .then(a.0.height().partial_cmp(&b.0.height()).unwrap())
        });
        let [(line, line_ink), (gold, gold_ink), (green, green_ink)] = &by_y[..] else {
            panic!("{by_y:?}")
        };
        assert_eq!((*line_ink, *gold_ink, *green_ink), (hot, hot, normal));
        assert!(near(line.top(), top) && near(line.height(), 1.0), "{line:?}");
        assert!(near(gold.top(), top) && near(gold.bottom(), hot_top), "{gold:?}");
        assert!(
            near(green.top(), hot_top) && near(green.bottom(), track.bottom()),
            "{green:?}"
        );
        for (rect, _) in &by_y {
            assert!(near(rect.left(), meter_rect.left()) && near(rect.width(), 6.0));
        }
        // Channel 1, both sides at −30 dB: below the hot threshold, so two green bars and two
        // held-peak lines, and nothing gold.
        let (one, track, meter_rect) = bars(1);
        assert_eq!(one.len(), 4, "{one:?}");
        let m = crate::ui::mini_mixer::meter(quiet);
        assert!(m > 0.1 && m < 0.5, "{m}");
        let top = track.bottom() - track.height() * m;
        assert!(one.iter().all(|(_, ink)| *ink == normal));
        let mut left: Vec<_> = one
            .iter()
            .filter(|(r, _)| near(r.left(), meter_rect.left()))
            .collect();
        left.sort_by(|a, b| {
            a.0.top()
                .partial_cmp(&b.0.top())
                .unwrap()
                .then(a.0.height().partial_cmp(&b.0.height()).unwrap())
        });
        let [(line, _), (bar, _)] = &left[..] else {
            panic!("{left:?}")
        };
        assert!(near(line.top(), top) && near(line.height(), 1.0), "{line:?}");
        assert!(
            near(bar.top(), top) && near(bar.bottom(), track.bottom()),
            "{bar:?}"
        );
        let right: Vec<_> = one
            .iter()
            .filter(|(r, _)| near(r.left(), meter_rect.left() + 8.0))
            .collect();
        assert_eq!(right.len(), 2, "{one:?}");
    }

    #[test]
    fn the_readout_shows_the_level_over_the_fader_and_the_output_row_names_main() {
        let mut rig = Rig::new(1);
        rig.song.channels[1].params.0[0] = 1.0;
        rig.frame(vec![]);
        assert_eq!(
            rig.texts(rig.part(1, READOUT))
                .into_iter()
                .map(|t| t.0)
                .collect::<Vec<_>>(),
            ["+6.0 dB"]
        );
        let output = rig.texts(rig.part(1, OUTPUT));
        assert!(output.iter().any(|t| t.0 == "→"), "{output:?}");
        assert!(output.iter().any(|t| t.0 == "Main"), "{output:?}");
        // No return sends: both send fields read "A −inf" / "B −inf", face-only.
        for (part, letter) in [(SEND0, "A"), (SEND1, "B")] {
            let texts = rig.texts(rig.part(1, part));
            assert!(texts.iter().any(|t| t.0 == letter), "{texts:?}");
            assert!(texts.iter().any(|t| t.0 == "-inf."), "{texts:?}");
        }
        assert_eq!(rig.changes, []);
        // No devices: the list says so.
        assert_eq!(
            rig.texts(rig.part(1, DEVICES))
                .into_iter()
                .map(|t| t.0)
                .collect::<Vec<_>>(),
            ["No devices"]
        );
    }

    #[test]
    fn cue_and_arm_toggle_the_channel_file_flags() {
        let mut rig = Rig::new(1);
        let (cue, arm) = (rig.part(1, CUE), rig.part(1, ARM));
        let theme = theme_by_id(0);
        let size = Metrics::from_pixels_per_point(1.0, DEFAULT_UI_SCALE)
            .font_id(FontSize::Pt12)
            .size;
        assert!(!rig.song.channels[1].file.cue);
        assert!(!rig.song.channels[1].file.record_armed);
        // Cue shows its "C", dim until on.
        let dim = theme.colors.text_secondary.to_color32();
        assert_eq!(rig.texts(cue), [("C".to_owned(), dim, size)]);
        rig.click(cue.center());
        assert!(rig.song.channels[1].file.cue);
        assert_eq!(
            rig.texts(cue),
            [(
                "C".to_owned(),
                theme.colors.background.to_color32(),
                size
            )]
        );
        // Arm shows its ring; the dot fills while armed. (The ring is a circle too, with a
        // transparent fill, so the dot is the circle in the recording colour.)
        let red = theme.colors.recording.to_color32();
        assert!(!rig.dots(arm).iter().any(|(_, ink)| *ink == red));
        rig.click(arm.center());
        assert!(rig.song.channels[1].file.record_armed);
        assert!(rig.dots(arm).iter().any(|(at, ink)| *at == arm.center() && *ink == red));
        // File flags are not params: no change is reported for them.
        assert_eq!(rig.changes, []);
    }

    #[test]
    fn the_master_name_reads_its_held_peak_and_goes_red_over_0_dbfs_until_tapped() {
        use honeydew_audio::MeterSnapshot;
        use honeydew_audio::device::ModuleKey;
        let mut rig = Rig::new(1);
        let master = |peak: f32| ModuleMeter {
            key: ModuleKey {
                channel: 0,
                instance_id: 0,
            },
            value: MeterSnapshot {
                peak_left: peak / 2.0,
                peak_right: peak,
                ..MeterSnapshot::default()
            },
            analysis: Vec::new(),
        };
        let name = rig.part(0, NAME);
        let red = crate::theme::RECORD_COLOR.to_color32();
        let lit = |rig: &Rig| {
            (rig.shapes.iter())
                .any(|s| matches!(&s.shape, Shape::Rect(r) if r.fill == red && r.rect == name))
        };
        let text = |rig: &Rig| rig.texts(name)[0].0.clone();
        let master_name = rig.song.channels[0].name.clone();
        assert_eq!(text(&rig), master_name);
        // The louder side's peak in dB, in place of the name.
        rig.meters = vec![master(0.5)];
        rig.frame(vec![]);
        assert_eq!((text(&rig), lit(&rig)), ("-6.0 dB".into(), false));
        // Over 0 dBFS: red. The peak holds a second while the level drops, then falls to it at the meters' release.
        rig.meters = vec![master(1.2)];
        rig.frame(vec![]);
        assert_eq!((text(&rig), lit(&rig)), ("+1.6 dB".into(), true));
        rig.meters = vec![master(0.25)];
        rig.idle(0.9);
        assert_eq!((text(&rig), lit(&rig)), ("+1.6 dB".into(), true));
        rig.idle(0.6);
        assert_eq!((text(&rig), lit(&rig)), ("-12.0 dB".into(), true));
        // A tap on it puts the red out; under −60 dB the name is back.
        rig.click(name.center());
        assert!(!lit(&rig));
        rig.meters = vec![master(0.0)];
        rig.idle(3.0);
        assert_eq!((text(&rig), lit(&rig)), (master_name, false));
    }
}
