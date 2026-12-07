//! The header column and its expanded mini mixer.

use eframe::egui::epaint::ClippedShape;
use eframe::egui::{Color32, Event, Modifiers, PointerButton, Pos2, Rect, Shape, pos2, vec2};
use honeydew_audio::MeterSnapshot;
use honeydew_audio::device::{ModuleKey, ModuleMeter};

use super::*;
use crate::metrics::{DEFAULT_UI_SCALE, Metrics};
use crate::song::SynthKind;
use crate::theme::theme_by_id;
use crate::ui::clips::{ink_on, mix};
use crate::ui::main_screen::track_rows;
use crate::ui::offscreen::Offscreen;

/// U at ppp 1, t = ceil(32/16) = 2, and the default 2 U row.
const U: f32 = 32.0;
const T: f32 = 2.0;
const ROW_H: f32 = 64.0;

fn r(x0: f32, y0: f32, x1: f32, y1: f32) -> Rect {
    Rect::from_min_max(pos2(x0, y0), pos2(x1, y1))
}

fn m(ppp: f32) -> Metrics {
    Metrics::from_pixels_per_point(ppp, DEFAULT_UI_SCALE)
}

fn ids(placed: &[(NodeId, Rect)]) -> Vec<NodeId> {
    placed.iter().map(|p| p.0).collect()
}

/// The x ranges of the parts, in U.
fn xs_u(placed: &[(NodeId, Rect)]) -> Vec<(NodeId, f32, f32)> {
    (placed.iter())
        .map(|&(id, r)| (id, r.left() / U, r.right() / U))
        .collect()
}

// ---- the stack ----

#[test]
fn at_c_1_a_primary_row_is_two_lines_fold_and_name_then_buttons_volume_and_pan() {
    // A 13.5 U row, 2 U less the 1 px gap, at ppp 1 and 2: Suhina's Side shape, name first.
    // Line 1 (y 6.5–26.5 at ppp 1): the fold slot at 12–32, the name at 38–410.
    // Line 2 (y 36.5–56.5): the track-on toggle at 37–67, `Solo` at 69–95, cue at 97–123, the level
    // at 129–366, pan at 370–410.
    // The x ranges are the same at both ppps; the y lines shift by the 1 px gap's half point.
    for ppp in [1.0, 2.0] {
        let row = r(0.0, 0.0, 13.5 * U, ROW_H - 1.0 / ppp);
        let placed = parts(RowKind::Primary, row, true, HeaderFlags::default(), &m(ppp));
        assert_eq!(
            xs_u(&placed),
            [
                (FOLD, 12.0 / U, 1.0),
                (HEADER, 38.0 / U, 410.0 / U),
                (MUTE, 37.0 / U, 67.0 / U),
                (SOLO, 69.0 / U, 95.0 / U),
                (CUE, 97.0 / U, 123.0 / U),
                // The arm and monitor leaves keep their room even though this track has neither,
                // so the buttons stand in the same columns down the track list.
                (ARM, 125.0 / U, 151.0 / U),
                (MONITOR, 153.0 / U, 185.0 / U),
                (LEVEL, 191.0 / U, 366.0 / U),
                (PAN, 370.0 / U, 410.0 / U),
            ],
            "ppp {ppp}"
        );
        let line = |id: NodeId| {
            (placed.iter().find(|p| p.0 == id).unwrap().1.y_range())
        };
        let slack = (row.height() - 62.0) / 2.0;
        assert_eq!(line(FOLD), (6.0 + slack)..(26.0 + slack), "ppp {ppp}");
        assert_eq!(line(MUTE), (36.0 + slack)..(56.0 + slack), "ppp {ppp}");
    }
}

#[test]
fn a_full_primary_row_has_the_automation_button_sends_and_arm_and_monitor_on_their_lines() {
    // The same row with every header control: the automation button and two send fields join line 1, the
    // cue, arm and monitor buttons join line 2. Line 1: fold 12–32, auto 34–60, name 66–273, sends
    // 279–343 and 346–410. Line 2: track-on 37–67, `Solo` 69–95, cue 97–123, arm 125–151, monitor
    // 153–185, level 191–366, pan 370–410.
    let flags = HeaderFlags {
        armable: true,
        notes: true,
        lanes: true,
        sends: 2,
        collapsed: false,
    };
    let row = r(0.0, 0.0, 13.5 * U, ROW_H - 1.0);
    let placed = parts(RowKind::Primary, row, true, flags, &m(1.0));
    assert_eq!(
        xs_u(&placed),
        [
            (FOLD, 12.0 / U, 1.0),
            (AUTO, 34.0 / U, 60.0 / U),
            (HEADER, 66.0 / U, 273.0 / U),
            (SEND0, 279.0 / U, 343.0 / U),
            (SEND1, 346.0 / U, 410.0 / U),
            (MUTE, 37.0 / U, 67.0 / U),
            (SOLO, 69.0 / U, 95.0 / U),
            (CUE, 97.0 / U, 123.0 / U),
            (ARM, 125.0 / U, 151.0 / U),
            (MONITOR, 153.0 / U, 185.0 / U),
            (LEVEL, 191.0 / U, 366.0 / U),
            (PAN, 370.0 / U, 410.0 / U),
        ]
    );
}

