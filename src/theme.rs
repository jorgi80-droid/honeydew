//! Theme system: colour roles, options, built-in and user themes, derived colours.
//!
//! **Colour type.** [`Rgba`] keeps straight-alpha `f32` channels in `0..=1`, because every colour formula (HSL, the
//! contrast ratio, the `(int)(v*255)` JSON truncation) is defined on floats. Painting code uses `egui::Color32`;
//! convert with [`Rgba::to_color32`].
//!
//! **Defaults.** Built-in themes and user JSON themes are both parsed into a `RawTheme` (every key optional) and
//! turned into a [`Theme`] by `RawTheme::resolve`, the only place defaults are applied.

use eframe::egui::Color32;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Fixed (not themeable) record colour, `#E5484D`: Suhina's `--recording`, the arm and record red.
/// The theme role [`ThemeColors::recording`] carries the same value so themed surfaces can read it
/// from the theme; this const stays for the places that need the red whatever the theme is.
pub const RECORD_COLOR: Rgba = Rgba::hex(0xE5484D);
/// Alpha of disabled items and controls: shown in place, dimmed and inert.
pub const DISABLED_ALPHA: f32 = 0.3;
/// Fixed fully transparent colour, `#00000000`.
pub const TRANSPARENT: Rgba = Rgba {
    r: 0.0,
    g: 0.0,
    b: 0.0,
    a: 0.0,
};

/// Straight-alpha colour with float channels in `0..=1`. In JSON it is a `RRGGBB` string (alpha is dropped).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rgba {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Rgba {
    pub const fn rgb(r: f32, g: f32, b: f32) -> Self {
        Self { r, g, b, a: 1.0 }
    }

    /// Opaque colour from `0xRRGGBB`.
    pub const fn hex(rgb: u32) -> Self {
        Self::rgb(
            ((rgb >> 16) & 0xFF) as f32 / 255.0,
            ((rgb >> 8) & 0xFF) as f32 / 255.0,
            (rgb & 0xFF) as f32 / 255.0,
        )
    }

    /// Parses `RRGGBB`, with an optional leading `#`, in either case. Anything else (length, alpha) is `None`.
    pub fn from_hex_str(s: &str) -> Option<Self> {
        let digits = s.strip_prefix('#').unwrap_or(s);
        if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        u32::from_str_radix(digits, 16).ok().map(Self::hex)
    }

    /// Uppercase `RRGGBB`; each channel is `(int)(v*255)`, truncated as theme files store it.
    pub fn to_hex(self) -> String {
        let ch = |v: f32| (v * 255.0) as u8;
        format!("{:02X}{:02X}{:02X}", ch(self.r), ch(self.g), ch(self.b))
    }

    /// For painting with egui (channels are rounded to the nearest 1/255).
    pub fn to_color32(self) -> Color32 {
        let ch = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        Color32::from_rgba_unmultiplied(ch(self.r), ch(self.g), ch(self.b), ch(self.a))
    }

    /// `self` moved `t` of the way toward `other`, opaque.
    pub fn mix(self, other: Rgba, t: f32) -> Rgba {
        let ch = |x: f32, y: f32| x + (y - x) * t;
        Rgba::rgb(ch(self.r, other.r), ch(self.g, other.g), ch(self.b, other.b))
    }

    /// Relative luminance, 0 … 1 (WCAG 2, sRGB).
    pub fn luminance(self) -> f32 {
        let linear = |v: f32| {
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(self.r) + 0.7152 * linear(self.g) + 0.0722 * linear(self.b)
    }

    /// Contrast ratio against `other`, 1 … 21 (WCAG 2's relative luminance).
    pub fn contrast_ratio(self, other: Rgba) -> f32 {
        let (a, b) = (self.luminance(), other.luminance());
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }
}

impl Serialize for Rgba {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_hex())
    }
}

impl<'de> Deserialize<'de> for Rgba {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        Self::from_hex_str(&s)
            .ok_or_else(|| serde::de::Error::custom(format!("invalid colour {s:?}")))
    }
}

/// The 37 colour roles of a theme: the 11 original roles, then the 26 Suhina sheet tokens
/// (`suhina-ui/crates/theme-package/src/core.css`) the redesign's first step left unmapped. A token's
/// name here is its token with the dots dropped (`control.activeBackground` → `control_active`); the
/// browser's four text tokens are the text roles again, so they have no role of their own.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ThemeColors {
    pub background: Rgba,
    pub control_fill: Rgba,
    pub module_fill: Rgba,
    pub menu_fill: Rgba,
    pub text: Rgba,
    /// Text and icons on an `accent` fill.
    pub text_on_accent: Rgba,
    pub accent: Rgba,
    pub white_key: Rgba,
    pub black_key: Rgba,
    pub white_key_disabled: Rgba,
    pub black_key_disabled: Rgba,
    /// `panel.hoverBackground`: a panel or row under the pointer.
    pub panel_hover: Rgba,
    /// `control.activeBackground`: a pressed or chosen control.
    pub control_active: Rgba,
    /// `control.playingBackground`: a clip or scene that is playing.
    pub control_playing: Rgba,
    /// `control.selectedBackground`: a chosen option, a lit toggle, the fill of a volume/pan field.
    pub control_selected: Rgba,
    /// `border`: the hairline between regions and rows.
    pub border: Rgba,
    /// `border.strong`: a Launcher column, a track line.
    pub border_strong: Rgba,
    /// `grid.major`: a bar line, a lane separator.
    pub grid_major: Rgba,
    /// `grid.minor`: a subdivision between bar lines.
    pub grid_minor: Rgba,
    /// `track.headerSelectedBackground`: a selected track's header.
    pub header_selected: Rgba,
    /// `track.mutedBackground`: the body of a muted track.
    pub track_muted: Rgba,
    /// `text.secondary`: labels and notes.
    pub text_secondary: Rgba,
    /// `text.hint`: inactive text, hints, section titles.
    pub text_hint: Rgba,
    /// `text.value`: clip names and values in fields.
    pub text_value: Rgba,
    /// `text.playing`: the name of a clip that is playing.
    pub text_playing: Rgba,
    /// `text.onColorLight`: light ink for text on a colour.
    pub text_on_color_light: Rgba,
    /// `text.onColorDark`: dark ink for text on a colour.
    pub text_on_color_dark: Rgba,
    /// `automation.pin`: an automation lane's pin.
    pub automation_pin: Rgba,
    /// `selection`: the outline of a selected device (gold, not the accent).
    pub selection: Rgba,
    /// `selection.background`: a selected header or clip, the lane tint.
    pub selection_background: Rgba,
    /// `recording`: recording and errors.
    pub recording: Rgba,
    /// `recording.background`: behind an arm button and a recording clip.
    pub recording_background: Rgba,
    /// `meter.normal`: a meter below its peak.
    pub meter_normal: Rgba,
    /// `meter.hot`: a meter near its peak.
    pub meter_hot: Rgba,
    /// `slot.empty`: the mark in an empty clip slot.
    pub slot_empty: Rgba,
    /// `pan.background`: behind a track header's pan field.
    pub pan_background: Rgba,
    /// `pan.center`: the centre mark of a pan field.
    pub pan_center: Rgba,
}

