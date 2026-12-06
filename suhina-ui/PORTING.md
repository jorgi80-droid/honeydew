# Suhina UI design code — porting notes

Source: `jorgi80-droid/suhina-daw` @ `219713d` (the owner's own repository).
The files under `crates/` in this folder are **verbatim copies** of Suhina's UI
design code, taken at Camila's instruction on 2026-12-07 so Honeydew's redesign
builds on Suhina's real code instead of a re-drawn approximation. They keep
their original licence headers (Suhina is GPL-3.0). Nothing here is compiled
yet; this folder is the design source of truth for the port.

## What was taken

| Area | Files | Role |
|---|---|---|
| Theme tokens | `crates/ui/src/kit/theme.rs`, `theme_vars.rs`, `theme_css.rs` | The design tokens (colors, metrics) and the CSS theme loader |
| Theme data | `crates/ui/themes/suhina-studio/` (`theme.json`, `theme.css`, `variants/*.json`, `thumbnail.svg`) | The Suhina Studio theme + Darker/Darkest/Light/Blue/Forest variants |
| CSS token source | `crates/theme-package/src/{core,base,user-agent}.css` | The full element stylesheet the tokens come from |
| Widget kit | `crates/ui/src/kit/{controls,widgets,meter,waveform,menu,skin,artwork,selection,divider,surface,element,scroll,time_axis,motion,gradient}.rs`, `kit.rs` | Suhina's custom widgets (no native egui widgets, per Suhina's AGENTS rule 15) |
| Arrangement view | `crates/ui/src/arrangement.rs`, `arrangement/{arrangement_view,timeline,automation_lanes,envelope,gesture}.rs` | The arrangement screen: clips, track headers, ruler, playhead |
| Browser view | `crates/ui/src/browser.rs`, `browser/browser_view.rs` | The browser: search, places, tree, preview |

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