#[test]
fn the_masters_unsolo_all_takes_mute_and_solo_so_its_pan_and_level_line_up() {
    let row = r(0.0, 0.0, 13.5 * U, 63.0);
    let placed = parts(RowKind::Master, row, true, HeaderFlags::default(), &m(1.0));
    assert_eq!(
        xs_u(&placed),
        [
            (FOLD, 12.0 / U, 1.0),
            (HEADER, 38.0 / U, 410.0 / U),
            (UNSOLO, 37.0 / U, 95.0 / U),
            (LEVEL, 101.0 / U, 366.0 / U),
            (PAN, 370.0 / U, 410.0 / U),
        ]
    );
    // The name leaf is the header's rect.
    assert_eq!(
        header_rect(RowKind::Master, row, true, HeaderFlags::default(), &m(1.0)),
        r(38.0, 6.5, 410.0, 26.5)
    );
    assert_eq!(
        header_rect(RowKind::Primary, row, true, HeaderFlags::default(), &m(1.0)),
        r(38.0, 6.5, 410.0, 26.5)
    );
}

#[test]
fn a_sub_track_row_is_a_4_5_u_header_and_an_8_75_u_slider() {
    let row = r(0.0, 64.0, 13.5 * U, 127.0);
    let placed = parts(RowKind::Sub, row, true, HeaderFlags::default(), &m(2.0));
    assert_eq!(xs_u(&placed), [(HEADER, 0.0, 4.5), (SLIDER, 4.5, 13.25)]);
    assert_eq!(
        header_rect(RowKind::Sub, row, true, HeaderFlags::default(), &m(1.0)).width(),
        4.5 * U
    );
}

#[test]
fn collapsed_or_animating_the_header_is_the_whole_row_and_nothing_else_takes_space() {
    for kind in [RowKind::Primary, RowKind::Master, RowKind::Sub] {
        // c = 0.5: 7.5 U.
        let row = r(0.0, 0.0, 7.5 * U, 63.0);
        let placed = parts(kind, row, false, HeaderFlags::default(), &m(1.0));
        assert_eq!(ids(&placed), [HEADER]);
        assert_eq!(
            header_rect(kind, row, false, HeaderFlags::default(), &m(1.0)),
            row
        );
    }
}


#[test]
fn the_meter_law() {
    let near = |a: f32, b: f32| (a - b).abs() < 1e-4;
    // 0 dB: (60/66)^1.6667.
    assert!(near(meter(1.0), (60.0f32 / 66.0).powf(1.6667)));
    // +6 dB reaches the top; louder is clamped.
    assert!(near(meter(10f32.powf(6.0 / 20.0)), 1.0));
    assert_eq!(meter(4.0), 1.0);
    // −60 dB is the bottom, and 0.001 or less is 0.
    assert!(meter(0.0011) > 0.0 && meter(0.0011) < 1e-3);
    assert_eq!(meter(0.001), 0.0);
    assert_eq!(meter(0.0), 0.0);
    assert_eq!(meter(f32::NAN), 0.0);
}

// ---- drawn ----

/// The master (0), a MiniSynth (1) with an automation track on its Pan (channel scope, lane 1) and one on its module's
/// param 1 (lane 2), and a Drums channel (2).
fn song() -> Song {
    let mut song = Song::default();
    song.add_channel(ChannelKind::Synth(SynthKind::MiniSynth));
    song.add_channel(ChannelKind::Drums);
    let module = module(&song);
    let ch = &mut song.channels[1];
    ch.add_automation_lane(module);
    ch.add_automation_lane(AutomationTarget {
        instance_id: 0,
        param: 1,
    });
    song
}

/// The MiniSynth module's param 1.
fn module(song: &Song) -> AutomationTarget {
    AutomationTarget {
        instance_id: song.channels[1].rack.modules[0].instance_id,
        param: 1,
    }
}

struct Rig {
    screen: Offscreen,
    song: Song,
    expanded: bool,
    current: (usize, usize),
    press: f32,
    multitrack: bool,
    meters: Vec<ModuleMeter>,
    /// Every change since the rig was made, and the last touch.
    changes: Vec<(usize, AutomationTarget, f32)>,
    touch: Option<(usize, Touch)>,
    /// Whether any frame so far asked the app to mark the song changed.
    song_changed: bool,
    shapes: Vec<ClippedShape>,
}

impl Rig {
    fn new(expanded: bool) -> Self {
        let mut rig = Self {
            screen: Offscreen::new(),
            song: song(),
            expanded,
            current: (1, 0),
            press: 1.0,
            multitrack: false,
            meters: Vec::new(),
            changes: Vec::new(),
            touch: None,
            song_changed: false,
            shapes: Vec::new(),
        };
        rig.frame(vec![]);
        rig
    }

    fn width(&self) -> f32 {
        if self.expanded { 13.5 * U } else { 1.5 * U }
    }

    fn frame(&mut self, events: Vec<Event>) {
        let rows = track_rows(&self.song, false);
        let shown: Vec<(TrackRow, f32)> = (rows.iter().enumerate())
            .map(|(i, &row)| (row, i as f32 * ROW_H))
            .collect();
        let col = Column {
            left: 0.0,
            width: self.width(),
            expanded: self.expanded,
            current: self.current,
            press: self.press,
            multitrack: self.multitrack,
            meters: Some(&self.meters),
        };
        let clip = r(0.0, 0.0, col.width, 540.0);
        let (song, mut out) = (&mut self.song, Output::default());
        self.shapes = self.screen.frame(events, &mut |ui, cx| {
            out = show(ui, cx, song, &shown, ROW_H, &col, clip);
        });
        self.changes.extend(out.changes);
        self.touch = out.touch.or(self.touch);
        self.song_changed = self.song_changed || out.song_changed;
    }