impl ThemeColors {
    /// A dark theme: `background`'s brightest channel is no brighter than `text`'s. Paper is the one light built-in
    /// theme.
    pub fn is_dark(&self) -> bool {
        let max = |c: Rgba| c.r.max(c.g).max(c.b);
        max(self.background) <= max(self.text)
    }

    /// Default candidates for [`Self::best_contrasting`]: background, controlFill, moduleFill, menuFill, text.
    pub fn contrast_candidates(&self) -> [Rgba; 5] {
        [
            self.background,
            self.control_fill,
            self.module_fill,
            self.menu_fill,
            self.text,
        ]
    }

    /// The candidate with the largest lightness contrast ratio against `color`; ties keep the earlier candidate.
    /// An empty list gives `background`.
    pub fn best_contrasting(&self, color: Rgba, candidates: &[Rgba]) -> Rgba {
        let lightness = |c: Rgba| (c.r.max(c.g).max(c.b) + c.r.min(c.g).min(c.b)) / 2.0 + 0.01;
        let ratio = |c: Rgba| {
            let (l1, l2) = (lightness(color), lightness(c));
            l1.max(l2) / l1.min(l2)
        };
        let mut best: Option<(Rgba, f32)> = None;
        for &c in candidates {
            let r = ratio(c);
            if best.is_none_or(|(_, best_ratio)| r > best_ratio) {
                best = Some((c, r));
            }
        }
        best.map_or(self.background, |(c, _)| c)
    }

    /// Text drawn on `fill`: the light or the dark ink for text on a colour, whichever stands out more
    /// from it, so a name stays readable on any track colour of any theme — Suhina's `text_on`
    /// (`suhina-ui/crates/ui/src/kit/theme.rs`): the inks are the `text.onColorLight` and
    /// `text.onColorDark` roles. If neither reaches 4.5:1 on the fill, black or white, whichever reads
    /// better. The track's stored RGB is never changed for contrast.
    pub fn text_on(&self, fill: Rgba) -> Rgba {
        let (light, dark) = (self.text_on_color_light, self.text_on_color_dark);
        // Like Suhina's `text_contrast`: a translucent ink is first blended over the fill, so faint
        // text counts as faint.
        let contrast = |ink: Rgba| {
            let blend = |t: f32, f: f32| t * ink.a + f * (1.0 - ink.a);
            Rgba::rgb(blend(ink.r, fill.r), blend(ink.g, fill.g), blend(ink.b, fill.b))
                .contrast_ratio(fill)
        };
        let chosen = if contrast(light) >= contrast(dark) {
            light
        } else {
            dark
        };
        if contrast(chosen) >= 4.5 {
            chosen
        } else if Rgba::rgb(1.0, 1.0, 1.0).contrast_ratio(fill)
            >= Rgba::rgb(0.0, 0.0, 0.0).contrast_ratio(fill)
        {
            Rgba::rgb(1.0, 1.0, 1.0)
        } else {
            Rgba::rgb(0.0, 0.0, 0.0)
        }
    }

    /// egui's stock-widget visuals in the redesign's shape — Suhina's `shaped`
    /// (`suhina-ui/crates/ui/src/kit/theme.rs`): square corners, no shadows, no widget outline or
    /// expansion at rest, a transparent text-field background, and the fills taken from these colours.
    /// Honeydew paints most of its UI itself; this covers the stock widgets it does use (text fields,
    /// menus, scroll areas, combo boxes). Set once at startup from the default theme (see `setup_context`
    /// in `app.rs`); the app's own painting follows the live theme every frame regardless.
    pub fn shaped_visuals(&self) -> eframe::egui::Visuals {
        use eframe::egui::{CornerRadius, Stroke, Visuals};
        let mut visuals = if self.is_dark() {
            Visuals::dark()
        } else {
            Visuals::light()
        };
        visuals.text_edit_bg_color = Some(Color32::TRANSPARENT);
        visuals.window_corner_radius = CornerRadius::ZERO;
        visuals.menu_corner_radius = CornerRadius::ZERO;
        visuals.window_shadow = eframe::egui::epaint::Shadow::NONE;
        visuals.popup_shadow = eframe::egui::epaint::Shadow::NONE;
        // Suhina's `sheet_visuals` (`kit/theme.rs`): the panels and windows are the panel background
        // (`widget[kind="window"]`), the fields the window background, the selection the checked widget's
        // background with a hairline accent stroke, the window's edge the border, and each state's ink its
        // own text role (static: secondary, rest: value, hovered/pressed: primary). The static widget
        // keeps the sheet's hairline border; the rest have none.
        visuals.panel_fill = self.module_fill.to_color32();
        visuals.window_fill = self.module_fill.to_color32();
        visuals.faint_bg_color = self.module_fill.to_color32();
        visuals.extreme_bg_color = self.background.to_color32();
        visuals.window_stroke = Stroke::new(1.0, self.border.to_color32());
        visuals.selection.bg_fill = self.control_active.to_color32();
        visuals.selection.stroke = Stroke::new(1.0, self.accent.to_color32());
        for (widget, fill, ink, outline) in [
            (
                &mut visuals.widgets.noninteractive,
                self.module_fill,
                self.text_secondary,
                Stroke::new(1.0, self.border.to_color32()),
            ),
            (
                &mut visuals.widgets.inactive,
                self.control_fill,
                self.text_value,
                Stroke::NONE,
            ),
            (
                &mut visuals.widgets.hovered,
                self.menu_fill,
                self.text,
                Stroke::NONE,
            ),
            (
                &mut visuals.widgets.active,
                self.control_active,
                self.text,
                Stroke::NONE,
            ),
            (
                &mut visuals.widgets.open,
                self.control_active,
                self.text,
                Stroke::NONE,
            ),
        ] {
            widget.bg_fill = fill.to_color32();
            widget.weak_bg_fill = fill.to_color32();
            widget.fg_stroke = Stroke::new(1.0, ink.to_color32());
            widget.corner_radius = CornerRadius::ZERO;
            widget.bg_stroke = outline;
            widget.expansion = 0.0;
        }
        visuals
    }
}

