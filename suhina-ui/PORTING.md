# Suhina UI design code — porting notes

Source: `jorgi80-droid/suhina-daw` @ `219713d` (the owner's own repository).
The files under `crates/` in this folder are **verbatim copies** of Suhina's UI
design code, taken at Camila's instruction on 2026-12-07 so Honeydew's redesign
builds on Suhina's real code instead of a re-drawn approximation. They keep
their original licence headers (Suhina is GPL-3.0). Nothing here is compiled
yet; this folder is the design source of truth for the port.

## Scope (per Camila, 2026-12-07)

ALL of Suhina's design is to be applied to Honeydew — not just clips:
buttons, faders, knobs, mixer, arrangement, browser, device FX and virtual
instruments included. Target build: the Honeydew APK **"no sound" version**
(UI-first build; audio behaviour unchanged by this design work). Port order
starts at step 1 (theme layer), then the rest follows the order below.

## What was taken

| Area | Files | Role |
|---|---|---|
| Theme tokens | `crates/ui/src/kit/theme.rs`, `theme_vars.rs`, `theme_css.rs` | The design tokens (colors, metrics) and the CSS theme loader |
| Theme data | `crates/ui/themes/suhina-studio/` (`theme.json`, `theme.css`, `variants/*.json`, `thumbnail.svg`) | The Suhina Studio theme + Darker/Darkest/Light/Blue/Forest variants |
| CSS token source | `crates/theme-package/src/{core,base,user-agent}.css` | The full element stylesheet the tokens come from |
| Widget kit | `crates/ui/src/kit/{controls,widgets,meter,waveform,menu,skin,artwork,selection,divider,surface,element,scroll,time_axis,motion,gradient}.rs`, `kit.rs` | Suhina's custom widgets (no native egui widgets, per Suhina's AGENTS rule 15) |
| Arrangement view | `crates/ui/src/arrangement.rs`, `arrangement/{arrangement_view,timeline,automation_lanes,envelope,gesture}.rs` | The arrangement screen: clips, track headers, ruler, playhead |
| Browser view | `crates/ui/src/browser.rs`, `browser/browser_view.rs` | The browser: search, places, tree, preview |
| Mixer (faders, knobs, I/O) | `crates/ui/src/kit/mixer_controls.rs`, `crates/ui/src/session/{mixer_strip,mixer_io,record_controls}.rs` | Channel strips: fader, pan knob, sends, I/O, record controls |
| Device FX + virtual instruments | `crates/ui/src/detail.rs`, `detail/{detail_view*,device_canvas,device_widgets,eq_curve,compressor_display,audio_editor,midi_tools,follow_view}.rs` | The detail area: device chains, parameter widgets, EQ curve, compressor display |
| MIDI editor | `crates/ui/src/detail/{piano_roll*,midi_tools}.rs` | Piano roll: grid, keys, notes, toolbar |
| App shell | `crates/ui/src/app/{control_bar,menu_bar,application_bar,browser_panel,detail_area,window_layout,tabs,themed_toolbar,color_window,start_panel,splash,menus}.rs`, `crates/ui/src/lib.rs` | Menu bar, control/transport bar, panel layout, tabs |
| Rest of the kit | `crates/ui/src/kit/{dialog,floating,floating_list,logo,table,style_class,native_css*,liquid,own_window,platform,session_geometry,artwork_png}.rs`, `kit/glass_blur.wgsl` | Dialogs, menus/floating lists, glass material, CSS-native rows |
| Settings design | `crates/ui/src/settings/{themes,skin_editor,settings_rows,fields,view_settings,track_sizes}.rs` | Theme picker and skin editor UI |
| Interaction design | `crates/ui/src/interaction/{color_picker*,toolbar,grid,timeline_grid,status}.rs` | Track colour picker (24 curated colours), toolbars, grids |
| All themes | `crates/ui/themes/**` | Every built-in theme: Suhina Studio/Light/Sheet/Meadow/Blocks/Glass, Nord, Catppuccin Mocha/Latte, High Contrast |
| Design docs | `docs/design/{brief,components,ui-polish-plan,glass-rendering}.md`, `docs/guide/theme-authoring.md` | The written design system the code implements |

Not taken: session/launch machinery (`session_view`, `launch_keys`,
`slot_launch`) — clip launching is not a Honeydew feature — and Suhina's
engine/model/session crates, which are not design code.

## Adaptation gaps (known before compiling)

1. **egui version**: Suhina's UI is on egui **0.37**; Honeydew is on eframe/egui
   **0.33.3**. Widget code needs API adaptation (or an egui upgrade in
   Honeydew — decide first; upgrading touches the whole app).
2. **Engine/model coupling**: Suhina's views read Suhina's `model`/`session`
   crates and dispatch engine *commands* (Suhina AGENTS rule 6). Honeydew has
   its own project model in `src/model` and its own playback engine. The view
   files must be re-pointed at Honeydew's model types; the paint/layout code
   (the design) carries over unchanged.
3. **Fonts**: Suhina embeds Manrope + IBM Plex Mono; Honeydew currently uses
   its own font setup. Take Suhina's font loading with the kit so text metrics
   match the design.

## Port order

1. Theme layer: `kit/theme*` + `themes/suhina-studio` → drives every color and
   metric; smallest, most self-contained step.
2. Kit widgets used by the arrangement (controls, meter, waveform, menu).
3. Arrangement view against Honeydew's model.
4. Browser view.
5. Remaining screens (clip view, mixer, devices) follow the same kit.

Design reference: Suhina's `docs/design/brief.md` and
`docs/design/components.md` (in the suhina-daw repo) describe every token and
component measurement; `docs/design/reference/arrangement-minimal-v3.png` is
the visual target.

> **Warning: the brief and components doc do NOT match the running app or the
> paint code in 18 places** (see `~/workspace/honeydew-suhina-port/AUDIT.md`).
> The code is the truth: verify every claim against `crates/ui/src/kit/*` and
> `crates/ui/src/arrangement/*` before porting it.

## Port progress (branch `redesign/suhina-ui`)

- **Step 1 — theme layer** (`d73a370`): built-in theme 9 "Suhina Studio", default theme 9.
- **Step 2 — widget shapes** (`ab17fe6`, `9f655c5`): `shaped_visuals()`, flat `floating_button`, Suhina knob face.
- **Step 3a — clips** (`68833e4`, redone `7639a02`): colour-filled clip body at 82%, 22 pt name bar,
  3 px leading edge, flat note ink, grid lines through the body.
- **Step 3b — headers** (`e583a63`, redone `7af951b`): tinted 82% fill, 6 pt left band, number/S/arm
  toggles, Suhina volume capsule + pan field.
- **Tokens — all 38 sheet tokens mapped** (this step; `RECORD_COLOR`, `shaped_visuals()` and
  `text_on_accent` fixes landed in `7af951b`): `ThemeColors` grew from 11 to 37 roles; theme 9
  carries the exact `core.css` values, the other themes and user JSON themes derive them from the
  six main colours at the sheet's percentages (sRGB mix, not oklab); `text_on()` is Suhina's 4.5:1
  contrast rule. Still open: the 30 base-sheet colours (§1.2 of the audit — muted greys, browser
  icon colours, sample map, EQ colours), fonts (Manrope/IBM Plex Mono, binary transfer pending),
  `text_styles` 12/11/9.
- **Next:** step 4 mixer, step 5 browser, step 6 device FX + instruments; the no-sound APK build last.

Not compile-verified yet: no Rust toolchain in the VM where this work is done.