    fn button(&mut self, pos: Pos2, pressed: bool) {
        self.frame(vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            },
        ]);
    }

    fn tap(&mut self, pos: Pos2) {
        self.frame(vec![Event::PointerMoved(pos)]);
        self.button(pos, true);
        self.button(pos, false);
    }

    fn drag(&mut self, from: Pos2, to: Pos2) {
        self.frame(vec![Event::PointerMoved(from)]);
        self.button(from, true);
        for k in 1..=4 {
            self.frame(vec![Event::PointerMoved(
                from + (to - from) * k as f32 / 4.0,
            )]);
        }
        self.button(to, false);
    }

    /// The filled rects of the last frame, in drawing order.
    fn rects(&self) -> Vec<(Rect, Color32)> {
        (self.shapes.iter())
            .filter_map(|s| match &s.shape {
                Shape::Rect(r) => Some((r.rect, r.fill)),
                _ => None,
            })
            .collect()
    }

    fn circles(&self) -> Vec<(Pos2, f32, Color32)> {
        (self.shapes.iter())
            .filter_map(|s| match &s.shape {
                Shape::Circle(c) => Some((c.center, c.radius, c.fill)),
                _ => None,
            })
            .collect()
    }

    /// The texts of the last frame: text, colour, font size, galley rect.
    fn texts(&self) -> Vec<(String, Color32, f32, Rect)> {
        (self.shapes.iter())
            .filter_map(|s| match &s.shape {
                Shape::Text(t) => {
                    let format = &t.galley.job.sections[0].format;
                    let rect = t.galley.rect.translate(t.pos.to_vec2());
                    Some((
                        t.galley.text().to_owned(),
                        format.color,
                        format.font_id.size,
                        rect,
                    ))
                }
                _ => None,
            })
            .collect()
    }

    /// The convex polygons' points and fills.
    fn triangles(&self) -> Vec<(Vec<Pos2>, Color32)> {
        (self.shapes.iter())
            .filter_map(|s| match &s.shape {
                Shape::Path(p) if p.points.len() == 3 => Some((p.points.clone(), p.fill)),
                _ => None,
            })
            .collect()
    }

    fn ink(&self, channel: usize) -> Color32 {
        let theme = theme_by_id(0);
        channel_color(self.song.channels[channel].hue, &theme).to_color32()
    }
}

fn colors() -> crate::theme::ThemeColors {
    theme_by_id(0).colors
}

/// Row `i`'s rect less its gap, in a column `w` wide.
fn row(i: usize, w: f32) -> Rect {
    r(0.0, i as f32 * ROW_H, w, (i + 1) as f32 * ROW_H - 1.0)
}

/// A primary row's header fill: its track colour at 82% over `moduleFill`, the current track's over the
/// selected background.
fn header_fill(rig: &Rig, channel: usize, current: bool) -> Color32 {
    let theme = theme_by_id(0);
    let channel = channel_color(rig.song.channels[channel].hue, &theme);
    let fill = if current {
        mix(colors().header_selected, channel, HEADER_TINT)
    } else {
        mix(colors().module_fill, channel, HEADER_TINT)
    };
    fill.to_color32()
}

#[test]
fn rows_are_the_tinted_header_fill_and_sub_tracks_control_fill_never_the_channel_colour() {
    // Rows: master, the synth, its two automation tracks, the drums.
    for expanded in [false, true] {
        let rig = Rig::new(expanded);
        let w = rig.width();
        let c = colors();
        let rects = rig.rects();
        for (i, fill) in [
            (0, header_fill(&rig, 0, false)),
            (1, header_fill(&rig, 1, true)),
            (2, c.control_fill.to_color32()),
            (3, c.control_fill.to_color32()),
            (4, header_fill(&rig, 2, false)),
        ] {
            assert!(
                rects.contains(&(row(i, w), fill)),
                "row {i}, expanded {expanded}"
            );
        }
        // No row is filled with its channel colour (only the current synth's cell, all of its row while collapsed).
        assert!(!(rects.iter()).any(|&(r, fill)| r.width() == w && fill == rig.ink(2)));
        let synth = (rects.iter()).filter(|&&(_, fill)| fill == rig.ink(1) && w > 1.5 * U);
        assert!(
            synth.clone().all(|&(r, _)| r.width() < w),
            "expanded {expanded}"
        );
    }
}

#[test]
fn only_the_current_channels_cell_is_filled_with_its_colour_and_its_icon_drawn_in_module_fill() {
    // Collapsed: the current synth's 1.5 U cell is filled with its colour, its icon drawn in moduleFill.
    let rig = Rig::new(false);
    let cell = |i: usize| row(i, 1.5 * U);
    assert!(rig.rects().contains(&(cell(1), rig.ink(1))));
    assert!(!(rig.rects().iter()).any(|&(r, f)| r == cell(4) && f == rig.ink(2)));
    let icon_fills: Vec<Color32> = (rig.shapes.iter())
        .filter_map(|s| match &s.shape {
            Shape::Path(p) if p.points.len() > 3 && cell(1).contains(p.points[0]) => Some(p.fill),
            Shape::Rect(rr)
                if rr.rect.width() < 1.5 * U && cell(1).contains(rr.rect.center()) =>
            {
                Some(if rr.fill == Color32::TRANSPARENT {
                    rr.stroke.color
                } else {
                    rr.fill
                })
            }
            _ => None,
        })
        .collect();
    assert!(
        !icon_fills.is_empty()
            && icon_fills
                .iter()
                .all(|&f| f == colors().module_fill.to_color32())
    );
    // The drums' icon is in its channel colour, on the row.
    let drums_icon = (rig.shapes.iter()).any(|s| match &s.shape {
        Shape::Rect(rr) => {
            cell(4).contains(rr.rect.center())
                && rr.fill == rig.ink(2)
                && rr.rect.width() < 1.5 * U
        }
        _ => false,
    });
    assert!(drums_icon);
}