/// The least `playlistTrackNoteBrightness` a theme loads with: the muted-clip tint divides by it on a theme with a
/// dark text colour, so 0 (or less) would blow up.
pub const MIN_NOTE_BRIGHTNESS: f32 = 0.01;

/// The 4 float options of a theme.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ThemeOptions {
    pub accent_saturation: f32,
    pub accent_lightness: f32,
    pub playlist_track_note_brightness: f32,
    pub playlist_track_background_transparency: f32,
}

/// A fully resolved theme.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Theme {
    pub id: u32,
    pub name: String,
    pub colors: ThemeColors,
    pub options: ThemeOptions,
}

impl Theme {
    /// Theme file contents.
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("a theme always serializes")
    }

    /// Parses a theme file; missing colours and options fall back to the defaults.
    pub fn from_json(json: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str::<RawTheme>(json).map(RawTheme::resolve)
    }
}

/// Theme as authored (built-in table or JSON file): every key may be missing.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct RawColors {
    background: Option<Rgba>,
    control_fill: Option<Rgba>,
    module_fill: Option<Rgba>,
    menu_fill: Option<Rgba>,
    text: Option<Rgba>,
    text_on_accent: Option<Rgba>,
    accent: Option<Rgba>,
    white_key: Option<Rgba>,
    black_key: Option<Rgba>,
    white_key_disabled: Option<Rgba>,
    black_key_disabled: Option<Rgba>,
    panel_hover: Option<Rgba>,
    control_active: Option<Rgba>,
    control_playing: Option<Rgba>,
    control_selected: Option<Rgba>,
    border: Option<Rgba>,
    border_strong: Option<Rgba>,
    grid_major: Option<Rgba>,
    grid_minor: Option<Rgba>,
    header_selected: Option<Rgba>,
    track_muted: Option<Rgba>,
    text_secondary: Option<Rgba>,
    text_hint: Option<Rgba>,
    text_value: Option<Rgba>,
    text_playing: Option<Rgba>,
    text_on_color_light: Option<Rgba>,
    text_on_color_dark: Option<Rgba>,
    automation_pin: Option<Rgba>,
    selection: Option<Rgba>,
    selection_background: Option<Rgba>,
    recording: Option<Rgba>,
    recording_background: Option<Rgba>,
    meter_normal: Option<Rgba>,
    meter_hot: Option<Rgba>,
    slot_empty: Option<Rgba>,
    pan_background: Option<Rgba>,
    pan_center: Option<Rgba>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct RawOptions {
    accent_saturation: Option<f32>,
    accent_lightness: Option<f32>,
    playlist_track_note_brightness: Option<f32>,
    playlist_track_background_transparency: Option<f32>,
}

/// A file may leave out anything: the id and name too (an imported file is named after itself, [`import`]).
#[derive(Clone, Debug, Deserialize)]
struct RawTheme {
    #[serde(default)]
    id: u32,
    #[serde(default)]
    name: String,
    colors: Option<RawColors>,
    options: Option<RawOptions>,
}

