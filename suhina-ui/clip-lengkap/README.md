# Clip Suhina DAW: kode lengkap dan aksinya

Path di tiap folder sama dengan path asli di repo.

- ui/     kode UI clip: `clip.rs` (clip di arrangement), `clip_panel.rs`, `clip_properties.rs`, serta `clip.rs` dan `clip_strip.rs` milik piano roll
- aksi/   handler aksi (crate `session`): `commands/clip.rs` (tabel aksi dan handler utama), `commands/take.rs`, `clip_*.rs`, `clipboards.rs`, dan modul yang dipanggil handler (`editing`, `files`, `launch`, `follow`, `range`, `recording`, `scales`, `swing`, `take_carry`); plus `model/src/clip_audio.rs`
- tes/    tes crate session untuk clip
- docs/   spek clip panel, clip editor UI, clip launching, dan ADR 0035 (gain envelope)

Cara kerja: UI membuat `Action::new("clip.xxx", json!(...))`; id itu dicocokkan ke `CommandSpec` di `aksi/.../commands/clip.rs`, lalu `run` memanggil handler di tabel bawah.
Kolom UI = id yang dipakai langsung oleh file UI clip di atas.

Jenis: EDIT = mengubah proyek (satu langkah undo), READ = hanya membaca, TRANSPORT = peluncuran/rekam.