#[test]
fn expanded_the_band_is_6_pt_of_the_channel_colour_and_the_icon_is_in_the_names_ink() {
    let rig = Rig::new(true);
    // Row 1 is channel 1 (MiniSynth, the current channel): the band at its left edge, a row tall less the gap.
    assert!(rig.rects().contains(&(row(1, 6.0), rig.ink(1))));
    // The type icon sits in the name leaf's left 16 pt, in the ink that reads on the tinted header fill.
    let theme = theme_by_id(0);
    let name_ink = |channel: usize, current: bool| {
        let fill = if current {
            mix(
                colors().header_selected,
                channel_color(rig.song.channels[channel].hue, &theme),
                HEADER_TINT,
            )
        } else {
            mix(
                colors().module_fill,
                channel_color(rig.song.channels[channel].hue, &theme),
                HEADER_TINT,
            )
        };
        ink_on(fill, &theme).to_color32()
    };
    // The icon's 16 pt box, widened by a point: the first line's height, left of the name text (which
    // starts at 57) and right of the fold triangle (which ends at 32).
    let icon_box = |i: usize| {
        r(
            37.0,
            i as f32 * ROW_H + 6.5,
            55.0,
            i as f32 * ROW_H + 26.5,
        )
    };
    let icon_fills = |i: usize| -> Vec<Color32> {
        let box_ = icon_box(i);
        (rig.shapes.iter())
            .filter_map(|s| match &s.shape {
                Shape::Path(p) if p.points.len() > 3 && box_.contains(p.points[0]) => {
                    Some(p.fill)
                }
                Shape::Rect(rr)
                    if rr.rect.width() < 16.0 && box_.contains(rr.rect.center()) =>
                {
                    Some(if rr.fill == Color32::TRANSPARENT {
                        rr.stroke.color
                    } else {
                        rr.fill
                    })
                }
                _ => None,
            })
            .collect()
    };
    let synth = icon_fills(1);
    assert!(
        !synth.is_empty() && synth.iter().all(|&f| f == name_ink(1, true)),
        "{synth:?}"
    );
    let drums = icon_fills(4);
    assert!(
        !drums.is_empty() && drums.iter().all(|&f| f == name_ink(2, false)),
        "{drums:?}"
    );
}


#[test]
fn the_current_channels_rows_are_drawn_last() {
    let mut rig = Rig::new(false);
    let order = |rig: &Rig| -> Vec<usize> {
        let mut rows: Vec<usize> = (rig.rects().iter())
            .filter_map(|&(rr, _)| (0..5).find(|&i| rr == row(i, 1.5 * U)))
            .collect();
        // The current cell's fill is its whole collapsed row.
        rows.dedup();
        rows
    };
    assert_eq!(order(&rig), [0, 4, 1, 2, 3]);
    rig.current = (2, 0);
    rig.frame(vec![]);
    assert_eq!(order(&rig), [0, 1, 2, 3, 4]);
    rig.current = (0, 0);
    rig.frame(vec![]);
    assert_eq!(order(&rig), [1, 2, 3, 4, 0]);
}

#[test]
fn the_current_cell_grows_vertically_only_by_its_press_and_the_icon_stays() {
    let mut rig = Rig::new(false);
    // 1 + 10/h at h = 63 points: 10 px more, centred.
    rig.press = 1.0 + 10.0 / 63.0;
    rig.frame(vec![]);
    let cell = row(1, 1.5 * U);
    let grown = Rect::from_center_size(cell.center(), vec2(cell.width(), 73.0));
    let fill = rig
        .rects()
        .into_iter()
        .find(|&(_, f)| f == rig.ink(1))
        .unwrap()
        .0;
    assert!(
        (fill.height() - 73.0).abs() < 1e-3 && fill.x_range() == grown.x_range(),
        "{fill:?}"
    );
    assert!((fill.center().y - cell.center().y).abs() < 1e-3);
}

#[test]
fn controls_and_labels_show_only_at_c_1() {
    let rig = Rig::new(false);
    assert!(rig.texts().is_empty());
    assert!(rig.circles().is_empty(), "no slider thumbs");
    let rig = Rig::new(true);
    let texts: Vec<String> = rig.texts().into_iter().map(|t| t.0).collect();
    // Master: no `Solo`. The synth, the drums: an "S" each.
    assert_eq!(texts.iter().filter(|t| *t == "S").count(), 2);
    assert!(texts.contains(&"MASTER".to_owned()));
}

#[test]
fn the_name_is_16_pt_left_after_its_type_icon_in_the_ink_that_reads_on_the_header_fill() {
    let mut rig = Rig::new(true);
    rig.song.channels[2].name = String::new();
    rig.song.add_channel(ChannelKind::EffectTrack);
    rig.song.channels[3].name = String::new();
    rig.frame(vec![]);
    let texts = rig.texts();
    let find = |label: &str| texts.iter().find(|t| t.0 == label).cloned().expect(label);
    // 12 pt at U = 32: floor(32·12/16) = 24 px. The name's ink reads on the tinted header fill.
    let theme = theme_by_id(0);
    let name_ink = |channel: usize, current: bool| {
        let fill = if current {
            mix(
                colors().header_selected,
                channel_color(rig.song.channels[channel].hue, &theme),
                HEADER_TINT,
            )
        } else {
            mix(
                colors().module_fill,
                channel_color(rig.song.channels[channel].hue, &theme),
                HEADER_TINT,
            )
        };
        ink_on(fill, &theme).to_color32()
    };
    // Left-aligned after the 16 pt type icon and a 3 pt gap: the name leaf starts at 38, so the text starts
    // at 57. Its centre is the first line's centre.
    let (_, color, size, rect) = find("MiniSynth");
    assert_eq!((color, size), (name_ink(1, true), 24.0));
    assert!((rect.left() - 57.0).abs() < 1.0, "{rect:?}");
    assert!((rect.center().y - (ROW_H + 16.5)).abs() < 1.0, "{rect:?}");
    assert_eq!(find("MASTER").1, name_ink(0, false));
    assert_eq!(find("CHANNEL").1, name_ink(2, false));
    find("AUX");
    // A sub-track row shows its track's name, 12 pt, right and top, as before.
    let label = rig.song.channels[1].lanes[1].label.clone();
    assert!(!label.is_empty());
    assert_eq!(find(&label).3.top(), 2.0 * ROW_H + T);
}


