# Suhina DAW — Paket Kode & Desain UI

Diekstrak dari `suhina-daw-next.zip`. Hanya bagian yang berhubungan dengan antarmuka (UI), tema, dan desain.
UI ditulis dengan Rust + egui. Paket ini hanya untuk referensi/penelusuran, bukan workspace yang bisa langsung di-build
(crate lain seperti engine, model, dan commands tidak disertakan).

## Isi
- crates/ui/src/app/           jendela utama: menu bar, control bar, tab, dialog, start panel, splash
- crates/ui/src/arrangement/   tampilan arrangement/timeline, clip, automation lane
- crates/ui/src/session/       session view, mixer strip, kontrol rekam
- crates/ui/src/browser/       browser file/sample dan sample map
- crates/ui/src/detail/        panel detail: piano roll, audio editor, EQ, kompresor, device canvas
- crates/ui/src/settings/      jendela Settings, keymap, plugin manager, editor tema
- crates/ui/src/interaction/   menu, drag-drop, grid, toolbar, color picker
- crates/ui/src/kit/           komponen UI: widgets, menu, dialog, tema (CSS native), meter, waveform
- crates/ui/fonts/             font (Encode Sans, IBM Plex Mono, Manrope)
- crates/ui/themes/            tema bawaan (suhina-studio/glass/blocks/..., nord, catppuccin, high-contrast)
- crates/ui/tests/             tes UI
- crates/ui-gpu/               efek GPU (liquid glass, WGSL shader)
- crates/style/                mesin gaya mirip CSS (cascade, selector, layout, motion)
- crates/theme-package/        base.css, core.css, user-agent.css, registry elemen tema
- crates/brand/                kode branding
- assets/brand, assets/icons, assets/themes   logo, ikon piano roll, aset tema default
- apps/theme-render/           alat render tema + tema contoh see-through
- docs/design/                 brief desain, komponen, glass rendering, rencana polish UI
- docs/screenshots/            tangkapan layar UI
- .claude/skills/suhina-ui/    panduan penulisan kode UI proyek

## Mulai dari mana
1. docs/design/brief.md dan docs/design/components.md
2. crates/theme-package/src/base.css + core.css (variabel warna & gaya dasar)
3. crates/ui/src/lib.rs (gambaran bagian-bagian jendela)