| Aksi | Jenis | Handler | Didefinisikan di (session/src) | Dipakai UI | Keterangan |
|---|---|---|---|---|---|
| `clip.addFiles` | EDIT | `files::add_files` | `commands/clip.rs:882` |  | Place samples and MIDI files as clips: on a track (or new tracks when none is given), one after another from a beat i... |
| `clip.addWarpMarker` | EDIT | `crate::clip_audio::add_warp_marker` | `commands/clip.rs:587` |  | Add a warp marker to a warped audio clip (an arrangement clip, or the clip in a track's slot by scene) at a beat of i... |
| `clip.addWarpMarkersAtTransients` | EDIT | `crate::clip_audio::add_warp_markers_at_transients` | `commands/clip.rs:606` |  | Add a warp marker at every note start of a warped audio clip's file (where its spectrum rises as the pitches sounding... |
| `clip.consolidate` | EDIT | `editing::consolidate` | `commands/clip.rs:395` |  | Turn a range of one track into one clip: MIDI clips by joining their notes, audio clips by rendering them (no devices... |
| `clip.copy` | READ | `copy_clips` | `commands/clip.rs:152` |  | Copy clips, with what they play, for clip.paste: arrangement clips by clips, a clip slot's by track and scene, or sev... |
| `clip.create` | EDIT | `files::create_clip` | `commands/clip.rs:923` |  | Make an empty clip on a track that holds clips: MIDI on a notes track, audio with no file yet on an audio track; in a... |
| `clip.crop` | EDIT | `crate::clip_edits::crop` | `commands/clip.rs:768` |  | Crop a MIDI clip to a stretch of its content (the piano roll's time selection): its start marker and length become th... |
| `clip.cut` | EDIT | `cut_clips` | `commands/clip.rs:179` |  | Copy arrangement clips for clip.paste and delete them, as one undo step |
| `clip.delete` | EDIT | `delete_clips` | `commands/clip.rs:26` | ya | Delete arrangement clips as one undo step, or the clip in a track's slot of a scene, or the clips of several slots (s... |
| `clip.duplicate` | EDIT | `duplicate_clips` | `commands/clip.rs:214` |  | Place copies of arrangement clips right after them as one block, moved by the span from the first start to the last e... |
| `clip.findTempo` | READ | `crate::clip_audio::find_tempo` | `commands/clip.rs:745` |  | What each source says an audio clip's tempo is (its file's metadata, its file's name, detection in its sound; null wh... |
| `clip.launch` | TRANSPORT | `launch_clip` | `commands/clip.rs:476` |  | Launch the clip in a track's slot at the next quantisation boundary (an empty slot with a stop button stops the track) |
| `clip.link` | EDIT | `link_clips` | `commands/clip.rs:242` |  | Link arrangement clips that play the same notes or audio: they play one content from now on, so editing one edits the... |
| `clip.move` | EDIT | `move_clip` | `commands/clip.rs:412` | ya | Move an arrangement clip to a new start position, and to another track if asked; it replaces what it covers unless st... |
| `clip.moveMany` | EDIT | `crate::range::move_clips` | `commands/clip.rs:327` | ya | Move several arrangement clips by the same number of beats at once, so none replaces another on the way; toTrack take... |
| `clip.moveSlot` | EDIT | `move_slot` | `commands/clip.rs:444` |  | Move a slot's clip to another track's slot; the two slots swap when the target has a clip. With slots, the block of t... |
| `clip.moveWarpMarker` | EDIT | `crate::clip_audio::move_warp_marker` | `commands/clip.rs:614` |  | Move a warp marker of a warped audio clip from one content beat to another: the sound it is pinned to goes with it, s... |
| `clip.moveWarpMarkers` | EDIT | `crate::clip_audio::move_warp_markers` | `commands/clip.rs:645` |  | Move several warp markers of a warped audio clip by the same number of beats at once, each with the sound it is pinne... |
| `clip.paste` | EDIT | `paste_clip` | `commands/clip.rs:187` |  | Place the copied clip on a track's arrangement at start, replacing what it covers unless stacked, or in its clip slot... |
| `clip.quantizeWarpMarkers` | EDIT | `crate::clip_audio::quantize_warp_markers` | `commands/clip.rs:661` |  | Quantize a warped audio clip's timing: each transient (where its sound starts) in the range gets a warp marker where ... |
| `clip.record` | TRANSPORT | `crate::recording::record_clip` | `commands/clip.rs:468` |  | Record into an empty clip slot of an armed track from the next launch boundary (after the count-in when the transport... |
| `clip.release` | TRANSPORT | `launch::release_clip` | `commands/clip.rs:842` |  | Release a slot's launch button (clip.launch is the press): stops a clip in gate mode, ends the repeats of one in repe... |
| `clip.removeWarpMarker` | EDIT | `crate::clip_audio::remove_warp_marker` | `commands/clip.rs:630` |  | Remove the warp marker of a warped audio clip at a content beat; the audio between its neighbours then runs evenly. A... |
| `clip.removeWarpMarkers` | EDIT | `crate::clip_audio::remove_warp_markers` | `commands/clip.rs:687` |  | Remove several warp markers of a warped audio clip at once; the audio between the markers left then runs evenly. A wa... |
| `clip.rename` | EDIT | `rename_clip` | `commands/clip.rs:34` | ya | Rename a clip: by its id, or (deprecated) an arrangement clip by index; a slot's clip by scene; clips that play the s... |
| `clip.renameMany` | EDIT | `rename_clips` | `commands/clip.rs:65` |  | Give several arrangement clips the same name, as one undo step; clips that play the same content share the name |
| `clip.resetWarp` | EDIT | `crate::clip_audio::reset_warp` | `commands/clip.rs:702` |  | Reset an audio clip's warp to two markers, one at each end of its audio, so it runs evenly: at the tempo the clip has... |
| `clip.scale` | READ | `crate::scales::clip_scale` | `commands/clip.rs:941` |  | The scale of a MIDI clip (root and mode, or null for none) and the project's default scale for new clips |
| `clip.setAra` | EDIT | `crate::clip_ara::set_ara` | `commands/clip.rs:258` |  | Play audio clips through their track's ARA plug-in (such as Melodyne), or no longer: a track without one gets it as i... |
| `clip.setAudio` | EDIT | `crate::clip_shape::set_audio` | `commands/clip.rs:505` | ya | Set an audio clip's warp switch, warp mode, transpose or warp mode settings (an arrangement clip, or the clip in a tr... |
| `clip.setColor` | EDIT | `crate::clip_color::set_clip_color` | `commands/clip.rs:274` | ya | Give a clip a color of its own (by id, an arrangement clip or a slot's, or by index), or every clip of a track one wh... |
| `clip.setColorMany` | EDIT | `set_clips_color` | `commands/clip.rs:73` |  | Give several clips, in the arrangement or in clip slots, a color of their own, or their tracks' color again, as one u... |
| `clip.setEnabled` | EDIT | `set_clip_enabled` | `commands/clip.rs:250` | ya | Turn arrangement clips on or off: a clip that is off is drawn gray with a mute mark and plays nothing |
| `clip.setEnvelope` | EDIT | `crate::clip_audio::set_envelope` | `commands/clip.rs:543` |  | Set an audio clip's gain envelope (an arrangement clip, or the clip in a track's slot by scene): points of a content ... |
| `clip.setFades` | EDIT | `set_clip_fades` | `commands/clip.rs:100` | ya | Set an audio clip's fade-in and fade-out: lengths in beats (together at most the clip's length), shapes and curves; a... |
| `clip.setFollowAction` | EDIT | `follow::set_follow_action` | `commands/clip.rs:816` |  | Set what a slot clip does after it has played for a while: action A or B, by chance |
| `clip.setGain` | EDIT | `set_clip_gain` | `commands/clip.rs:81` | ya | Set an audio clip's gain, an arrangement clip's or a slot's; only that clip changes |
| `clip.setLaunchMode` | EDIT | `launch::set_launch_mode` | `commands/clip.rs:850` |  | Set what launching a slot's clip does: trigger (plays until stopped), gate (plays while held), toggle (a second launc... |
| `clip.setLegato` | EDIT | `launch::set_legato` | `commands/clip.rs:858` |  | Set whether a slot's clip starts at the position of the clip it replaces on its track (legato) instead of at its start |
| `clip.setLength` | EDIT | `crate::clip_shape::set_length` | `commands/clip.rs:753` | ya | Set how long a clip plays, in beats (an arrangement clip by index, or a slot's clip by scene); an arrangement clip ke... |
| `clip.setLoop` | EDIT | `crate::clip_shape::set_loop` | `commands/clip.rs:484` | ya | Switch a clip's loop (an arrangement clip by index, or the clip in a track's slot by scene): on, it repeats its whole... |
| `clip.setOrigin` | EDIT | `crate::clip_edits::set_origin` | `commands/clip.rs:783` |  | Make a content beat of a MIDI clip its first beat (1.1.1 on the clip's own ruler): every note, the start marker and t... |
| `clip.setQuantization` | EDIT | `launch::set_quantization` | `commands/clip.rs:866` |  | Set the grid a slot's clip waits for when launched: global (the launcher's), none, or its own |
| `clip.setScale` | EDIT | `crate::scales::set_scale` | `commands/clip.rs:949` | ya | Set the scale of a clip: a MIDI clip's marks the piano roll's keys, an audio clip's says the key of its audio; clear ... |
| `clip.setStart` | EDIT | `crate::clip_shape::set_start` | `commands/clip.rs:797` | ya | Set a clip's start marker: where in its content it starts playing. A clip that does not loop keeps its end marker, so... |
| `clip.setSwing` | EDIT | `crate::swing::set_clip_swing` | `commands/clip.rs:725` |  | Set a MIDI clip's own swing, which it then plays instead of the project's, or make it follow the project's swing agai... |
| `clip.setTempo` | EDIT | `crate::clip_audio::set_tempo` | `commands/clip.rs:567` | ya | Set the tempo an audio clip's audio is warped from, and where that tempo came from: the audio fills the beats it hold... |
| `clip.shiftFades` | EDIT | `shift_fades` | `commands/clip.rs:135` | ya | Lengthen or shorten the fade-in or fade-out of several arrangement clips by the same beats, each from its own, kept f... |
| `clip.split` | EDIT | `editing::split_clip` | `commands/clip.rs:369` | ya | Cut an arrangement clip in two at a song position; the second part plays on from where the clip was |
| `clip.stretch` | EDIT | `crate::clip_edges::stretch_clip` | `commands/clip.rs:312` | ya | Move an audio clip's edges with its audio time-stretched to fill the new length, its pitch kept |
| `clip.trim` | EDIT | `crate::clip_edges::trim_clip` | `commands/clip.rs:292` | ya | Move an arrangement clip's edges (song beats), the content moving with the left one; an unlooped clip ends at most wh... |
| `clip.trimMany` | EDIT | `crate::clip_edges::trim_clips` | `commands/clip.rs:48` | ya | Move the same edge of several arrangement clips by the same beats as one undo step, each stopping at its own limits a... |
| `clip.unlink` | EDIT | `unlink_clips` | `commands/clip.rs:234` |  | Unlink linked copies: each of these arrangement clips gets a content of its own, as it is now, and the other linked c... |
| `take.add` | EDIT | `add_take` | `commands/take.rs:103` | ya | Add an empty take lane under a track, numbered after its other takes, for pieces to be moved onto |
| `take.comp` | EDIT | `comp_take` | `commands/take.rs:18` | ya | Copy a recorded take, or the part of it from start to end, onto its track, over what is there (comping) |
| `take.delete` | EDIT | `delete_take` | `commands/take.rs:180` | ya | Delete take lanes of a track, in one undo step; the track's clips stay |
| `take.moveCut` | EDIT | `move_cut` | `commands/take.rs:64` | ya | Move the cut between a comped part and the part right after it: one gets longer, the other shorter, each playing its ... |
| `take.movePieces` | EDIT | `move_pieces` | `commands/take.rs:148` | ya | Move pieces of a track's takes along the timeline and to other take lanes of the track, over what they cover there; t... |
| `take.promote` | EDIT | `promote_take` | `commands/take.rs:95` | ya | Put a whole take on its track over what is there (its up arrow), its pieces as they are |
| `take.setColor` | EDIT | `set_take_color` | `commands/take.rs:36` | ya | Set a take lane's color and the color of its parts on the track (Recolor lane), or one piece of the take's and its pa... |
| `take.setCrossfade` | EDIT | `set_crossfade` | `commands/take.rs:75` | ya | Set how long the crossfade is and how it bends at the cut between a comped part and the part of another take right af... |
| `take.solo` | TRANSPORT | `solo_take` | `commands/take.rs:87` | ya | Hear a take lane in place of its track's clips (its S button), or the track again with take 0; not saved and not an u... |
| `take.trimPiece` | EDIT | `trim_piece` | `commands/take.rs:166` | ya | Move the edges of a piece of a take, bringing back the recording around it: it stops where its recording does and at ... |