#[test]
fn a_long_name_is_cut_in_the_middle_keeping_five_characters() {
    let mut rig = Rig::new(true);
    rig.song.channels[1].name =
        "A very long channel name that cannot fit in its row, not even at eight points".into();
    rig.frame(vec![]);
    let texts = rig.texts();
    let cut = texts
        .iter()
        .find(|t| t.0.contains("..."))
        .expect("a truncated name");
    assert!(cut.0.ends_with("oints"), "{}", cut.0);
    assert!(cut.3.width() <= 12.5 * U, "{:?}", cut.3);
}

/// A channel's part `id` at c = 1 (row `i`), laid out with `flags`.
fn part(kind: RowKind, i: usize, id: NodeId, flags: HeaderFlags) -> Rect {
    (parts(kind, row(i, 13.5 * U), true, flags, &m(1.0)).into_iter())
        .find(|p| p.0 == id)
        .unwrap()
        .1
}

/// The header flags for the rig's song at row `i`: the synth (row 1) is armable, monitored and has lanes;
/// the drums (row 4) is armable and monitored; the master and the sub rows have none.
fn row_flags(rig: &Rig, i: usize) -> HeaderFlags {
    let rows = track_rows(&rig.song, false);
    header_flags(&rig.song, &rows[i])
}

#[test]
fn mute_is_the_track_number_button_in_control_selected_while_on_and_a_tap_toggles_param_2() {
    let mut rig = Rig::new(true);
    let mute = part(RowKind::Primary, 1, MUTE, row_flags(&rig, 1));
    let look = |rig: &Rig| {
        let fill = (rig.rects().into_iter())
            .find(|&(r, _)| r == mute)
            .map(|(_, f)| f)
            .unwrap();
        let label = (rig.texts().into_iter())
            .find(|t| t.0 == "2" && mute.contains(t.3.center()))
            .unwrap();
        (fill, label.1, label.2)
    };
    let (control_selected, control_fill, background) = (
        colors().control_selected.to_color32(),
        colors().control_fill.to_color32(),
        colors().background.to_color32(),
    );
    // Mute 0, audible: a `controlSelected` button, the track's number in the dark background colour;
    // 12 pt (24 px). The button is its leaf: 30 pt wide, on the second line.
    assert_eq!(mute.width(), TRACK_ON_W);
    assert_eq!(look(&rig), (control_selected, background, 24.0));
    rig.tap(mute.center());
    let target = AutomationTarget {
        instance_id: 0,
        param: 2,
    };
    assert_eq!(rig.changes, [(1, target, 1.0)]);
    assert_eq!(rig.song.channels[1].params.0[2], 1.0);
    // Off the button (a hovered one is lit): a `controlFill` button, the number dimmed toward the background.
    rig.frame(vec![Event::PointerMoved(pos2(1000.0, 500.0))]);
    let dim = mix(colors().text, colors().background, 0.5).to_color32();
    assert_eq!(look(&rig), (control_fill, dim, 24.0));
    // The touch goes to the app's recent control.
    assert_eq!(rig.touch.map(|t| (t.0, t.1.target)), Some((1, target)));
}

#[test]
fn solo_is_a_rect_button_with_the_accent_fill_while_on_and_a_tap_toggles_param_3() {
    let mut rig = Rig::new(true);
    let solo = part(RowKind::Primary, 1, SOLO, row_flags(&rig, 1));
    let (text_secondary, control_fill, accent, on_accent) = (
        colors().text_secondary.to_color32(),
        colors().control_fill.to_color32(),
        colors().accent.to_color32(),
        colors().text_on_accent.to_color32(),
    );
    let look = |rig: &Rig| {
        let fill = (rig.rects().into_iter())
            .find(|&(r, _)| r == solo)
            .map(|(_, f)| f)
            .unwrap();
        let label = (rig.texts().into_iter())
            .find(|t| t.0 == "S" && solo.contains(t.3.center()))
            .unwrap();
        (fill, label.1, label.2)
    };
    // Off: a `controlFill` button, the label in the secondary text; 12 pt (24 px). The button is its leaf.
    assert_eq!(solo.width(), BTN_W);
    assert_eq!(look(&rig), (control_fill, text_secondary, 24.0));
    rig.tap(solo.center());
    assert_eq!(rig.song.channels[1].params.0[3], 1.0);
    // Off the button (a hovered one is lit): the accent fill, the label in the accent's text colour.
    rig.frame(vec![Event::PointerMoved(pos2(1000.0, 500.0))]);
    assert_eq!(look(&rig), (accent, on_accent, 24.0));
    // Not exclusive: the drums' Solo goes on too, the synth's stays.
    rig.tap(part(RowKind::Primary, 4, SOLO, row_flags(&rig, 4)).center());
    assert_eq!(
        (
            rig.song.channels[1].params.0[3],
            rig.song.channels[2].params.0[3]
        ),
        (1.0, 1.0)
    );
    rig.tap(solo.center());
    assert_eq!(rig.song.channels[1].params.0[3], 0.0);
    let solo3 = AutomationTarget {
        instance_id: 0,
        param: 3,
    };
    assert_eq!(
        rig.changes,
        [(1, solo3, 1.0), (2, solo3, 1.0), (1, solo3, 0.0)]
    );
}

