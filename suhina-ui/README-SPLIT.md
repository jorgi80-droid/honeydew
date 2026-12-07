# Suhina DAW UI, dipisah per fitur

Path di dalam tiap folder sama dengan path asli di `crates/ui/` (mis. `mixer/src/session/mixer_strip.rs`).
Hanya untuk referensi; bukan workspace yang bisa di-build.

- arrangement/    timeline, automation lane, envelope, state, gesture, penanda/loop, tes terkait, app/detail_area.rs
- clip/           arrangement_view/clip.rs, panel clip dan properti clip di detail
- header-track/   header track, layout header, menu lane, kontrol volume/pan, jendela warna track
- mixer/          mixer strip, mixer I/O, kontrol mixer, meter, session view, launch/slot, kontrol rekam
- piano-roll/     seluruh piano roll, ghosts, ruler, scale, midi tools, midi panel, tes
- drumstep/       tidak ada kodenya (lihat CATATAN.txt)
- audio-editor/   audio_editor.rs, waveform, tes dan golden waveform
- settings/       jendela Settings, keymap, plugin manager, tema, pengaturan audio
- browser-sample/ browser file/sample, sample map, panel browser, tes

Komponen bersama (kit/, interaction/, tema) tidak diduplikasi di sini; ada di suhina-ui-design.zip.