impl RawTheme {
    /// Applies the defaults table.
    fn resolve(self) -> Theme {
        let (c, o) = (
            self.colors.unwrap_or_default(),
            self.options.unwrap_or_default(),
        );
        let text = c.text.unwrap_or(Rgba::hex(0xC7CEDA));
        let background = c.background.unwrap_or(Rgba::hex(0x21272B));
        let control_fill = c.control_fill.unwrap_or(Rgba::hex(0x31373B));
        let module_fill = c.module_fill.unwrap_or(Rgba::hex(0x394046));
        let menu_fill = c.menu_fill.unwrap_or(Rgba::hex(0x434C51));
        let accent = c.accent.unwrap_or(text);
        // The sheet's derived roles, from Suhina's formulas (`suhina-studio/theme.css`, `color-mix`):
        // a surface lightened toward the ink (panel-hover 7%, border 9%, strong 20%, active 22%),
        // a ground lightened toward the ink (grid-major 9%, minor 5%), an ink darkened toward the
        // surface (secondary 25%, hint 48%, value 8%), a surface tinted (playing 40%, header-selected
        // 22%), an ink lightened toward the ground (selected 12%), an accent lightened toward white
        // (selection-background 60%), a surface warmed toward recording (22%). Honeydew mixes in sRGB,
        // Suhina in oklab, so a derived value is the same percentage but not the oklab-exact colour;
        // theme 9 sets the exact sheet values in `builtin_themes`.
        let border_strong = c
            .border_strong
            .unwrap_or_else(|| module_fill.mix(text, 0.20));
        let selection = c.selection.unwrap_or(accent);
        let recording = c.recording.unwrap_or(RECORD_COLOR);
        Theme {
            id: self.id,
            name: self.name,
            colors: ThemeColors {
                background,
                control_fill,
                module_fill,
                menu_fill,
                text,
                // A fixed default, not the theme's background: no built-in theme sets it.
                text_on_accent: c.text_on_accent.unwrap_or(Rgba::hex(0x21272B)),
                accent,
                white_key: c.white_key.unwrap_or(Rgba::hex(0xC7CEDA)),
                black_key: c.black_key.unwrap_or(Rgba::hex(0x21272B)),
                white_key_disabled: c.white_key_disabled.unwrap_or(Rgba::hex(0x9FA6B0)),
                black_key_disabled: c.black_key_disabled.unwrap_or(Rgba::hex(0x717981)),
                panel_hover: c
                    .panel_hover
                    .unwrap_or_else(|| module_fill.mix(text, 0.07)),
                control_active: c
                    .control_active
                    .unwrap_or_else(|| module_fill.mix(text, 0.22)),
                control_playing: c
                    .control_playing
                    .unwrap_or_else(|| module_fill.mix(accent, 0.40)),
                control_selected: c
                    .control_selected
                    .unwrap_or_else(|| text.mix(background, 0.12)),
                border: c.border.unwrap_or_else(|| module_fill.mix(text, 0.09)),
                border_strong,
                grid_major: c
                    .grid_major
                    .unwrap_or_else(|| background.mix(text, 0.09)),
                grid_minor: c
                    .grid_minor
                    .unwrap_or_else(|| background.mix(text, 0.05)),
                header_selected: c
                    .header_selected
                    .unwrap_or_else(|| module_fill.mix(accent, 0.22)),
                track_muted: c
                    .track_muted
                    .unwrap_or_else(|| background.mix(text, 0.02)),
                text_secondary: c
                    .text_secondary
                    .unwrap_or_else(|| text.mix(module_fill, 0.25)),
                text_hint: c
                    .text_hint
                    .unwrap_or_else(|| text.mix(module_fill, 0.48)),
                text_value: c
                    .text_value
                    .unwrap_or_else(|| text.mix(module_fill, 0.08)),
                text_playing: c.text_playing.unwrap_or(Rgba::hex(0xFFFFFF)),
                text_on_color_light: c.text_on_color_light.unwrap_or(text),
                text_on_color_dark: c.text_on_color_dark.unwrap_or(background),
                automation_pin: c.automation_pin.unwrap_or(accent),
                selection,
                selection_background: c
                    .selection_background
                    .unwrap_or_else(|| accent.mix(Rgba::hex(0xFFFFFF), 0.60)),
                recording,
                recording_background: c
                    .recording_background
                    .unwrap_or_else(|| module_fill.mix(recording, 0.22)),
                meter_normal: c.meter_normal.unwrap_or(Rgba::hex(0x8BC48A)),
                meter_hot: c.meter_hot.unwrap_or(selection),
                slot_empty: c.slot_empty.unwrap_or(border_strong),
                pan_background: c
                    .pan_background
                    .unwrap_or_else(|| background.mix(module_fill, 0.25)),
                pan_center: c
                    .pan_center
                    .unwrap_or_else(|| text.mix(background, 0.50)),
            },
            options: ThemeOptions {
                accent_saturation: o.accent_saturation.unwrap_or(0.9),
                accent_lightness: o.accent_lightness.unwrap_or(0.63),
                playlist_track_note_brightness: o
                    .playlist_track_note_brightness
                    .unwrap_or(0.65)
                    .max(MIN_NOTE_BRIGHTNESS),
                playlist_track_background_transparency: o
                    .playlist_track_background_transparency
                    .unwrap_or(1.0),
            },
        }
    }
}