#[test]
fn cue_is_a_headphone_button_in_control_selected_while_on_and_a_tap_toggles_it() {
    let mut rig = Rig::new(true);
    let cue = part(RowKind::Primary, 1, CUE, row_flags(&rig, 1));
    let (control_selected, control_fill) = (
        colors().control_selected.to_color32(),
        colors().control_fill.to_color32(),
    );
    let fill = |rig: &Rig| {
        (rig.rects().into_iter())
            .find(|&(r, _)| r == cue)
            .map(|(_, f)| f)
            .unwrap()
    };
    // Off: a `controlFill` button, 26 pt wide, between `Solo` and the arm. The button is its leaf.
    assert_eq!(cue.width(), BTN_W);
    assert_eq!(fill(&rig), control_fill);
    assert!(!rig.song.channels[1].file.cue);
    rig.tap(cue.center());
    assert!(rig.song.channels[1].file.cue);
    assert!(rig.song_changed);
    // On: the `controlSelected` fill. A tap turns it off again.
    assert_eq!(fill(&rig), control_selected);
    rig.tap(cue.center());
    rig.frame(vec![Event::PointerMoved(pos2(1000.0, 500.0))]);
    assert!(!rig.song.channels[1].file.cue);
    assert_eq!(fill(&rig), control_fill);
}

#[test]
fn the_fold_triangle_points_down_for_an_open_group_and_right_for_a_leaf_or_a_folded_group() {
    let mut rig = Rig::new(true);
    // The tip is the triangle's point nearest its slot's centre.
    let tip = |rig: &Rig, row: usize| {
        let slot = part(RowKind::Primary, row, FOLD, row_flags(rig, row));
        let c = slot.center();
        let (pts, _) = rig
            .triangles()
            .into_iter()
            .find(|(pts, _)| pts.iter().all(|p| slot.expand(1.0).contains(*p)))
            .unwrap();
        *pts.iter()
            .min_by(|a, b| {
                (*a - c)
                    .length()
                    .partial_cmp(&(*b - c).length())
                    .unwrap()
            })
            .unwrap()
    };
    // Row 1 is the synth, a group with its lanes out: down. Row 4 is the drums, a leaf: right.
    let slot1 = part(RowKind::Primary, 1, FOLD, row_flags(&rig, 1));
    assert_eq!(tip(&rig, 1), slot1.center() + vec2(0.0, 2.0));
    let slot4 = part(RowKind::Primary, 4, FOLD, row_flags(&rig, 4));
    assert_eq!(tip(&rig, 4), slot4.center() + vec2(2.0, 0.0));
    // Zip the synth's lanes: a folded group, with the headers on the right, points right.
    rig.song.channels[1].zipped = true;
    rig.frame(vec![]);
    let slot1 = part(RowKind::Primary, 1, FOLD, row_flags(&rig, 1));
    assert_eq!(tip(&rig, 1), slot1.center() + vec2(2.0, 0.0));
}

#[test]
fn pan_and_level_follow_the_finger_one_to_one_and_a_double_tap_resets_them() {
    let mut rig = Rig::new(true);
    let level = part(RowKind::Primary, 1, LEVEL, row_flags(&rig, 1));
    let pan = part(RowKind::Master, 0, PAN, row_flags(&rig, 0));
    // The level track runs 0.5 U in from both ends: a quarter of it is +0.25.
    let track = level.width() - U;
    let v0 = rig.song.channels[1].params.0[0];
    let from = pos2(level.left() + 0.5 * U + v0 * track, level.center().y);
    rig.drag(from, from + vec2(0.25 * track, 0.0));
    let v = rig.song.channels[1].params.0[0];
    assert!((v - (v0 + 0.25).min(1.0)).abs() < 1e-3, "{v0} → {v}");
    assert!(rig.changes.iter().all(|c| c.1.param == 0 && c.0 == 1));
    // A double tap: the Level reset, 0.85312.
    rig.tap(from);
    rig.tap(from);
    assert_eq!(rig.song.channels[1].params.0[0], widgets::UNITY);
    // The master's pan: dragged, then reset to the middle.
    let mid = pan.center();
    rig.drag(mid, mid - vec2(0.25 * (pan.width() - U), 0.0));
    assert!((rig.song.channels[0].params.0[1] - 0.25).abs() < 1e-3);
    rig.tap(pos2(pan.left() + 0.5 * U + 0.25 * (pan.width() - U), mid.y));
    rig.tap(pos2(pan.left() + 0.5 * U + 0.25 * (pan.width() - U), mid.y));
    assert_eq!(rig.song.channels[0].params.0[1], 0.5);
}

#[test]
fn the_sliders_are_suhina_fields_a_capsule_for_level_a_flat_field_for_pan() {
    let mut rig = Rig::new(true);
    rig.song.channels[1].params.0[1] = 1.0;
    rig.song.channels[1].params.0[0] = 0.0;
    rig.frame(vec![]);
    let (pan, level) = (
        part(RowKind::Primary, 1, PAN, row_flags(&rig, 1)),
        part(RowKind::Primary, 1, LEVEL, row_flags(&rig, 1)),
    );
    let (control_fill, text, pan_background, control_selected) = (
        colors().control_fill.to_color32(),
        colors().text.to_color32(),
        colors().pan_background.to_color32(),
        colors().control_selected.to_color32(),
    );
    // No thumbs on the fields: the value sits on the field, not on a disc.
    assert!(
        !(rig.circles().into_iter())
            .any(|c| pan.contains(c.0) || level.contains(c.0))
    );
    // The fields: 20 pt tall, centred, 0.5 U in — the level capsule in `controlFill`, the pan field in
    // the pan background.
    let field = |leaf: Rect| {
        r(
            leaf.left() + 0.5 * U,
            leaf.center().y - 10.0,
            leaf.right() - 0.5 * U,
            leaf.center().y + 10.0,
        )
    };
    assert!(rig.rects().contains(&(field(level), control_fill)));
    assert!(rig.rects().contains(&(field(pan), pan_background)));
    // Pan at the far right: the thin bar along the field's bottom, from its centre (rounded to the half
    // point) to its right end, in the selected-control fill.
    assert!(rig.rects().contains(&(
        r(
            pan.center().x.round() - 0.5,
            pan.center().y + 10.0 - 2.0,
            pan.right() - 0.5 * U,
            pan.center().y + 10.0
        ),
        control_selected
    )));
    // Level at 0: no fill; its value reads "-inf." on the track, in the text colour.
    let value = (rig.texts().into_iter())
        .find(|t| t.0 == "-inf." && level.contains(t.3.center()))
        .unwrap();
    assert_eq!(value.1, text);
}

fn peak(channel: usize, left: f32, right: f32) -> ModuleMeter {
    ModuleMeter {
        key: ModuleKey {
            channel,
            instance_id: 0,
        },
        value: MeterSnapshot {
            peak_left: left,
            peak_right: right,
            ..MeterSnapshot::default()
        },
        analysis: Vec::new(),
    }
}

#[test]
fn the_meter_is_two_vertical_bars_at_the_headers_right_edge_green_below_minus_3_db_gold_above() {
    let mut rig = Rig::new(true);
    rig.meters = vec![peak(2, 1.0, 0.5)];
    rig.frame(vec![]);
    let (normal, hot) = (
        colors().meter_normal.to_color32(),
        colors().meter_hot.to_color32(),
    );
    // Row 4 (the drums) is 256–319: the meter is 50 pt tall, centred, at x 416–426.
    let meter_rect = r(416.0, 262.5, 426.0, 312.5);
    let near = |a: Rect, b: Rect| (a.min - b.min).length() < 0.01 && (a.max - b.max).length() < 0.01;
    let bar = |i: usize, v: f32| {
        let fill = meter(v);
        let green = fill.min(0.783) * 50.0;
        let gold = (fill - 0.783).max(0.0) * 50.0;
        let x = 416.0 + i as f32 * 6.0;
        (
            r(x, meter_rect.bottom() - green, x + 4.0, meter_rect.bottom()),
            r(
                x,
                meter_rect.bottom() - green - gold,
                x + 4.0,
                meter_rect.bottom() - green,
            ),
        )
    };
    let (green0, gold0) = bar(0, 1.0);
    let (green1, _) = bar(1, 0.5);
    let rects = rig.rects();
    let in_meter = |rr: Rect| meter_rect.contains(rr.center());
    let greens: Vec<Rect> = (rects.iter())
        .filter(|&&(rr, f)| f == normal && in_meter(rr))
        .map(|&(rr, _)| rr)
        .collect();
    let golds: Vec<Rect> = (rects.iter())
        .filter(|&&(rr, f)| f == hot && in_meter(rr))
        .map(|&(rr, _)| rr)
        .collect();
    // The left peak (0 dB) fills past -3 dB: a green bar to -3 dB and a gold bar above it. The right peak
    // (-6 dB) stays green.
    assert_eq!(greens.len(), 2, "{greens:?}");
    assert!(greens.iter().any(|&rr| near(rr, green0)), "{greens:?}");
    assert!(greens.iter().any(|&rr| near(rr, green1)), "{greens:?}");
    assert_eq!(golds.len(), 1, "{golds:?}");
    assert!(near(golds[0], gold0), "{golds:?}");
}


#[test]
fn collapsed_meters_are_two_t_wide_bars_at_the_cells_right_edge() {
    let mut rig = Rig::new(false);
    rig.meters = vec![peak(1, 1.0, 1.0), peak(2, 1.0, 0.0)];
    rig.frame(vec![]);
    let module_fill = colors().module_fill.to_color32();
    let bars = |rig: &Rig, i: usize, color: Color32| -> Vec<Rect> {
        let cell = row(i, 1.5 * U);
        (rig.rects().into_iter())
            .filter(|&(rr, f)| f == color && rr.width() == T && cell.contains(rr.center()))
            .map(|p| p.0)
            .collect()
    };
    // The current synth's in `moduleFill` on its filled cell, x = right − 3t and right − 2t, from the bottom − 8t.
    let cell = row(1, 1.5 * U);
    let span = cell.height() - 16.0 * T;
    let top = cell.bottom() - 8.0 * T - span * meter(1.0);
    assert_eq!(
        bars(&rig, 1, module_fill),
        [
            r(48.0 - 3.0 * T, top, 48.0 - 2.0 * T, cell.bottom() - 8.0 * T),
            r(48.0 - 2.0 * T, top, 48.0 - T, cell.bottom() - 8.0 * T)
        ]
    );
    // The drums' in their colour; the silent right one is not drawn.
    assert_eq!(bars(&rig, 4, rig.ink(2)).len(), 1);
    // Expanded, none in the cells.
    rig.expanded = true;
    rig.frame(vec![]);
    assert!(bars(&rig, 1, module_fill).is_empty());
}

#[test]
fn hidden_sub_tracks_show_a_down_triangle_in_the_cell() {
    let mut rig = Rig::new(false);
    assert!(rig.triangles().is_empty());
    rig.song.channels[1].zipped = true;
    rig.frame(vec![]);
    // Rows now: master, synth, drums. The synth is current: `moduleFill`.
    let cell = row(1, 1.5 * U);
    let (cx, b) = (cell.center().x, cell.bottom());
    assert_eq!(
        rig.triangles(),
        [(
            vec![
                pos2(cx - 2.0 * T, b - 4.0 * T),
                pos2(cx + 2.0 * T, b - 4.0 * T),
                pos2(cx, b - 2.0 * T)
            ],
            colors().module_fill.to_color32()
        )]
    );
}