/// The 10 built-in themes, in ID order 0..=9.
pub fn builtin_themes() -> Vec<Theme> {
    // [background, controlFill, moduleFill, menuFill, text, accent]
    type Main = [u32; 6];
    // [whiteKey, blackKey, whiteKeyDisabled, blackKeyDisabled]
    type Keys = [u32; 4];
    // [accentSaturation, accentLightness, playlistTrackNoteBrightness, playlistTrackBackgroundTransparency]
    type Options = [f32; 4];

    let row = |id: u32, name: &str, main: Main, keys: Option<Keys>, options: Option<Options>| {
        let c = |hex: u32| Some(Rgba::hex(hex));
        let key = |i: usize| keys.and_then(|k| c(k[i]));
        let opt = |i: usize| options.map(|o| o[i]);
        RawTheme {
            id,
            name: name.to_owned(),
            colors: Some(RawColors {
                background: c(main[0]),
                control_fill: c(main[1]),
                module_fill: c(main[2]),
                menu_fill: c(main[3]),
                text: c(main[4]),
                text_on_accent: None,
                accent: c(main[5]),
                white_key: key(0),
                black_key: key(1),
                white_key_disabled: key(2),
                black_key_disabled: key(3),
                // The derived roles: a built-in row sets none of them; `resolve` derives them from
                // the six main colours, and theme 9 gets the exact sheet values after the table.
                panel_hover: None,
                control_active: None,
                control_playing: None,
                control_selected: None,
                border: None,
                border_strong: None,
                grid_major: None,
                grid_minor: None,
                header_selected: None,
                track_muted: None,
                text_secondary: None,
                text_hint: None,
                text_value: None,
                text_playing: None,
                text_on_color_light: None,
                text_on_color_dark: None,
                automation_pin: None,
                selection: None,
                selection_background: None,
                recording: None,
                recording_background: None,
                meter_normal: None,
                meter_hot: None,
                slot_empty: None,
                pan_background: None,
                pan_center: None,
            }),
            options: Some(RawOptions {
                accent_saturation: opt(0),
                accent_lightness: opt(1),
                playlist_track_note_brightness: opt(2),
                playlist_track_background_transparency: opt(3),
            }),
        }
    };
    const ACCENT: u32 = 0xFB8B3F;
    let clay_keys = Some([0xC5CAD7, 0x211D20, 0x9A98A4, 0x807981]);
    let clay_options = Some([0.90, 0.63, 1.00, 0.153]);

    let mut themes: Vec<Theme> = [
        row(
            0,
            "Classic Gray",
            [0x21272B, 0x31373B, 0x394046, 0x434C51, 0xC7CEDA, ACCENT],
            None,
            None,
        ),
        row(
            1,
            "Deep Purple",
            [0x0C0C16, 0x17182D, 0x1D2033, 0x23283C, 0xFFFFFF, ACCENT],
            Some([0xFFFFFF, 0x000000, 0xBFBFBF, 0x404040]),
            Some([0.80, 0.55, 0.90, 0.15]),
        ),
        // Theme 2 has a neutral name of our own.
        row(
            2,
            "Slate",
            [0x1D2930, 0x233038, 0x34444E, 0x43525B, 0xD3D8DC, ACCENT],
            None,
            None,
        ),
        row(
            3,
            "Paper",
            [0x838383, 0xD4D4D4, 0xECEBE9, 0xF5F5F4, 0x584C46, ACCENT],
            Some([0xFFFFFF, 0x76665D, 0xE0E0E0, 0xCFC8C3]),
            Some([0.7961, 0.347, 0.60, 0.7453]),
        ),
        row(
            4,
            "Clay",
            [0x1C1B1C, 0x2B292B, 0x3D3637, 0x3D3637, 0xACA6A6, ACCENT],
            clay_keys,
            clay_options,
        ),
        row(
            5,
            "Ground",
            [0x131112, 0x1B191B, 0x262223, 0x262223, 0xACA6A6, ACCENT],
            clay_keys,
            clay_options,
        ),
        row(
            6,
            "Mint",
            [0x101413, 0x1A211F, 0x1D2727, 0x1D2727, 0xABDDD2, ACCENT],
            Some([0xD5E8DF, 0x192020, 0xADC2B8, 0x829998]),
            Some([0.90, 0.63, 1.00, 0.2007]),
        ),
        row(
            7,
            "High Contrast A",
            [0x090911, 0x17182D, 0x1D2033, 0x303753, 0xFFE577, ACCENT],
            Some([0xFFFFFF, 0x000000, 0xB6B6B6, 0x959595]),
            Some([1.00, 0.7852, 0.90, 0.15]),
        ),
        row(
            8,
            "High Contrast B",
            [0x111111, 0x222222, 0x1E1E1E, 0x5E5E5E, 0xFFFFFF, ACCENT],
            Some([0xFFFFFF, 0x000000, 0xCCCCCC, 0x7C7C7C]),
            Some([1.00, 0.6439, 1.00, 0.1303]),
        ),
        // Suhina Studio (the redesign's design source, `suhina-ui/`): warm graphite in four lightness steps,
        // iris accent in place of the orange. Token mapping: background = --window-background, controlFill =
        // --control-background, moduleFill = --panel-background, menuFill = --control-hoverBackground, text =
        // --text-primary, accent = --accent; the keys are the text/window pair, the disabled keys --text-hint
        // and --border-strong. The options keep channel colours at Suhina's muted saturation and lightness,
        // with full-strength playlist notes (Suhina draws clip marks in the full track colour).
        row(
            9,
            "Suhina Studio",
            [0x1D1C1A, 0x343330, 0x252421, 0x3F3D3A, 0xECE8E1, 0xA6A3FF],
            Some([0xECE8E1, 0x1D1C1A, 0x85837E, 0x484642]),
            Some([0.50, 0.60, 1.00, 0.15]),
        ),
    ]
    .into_iter()
    .map(RawTheme::resolve)
    .collect();
    // Suhina's `--text-inverse`: the ink on the iris accent (the row leaves `text_on_accent` unset,
    // which would resolve to the dark-slate default).
    themes[9].colors.text_on_accent = Rgba::hex(0x1D1C1A);
    // The exact sheet values (`suhina-ui/crates/theme-package/src/core.css`): the derived roles above
    // mix in sRGB, Suhina's sheet in oklab, so theme 9 sets them outright instead of trusting the
    // derivation.
    let c = &mut themes[9].colors;
    c.panel_hover = Rgba::hex(0x31302C);
    c.control_active = Rgba::hex(0x4B4A46);
    c.control_playing = Rgba::hex(0x545472);
    c.control_selected = Rgba::hex(0xD0CCC6);
    c.border = Rgba::hex(0x343330);
    c.border_strong = Rgba::hex(0x484642);
    c.grid_major = Rgba::hex(0x2C2B29);
    c.grid_minor = Rgba::hex(0x252422);
    c.header_selected = Rgba::hex(0x3E3E4C);
    c.track_muted = Rgba::hex(0x21201D);
    c.text_secondary = Rgba::hex(0xB5B2AC);
    c.text_hint = Rgba::hex(0x85837E);
    c.text_value = Rgba::hex(0xDAD6D0);
    c.text_playing = Rgba::hex(0xFFFFFF);
    c.text_on_color_light = Rgba::hex(0xECE8E1);
    c.text_on_color_dark = Rgba::hex(0x1D1C1A);
    c.automation_pin = Rgba::hex(0xA6A3FF);
    c.selection = Rgba::hex(0xE3C86A);
    c.selection_background = Rgba::hex(0xDBDAFF);
    c.recording = Rgba::hex(0xE5484D);
    c.recording_background = Rgba::hex(0x4D2F2B);
    c.meter_normal = Rgba::hex(0x8BC48A);
    c.meter_hot = Rgba::hex(0xE3C86A);
    c.slot_empty = Rgba::hex(0x484642);
    c.pan_background = Rgba::hex(0x1F1E1C);
    c.pan_center = Rgba::hex(0x817F7A);
    themes
}

/// The user folder's folder of theme files, each `<name>.json` in the theme JSON: the theme creator's `Save` writes
/// there, and the `Theme:` list shows them after the built-ins.
pub const THEMES_FOLDER: &str = "My Themes";
/// The id a user theme is saved with, the first after the built-ins.
pub const USER_THEME_ID: u32 = 10;

/// The theme in the file `bytes` (`Load themes`, `Import`): what it leaves out falls back to the defaults, and a file
/// without a name takes `stem`, its own. Not JSON, a colour that is no `RRGGBB`, or no colours or options at all, is
/// an error that says so.
pub fn import(stem: &str, bytes: &[u8]) -> Result<Theme, String> {
    let raw: RawTheme = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
    if raw.colors.is_none() && raw.options.is_none() {
        return Err("The file has no theme colours.".into());
    }
    let mut theme = raw.resolve();
    if theme.name.trim().is_empty() {
        stem.clone_into(&mut theme.name);
    }
    Ok(theme)
}

/// Theme by ID; an unknown ID gives theme 0 (Classic Gray).
pub fn theme_by_id(id: u32) -> Theme {
    let mut themes = builtin_themes();
    let index = themes.iter().position(|t| t.id == id).unwrap_or(0);
    themes.swap_remove(index)
}

/// Standard HSL to RGB with `h` in `[0,1)`, using rounded constants; outputs clamped to `[0,1]`.
pub fn hsl_to_rgb(h: f32, s: f32, l: f32) -> (f32, f32, f32) {
    if s == 0.0 {
        return (l, l, l);
    }
    let q = if l < 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let p = 2.0 * l - q;
    let channel = |mut t: f32| {
        if t < 0.0 {
            t += 1.0;
        }
        if t > 1.0 {
            t -= 1.0;
        }
        let v = if t < 0.16667 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 0.66667 {
            p + (q - p) * (0.66667 - t) * 6.0
        } else {
            p
        };
        v.clamp(0.0, 1.0)
    };
    (channel(h + 0.33333), channel(h), channel(h - 0.33333))
}