#[test]
fn the_current_sub_track_has_a_menu_fill_triangle_pointing_right() {
    let mut rig = Rig::new(false);
    rig.current = (1, 2);
    rig.frame(vec![]);
    // Row 3 is lane 2 of the synth.
    let cy = row(3, 1.5 * U).center().y;
    assert_eq!(
        rig.triangles(),
        [(
            vec![
                pos2(0.0, cy - 0.4 * U),
                pos2(0.4 * U, cy),
                pos2(0.0, cy + 0.4 * U)
            ],
            colors().menu_fill.to_color32()
        )]
    );
}

#[test]
fn a_module_param_track_shows_a_menu_fill_slider_bound_to_the_param() {
    let mut rig = Rig::new(true);
    let menu_fill = colors().menu_fill.to_color32();
    // Row 2 is the Pan lane (channel scope: no slider), row 3 the module lane.
    let target = module(&rig.song);
    let (pan, module) = (part(RowKind::Sub, 2, SLIDER, HeaderFlags::default()), part(RowKind::Sub, 3, SLIDER, HeaderFlags::default()));
    // Suhina's field: a 20 pt capsule in `menuFill`, no thumb; the Pan lane has no field at all.
    let field = |leaf: Rect| {
        r(
            leaf.left() + 0.5 * U,
            leaf.center().y - 10.0,
            leaf.right() - 0.5 * U,
            leaf.center().y + 10.0,
        )
    };
    assert!(rig.rects().contains(&(field(module), menu_fill)));
    assert!(
        !(rig.rects().into_iter())
            .any(|(rr, _)| rr.height() == 20.0 && pan.contains(rr.center()))
    );
    // No thumb on the module slider either.
    assert!(
        !(rig.circles().into_iter()).any(|c| module.contains(c.0))
    );
    // It shows the live value and sets it.
    let v0 = rig.song.channels[1].param(target).unwrap();
    let len = module.width() - U;
    let from = pos2(module.left() + 0.5 * U + v0 * len, module.center().y);
    let to = from + vec2(0.1 * len, 0.0);
    rig.drag(from, to);
    let v = rig.song.channels[1].param(target).unwrap();
    assert!((v - (v0 + 0.1).min(1.0)).abs() < 1e-3, "{v0} → {v}");
    assert_eq!(rig.changes.last(), Some(&(1, target, v)));
    // A double tap: the param's reset value.
    let spec = crate::app::auto_record::spec(&rig.song.channels[1], target).unwrap();
    let at = pos2(module.left() + 0.5 * U + v * len, module.center().y);
    rig.tap(at);
    rig.tap(at);
    assert_eq!(rig.song.channels[1].param(target), Some(spec.reset));
}

#[test]
fn an_armed_channel_keeps_its_ring_and_dot_in_the_record_colour() {
    let mut rig = Rig::new(false);
    rig.song.add_channel(ChannelKind::AudioRecord);
    rig.song.channels[3].file.record_armed = true;
    rig.multitrack = true;
    rig.frame(vec![]);
    let cell = row(5, 1.5 * U);
    let centre = cell.min + vec2(0.3 * U, 0.3 * U);
    let at = (rig.circles().into_iter())
        .filter(|c| (c.1 - 0.1 * U).abs() < 1e-3 && c.0 == centre)
        .collect::<Vec<_>>();
    // Suhina's arm: the ring (an unfilled circle) and the filled dot, both in the record colour.
    assert_eq!(at.len(), 2, "{at:?}");
    assert!(at.iter().any(|c| c.2 == colors().recording.to_color32()));
    assert!(at.iter().any(|c| c.2 == Color32::TRANSPARENT));
}

#[test]
fn each_header_row_has_a_6_pt_band_of_its_channel_colour_down_its_left_edge() {
    let rig = Rig::new(true);
    // Row 1 is channel 1 (MiniSynth, the current channel): the band at its left edge, a row tall less the gap.
    assert!(rig.rects().contains(&(row(1, 6.0), rig.ink(1))));
}

#[test]
fn a_tremolo_max_tracks_slider_below_min_lowers_min_in_the_song() {
    // Module 46 (Tremolo): Max below Min lowers Min to it, as the effect does with the audio's copy. Row 3's lane
    // automates a Tremolo's Max (p3) instead.
    let mut rig = Rig::new(true);
    let old = module(&rig.song);
    let ch = &mut rig.song.channels[1];
    let id = ch.rack.add(46);
    let tremolo = ch.rack.get_mut(id).unwrap();
    (tremolo.params[3], tremolo.params[4]) = (0.8, 0.5);
    let max = AutomationTarget {
        instance_id: id,
        param: 3,
    };
    let lane = ch.lanes.iter_mut().find(|l| l.target == Some(old)).unwrap();
    lane.target = Some(max);
    rig.frame(vec![]);
    let slider = part(RowKind::Sub, 3, SLIDER, HeaderFlags::default());
    let len = slider.width() - U;
    let from = pos2(slider.left() + 0.5 * U + 0.8 * len, slider.center().y);
    rig.drag(from, from - vec2(0.5 * len, 0.0));
    let params = &rig.song.channels[1].rack.get(id).unwrap().params;
    assert!((params[3] - 0.3).abs() < 1e-3, "{}", params[3]);
    assert_eq!(params[4], params[3], "Min follows Max down");
}