/// Colour of a channel with hue value `h` (clamped to `[0,1]`) under `theme`.
pub fn channel_color(h: f32, theme: &Theme) -> Rgba {
    let hue = (0.83 + 0.73 * h.clamp(0.0, 1.0)).rem_euclid(1.0);
    let (r, g, b) = hsl_to_rgb(
        hue,
        theme.options.accent_saturation,
        theme.options.accent_lightness,
    );
    Rgba::rgb(r, g, b)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f32, b: f32, tol: f32) -> bool {
        (a - b).abs() <= tol
    }

    fn assert_color_near(c: Rgba, hex: u32, tol: f32) {
        let want = Rgba::hex(hex);
        assert!(
            near(c.r, want.r, tol) && near(c.g, want.g, tol) && near(c.b, want.b, tol),
            "{} is not within {tol} of {hex:06X}",
            c.to_hex()
        );
    }

    #[test]
    fn classic_gray_resolves_with_defaults() {
        let c = theme_by_id(0).colors;
        assert_eq!(c.background.to_hex(), "21272B");
        assert_eq!(c.text.to_hex(), "C7CEDA");
        assert_eq!(c.accent.to_hex(), "FB8B3F");
        assert_eq!(c.white_key.to_hex(), "C7CEDA");
        assert_eq!(c.black_key_disabled.to_hex(), "717981");
    }

    #[test]
    fn paper_options() {
        let o = theme_by_id(3).options;
        assert!(near(o.accent_saturation, 0.7961, 1e-4));
        assert!(near(o.playlist_track_background_transparency, 0.7453, 1e-4));
    }

    #[test]
    fn builtins_are_numbered_in_order_and_unknown_id_is_classic_gray() {
        let themes = builtin_themes();
        assert_eq!(themes.len(), 10);
        assert!(themes.iter().enumerate().all(|(i, t)| t.id == i as u32));
        assert_eq!(themes[7].name, "High Contrast A");
        assert_eq!(themes[9].name, "Suhina Studio");
        assert_eq!(theme_by_id(10).id, 0);
        assert_eq!(theme_by_id(u32::MAX).name, "Classic Gray");
        // A theme that sets its own keys and options: Deep Purple.
        let deep = &themes[1];
        assert_eq!(deep.colors.black_key.to_hex(), "000000");
        assert_eq!(deep.colors.white_key_disabled.to_hex(), "BFBFBF");
        assert!(near(deep.options.accent_lightness, 0.55, 1e-6));
        assert!(near(
            deep.options.playlist_track_note_brightness,
            0.90,
            1e-6
        ));
    }

    #[test]
    fn missing_keys_resolve_to_the_defaults_table() {
        let t = Theme::from_json(r#"{"id": 9, "name": "x"}"#).unwrap();
        let hex: Vec<String> = [
            t.colors.background,
            t.colors.control_fill,
            t.colors.module_fill,
            t.colors.menu_fill,
            t.colors.text,
            t.colors.accent,
            t.colors.white_key,
            t.colors.black_key,
            t.colors.white_key_disabled,
            t.colors.black_key_disabled,
        ]
        .map(Rgba::to_hex)
        .into();
        assert_eq!(
            hex.join(" "),
            "21272B 31373B 394046 434C51 C7CEDA C7CEDA C7CEDA 21272B 9FA6B0 717981"
        );
        let o = t.options;
        assert_eq!(
            [
                o.accent_saturation,
                o.accent_lightness,
                o.playlist_track_note_brightness,
                o.playlist_track_background_transparency
            ],
            [0.9, 0.63, 0.65, 1.0]
        );
    }

    #[test]
    fn the_note_brightness_never_loads_as_zero() {
        // The muted-clip tint divides by it on a theme with a dark text colour.
        let load = |v: &str| {
            let json = format!(
                r#"{{"id": 9, "name": "x", "options": {{"playlistTrackNoteBrightness": {v}}}}}"#
            );
            Theme::from_json(&json)
                .unwrap()
                .options
                .playlist_track_note_brightness
        };
        assert_eq!(load("0"), MIN_NOTE_BRIGHTNESS);
        assert_eq!(load("-0.5"), MIN_NOTE_BRIGHTNESS);
        assert!(load("0") > 0.0);
        assert_eq!(load("0.4"), 0.4);
    }

    #[test]
    fn a_partial_theme_file_imports_over_the_defaults() {
        // No id and no name, one colour (`#` and lower case tolerated) and one option.
        let json = br##"{"colors": {"accent": "#00ff80"}, "options": {"accentLightness": 0.4}}"##;
        let t = import("Sunset", json).unwrap();
        assert_eq!(t.name, "Sunset");
        assert_eq!(t.colors.accent.to_hex(), "00FF80");
        assert_eq!(t.colors.background.to_hex(), "21272B");
        assert_eq!(t.colors.black_key.to_hex(), "21272B");
        assert_eq!(t.options.accent_lightness, 0.4);
        assert_eq!(t.options.accent_saturation, 0.9);
        let named = import("x", br#"{"name": "Dusk", "colors": {}}"#).unwrap();
        assert_eq!(named.name, "Dusk");
        // Not JSON, a colour that is no hex, and a file with nothing of a theme in it.
        for bad in [
            &b"not json"[..],
            br#"{"colors": {"accent": "orange"}}"#,
            br#"{"id": 9, "name": "x"}"#,
        ] {
            assert!(
                import("x", bad).is_err(),
                "{}",
                String::from_utf8_lossy(bad)
            );
        }
    }

    #[test]
    fn accent_defaults_to_the_themes_own_text() {
        let t =
            Theme::from_json(r#"{"id": 9, "name": "x", "colors": {"text": "112233"}}"#).unwrap();
        assert_eq!(t.colors.accent.to_hex(), "112233");
        assert_eq!(t.colors.background.to_hex(), "21272B");
    }

    #[test]
    fn hsl_to_rgb_primaries_and_gray() {
        let (r, g, b) = hsl_to_rgb(0.0, 1.0, 0.5);
        assert!(near(r, 1.0, 1e-3) && near(g, 0.0, 1e-3) && near(b, 0.0, 1e-3));
        for h in [0.0, 0.3, 0.77] {
            assert_eq!(hsl_to_rgb(h, 0.0, 0.4), (0.4, 0.4, 0.4));
        }
    }

    #[test]
    fn channel_color_cyan() {
        let c = channel_color(0.9178, &theme_by_id(0));
        assert_color_near(c, 0x4CF5F5, 3.0 / 255.0);
        assert_eq!(c.a, 1.0);
        // h is clamped: 5.0 behaves like 1.0.
        assert_eq!(
            channel_color(5.0, &theme_by_id(0)),
            channel_color(1.0, &theme_by_id(0))
        );
    }

    #[test]
    fn best_contrasting_picks_the_highest_ratio() {
        let c = theme_by_id(0).colors;
        let list = c.contrast_candidates();
        assert_eq!(c.best_contrasting(Rgba::hex(0xF8F8F8), &list), c.background);
        assert_eq!(c.best_contrasting(Rgba::hex(0x101010), &list), c.text);
        assert_eq!(c.best_contrasting(Rgba::hex(0xF8F8F8), &[]), c.background);
        // Equal lightness ties: the earlier candidate wins, whatever the order.
        let (a, b) = (Rgba::rgb(0.25, 0.25, 0.25), Rgba::rgb(0.5, 0.0, 0.0));
        assert_eq!(c.best_contrasting(Rgba::hex(0xFFFFFF), &[a, b]), a);
        assert_eq!(c.best_contrasting(Rgba::hex(0xFFFFFF), &[b, a]), b);
    }

    /// All 37 colour roles, in struct order.
    fn all_colors(c: &ThemeColors) -> [Rgba; 37] {
        [
            c.background,
            c.control_fill,
            c.module_fill,
            c.menu_fill,
            c.text,
            c.text_on_accent,
            c.accent,
            c.white_key,
            c.black_key,
            c.white_key_disabled,
            c.black_key_disabled,
            c.panel_hover,
            c.control_active,
            c.control_playing,
            c.control_selected,
            c.border,
            c.border_strong,
            c.grid_major,
            c.grid_minor,
            c.header_selected,
            c.track_muted,
            c.text_secondary,
            c.text_hint,
            c.text_value,
            c.text_playing,
            c.text_on_color_light,
            c.text_on_color_dark,
            c.automation_pin,
            c.selection,
            c.selection_background,
            c.recording,
            c.recording_background,
            c.meter_normal,
            c.meter_hot,
            c.slot_empty,
            c.pan_background,
            c.pan_center,
        ]
    }

    #[test]
    fn suhina_studio_tokens_are_the_core_css_values() {
        let c = theme_by_id(9).colors;
        for (got, hex) in [
            (c.panel_hover, 0x31302C),
            (c.control_active, 0x4B4A46),
            (c.control_playing, 0x545472),
            (c.control_selected, 0xD0CCC6),
            (c.border, 0x343330),
            (c.border_strong, 0x484642),
            (c.grid_major, 0x2C2B29),
            (c.grid_minor, 0x252422),
            (c.header_selected, 0x3E3E4C),
            (c.track_muted, 0x21201D),
            (c.text_secondary, 0xB5B2AC),
            (c.text_hint, 0x85837E),
            (c.text_value, 0xDAD6D0),
            (c.text_playing, 0xFFFFFF),
            (c.text_on_color_light, 0xECE8E1),
            (c.text_on_color_dark, 0x1D1C1A),
            (c.automation_pin, 0xA6A3FF),
            (c.selection, 0xE3C86A),
            (c.selection_background, 0xDBDAFF),
            (c.recording, 0xE5484D),
            (c.recording_background, 0x4D2F2B),
            (c.meter_normal, 0x8BC48A),
            (c.meter_hot, 0xE3C86A),
            (c.slot_empty, 0x484642),
            (c.pan_background, 0x1F1E1C),
            (c.pan_center, 0x817F7A),
        ] {
            assert_eq!(got.to_hex(), Rgba::hex(hex).to_hex(), "{hex:06X}");
        }
    }

    #[test]
    fn derived_tokens_follow_the_sheet_formulas() {
        // Classic Gray's mains, mixed in sRGB at the sheet's percentages (a 1/255 tolerance covers the
        // float rounding either side of a truncation boundary).
        let c = theme_by_id(0).colors;
        for (got, hex) in [
            (c.panel_hover, 0x424950),
            (c.control_active, 0x585F66),
            (c.control_playing, 0x865D43),
            (c.control_selected, 0xB3B9C4),
            (c.border, 0x454C53),
            (c.border_strong, 0x555C63),
            (c.grid_major, 0x2F363A),
            (c.grid_minor, 0x292F33),
            (c.header_selected, 0x635044),
            (c.track_muted, 0x242A2E),
            (c.text_secondary, 0xA3AAB4),
            (c.text_hint, 0x828992),
            (c.text_value, 0xBBC2CE),
            (c.selection_background, 0xFDD0B2),
            (c.recording_background, 0x5E4147),
            (c.pan_background, 0x272D31),
            (c.pan_center, 0x747A82),
        ] {
            assert_color_near(got, hex, 2.0 / 255.0);
        }
        // The roles that default to another role, not a mix.
        assert_eq!(c.text_on_color_light, c.text);
        assert_eq!(c.text_on_color_dark, c.background);
        assert_eq!(c.automation_pin, c.accent);
        assert_eq!(c.selection, c.accent);
        assert_eq!(c.meter_hot, c.selection);
        assert_eq!(c.slot_empty, c.border_strong);
        assert_eq!(c.recording, RECORD_COLOR);
        assert_eq!(c.text_playing.to_hex(), "FFFFFF");
        assert_eq!(c.meter_normal.to_hex(), "8BC48A");
    }

    #[test]
    fn text_on_picks_the_ink_that_reaches_4_5_to_1() {
        let c = theme_by_id(9).colors;
        // Black and white fills: the light and dark inks respectively, both far past 4.5:1.
        assert_eq!(c.text_on(Rgba::hex(0x000000)), c.text_on_color_light);
        assert_eq!(c.text_on(Rgba::hex(0xFFFFFF)), c.text_on_color_dark);
        // Suhina's pink clip body: the dark ink reaches 4.95:1, the light one 2.82:1.
        assert_eq!(
            c.text_on(Rgba::hex(0xD8638F)),
            Rgba::hex(0x1D1C1A)
        );
        // Mid grey: neither ink reaches 4.5:1, so black wins over white (5.32:1 vs 3.95:1).
        assert_eq!(c.text_on(Rgba::hex(0x808080)), Rgba::hex(0x000000));
    }

    /// All 4 options, in struct order.
    fn all_options(o: &ThemeOptions) -> [f32; 4] {
        [
            o.accent_saturation,
            o.accent_lightness,
            o.playlist_track_note_brightness,
            o.playlist_track_background_transparency,
        ]
    }

    #[test]
    fn json_round_trip_and_hex_forms() {
        for t in builtin_themes() {
            let back = Theme::from_json(&t.to_json()).unwrap();
            assert_eq!((back.id, &back.name), (t.id, &t.name));
            let colors = all_colors(&t.colors)
                .into_iter()
                .zip(all_colors(&back.colors));
            for (i, (x, y)) in colors.enumerate() {
                let tol = 1.0 / 255.0;
                assert!(
                    near(x.r, y.r, tol) && near(x.g, y.g, tol) && near(x.b, y.b, tol),
                    "theme {} colour #{i}: {} became {}",
                    t.id,
                    x.to_hex(),
                    y.to_hex()
                );
            }
            let options = all_options(&t.options)
                .into_iter()
                .zip(all_options(&back.options));
            for (i, (x, y)) in options.enumerate() {
                assert!(
                    near(x, y, 1e-6),
                    "theme {} option #{i}: {x} became {y}",
                    t.id
                );
            }
        }
        // Wire key names; a renamed key would round-trip but not interoperate.
        let paper = theme_by_id(3).to_json();
        for key in [
            "whiteKeyDisabled",
            "textOnAccent",
            "controlActive",
            "textSecondary",
            "panBackground",
            "playlistTrackBackgroundTransparency",
        ] {
            assert!(
                paper.contains(&format!("\"{key}\"")),
                "missing key {key} in {paper}"
            );
        }
        for s in ["21272b", "#21272B", "#21272b"] {
            assert_eq!(Rgba::from_hex_str(s), Some(Rgba::hex(0x21272B)), "{s}");
        }
        for s in ["", "#", "21272", "21272BFF", "+12345", "gggggg"] {
            assert_eq!(Rgba::from_hex_str(s), None, "{s}");
        }
    }

    #[test]
    fn hex_output_truncates_and_is_exact_for_n_over_255() {
        assert_eq!(Rgba::rgb(0.999, 0.5, 0.0).to_hex(), "FE7F00");
        for n in 0..=255u32 {
            assert_eq!(
                Rgba::hex(n * 0x01_01_01).to_hex(),
                format!("{n:02X}{n:02X}{n:02X}")
            );
        }
    }

    #[test]
    fn color32_conversion_and_fixed_globals() {
        assert_eq!(
            Rgba::hex(0x21272B).to_color32(),
            Color32::from_rgb(0x21, 0x27, 0x2B)
        );
        assert_eq!(RECORD_COLOR.to_color32(), Color32::from_rgb(229, 72, 77));
        assert_eq!(TRANSPARENT.to_color32(), Color32::TRANSPARENT);
    }
}
