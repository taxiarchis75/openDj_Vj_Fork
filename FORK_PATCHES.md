# Fork patches — τι αλλάξαμε και πώς ξαναπερνιέται σε νεότερο upstream

Αυτό το αρχείο καταγράφει **όλες** τις αλλαγές του fork μας πάνω στο upstream openDJ,
ώστε όταν βγει καινούργιο upstream να μπορούμε να τις ξαναπεράσουμε συστηματικά.
Κάθε αλλαγή: τι κάνει, πού ζει (αρχείο/συνάρτηση), πώς αναγνωρίζεται με grep.

Τελευταία γνωστή κατάσταση:
- **Σταθερό fork (0.9.8 βάση)**: branch `perf-large-library`, HEAD `fa3a724` = Forgejo `main`. Περιέχει τα πάντα παρακάτω.
- **0.9.9-dev trial**: βλέπε ενότητα 6 στο τέλος (ξεχωριστό branch, δεν έχει αντικαταστήσει το main).

---

## 1. Fork features M1–M4 (openVJ sidecar αρχιτεκτονική)

Η βασική ιδέα: ένα κρυφό `openvj.exe --sidecar` ζει δίπλα στο openDJ host και κατέχει
το παράθυρο εξόδου (Output). Επικοινωνία μέσω OSC `127.0.0.1:9000`.

| Τι | Πού | Grep marker |
|---|---|---|
| Sidecar process mgmt: εκκίνηση/τερματισμός openVJ, Spout receiver thread, job objects ώστε να μην μένουν ορφανά | `crates/app/src/sidecar.rs` (δικό μας αρχείο, upstream το διέγραψε/δεν υπάρχει) | `sidecar::` |
| JobObjects στο windows-sys (feature) | `crates/app/Cargo.toml` → features του `windows-sys` | `Win32_System_JobObjects` |
| Spout2 dependency (dx feature) | `crates/app/Cargo.toml` | `spout2-rs` |
| OSC server στον host + `on_output_closed` callback (νέο στο osc crate) | `crates/app/src/osc.rs`, `crates/osc/src/lib.rs` (τύπος `OutputClosedHandler`, πεδίο, match arm `/opendj/output`) | `on_output_closed`, `OutputClosedHandler` |
| OSC follower thread: στέλνει deck/visual state στο openVJ | `crates/app/src/osc_events.rs` | `osc_events` |
| `xfader_gains` δημόσιο (το χρειαζόταν ο follower· upstream το έκανε pub(crate)) | `crates/engine/src/engine.rs` (~γραμμή 217) | `pub fn xfader_gains` |
| Karaoke local window: όταν sidecar ON, ΔΕΝ ανοίγει τοπικό παράθυρο· στέλνει frame στο openVJ μέσω Spout· `take_output_closed` κλείνει το UI toggle | `crates/app/src/browser/lyrics/karaoke.rs`, `crates/app/ui/karaoke.slint` (props `vj-frame`, `vj-opacity`) | `vj_shown`, `set_output_wanted`, `take_output_closed` |
| Wiring στο main: `mod sidecar;`, `sidecar::install()` μετά το `osc::install(...)`, poll block για `take_output_closed()`, shutdown step «stop sidecar» | `crates/app/src/main.rs` | `sidecar::install` |
| **Visual page στα Preferences** (ξεχωριστό part id — στο 0.9.9 είναι `29`, η upstream Vinyl/DVS σελίδα πήρε το 15): ENABLED switch (sidecar::apply + osc::apply), AUDIO_MODE, KARAOKE_COVER_BG, VISUAL_GEN generator chips, AMBIENT/VISUAL_FX/TRANSITION κ.λπ. | `crates/app/src/prefs.rs` (`sidecar_items()`, `VISUAL`, `VISUAL_PAGE`, PAGE_NAMES + "Visual"), `prefs/events.rs` (handlers), `prefs/pages.rs` (routing `VISUAL => sidecar_items()`) | `sidecar_items` |

Σημείωση Spout: όταν το sidecar είναι ενεργό, ο receiver στο openDJ κοιμάται
(`receiver_loop` → `if enabled() { sleep(50ms); continue; }`) — το μόνο output είναι στο openVJ.

## 2. Παλιότερα fork commits (ήδη μέσα στο d38cf2b base)

Αυτά **δεν** πρέπει να ξεχαστούν — στο 0.9.9 trial έλειπαν ακριβώς επειδή ζούσαν σε
αρχεία που το upstream ξανάγραψε και τα 3-way merges πήραν την upstream πλευρά.

| Commit | Τι | Πού | Marker |
|---|---|---|---|
| `0d6e44d` | Greeklish search (greeklish→latin fold στο query) | `crates/library/src/query.rs` | `greeklish` |
| `0d6e44d` | Το παράθυρο προτάσεων κάτω από το search μένει ανοιχτό όσο πληκτρολογείς/είσαι από πάνω του | `crates/app/ui/library_tracks.slint` (gate: `search-edit.has-focus \|\| suggest-hover-count > 0`), `filters.slint` (hover-changed) | `suggest-hover-count` |
| `0d6e44d` | Delete popup σε folder/playlist: το‑capture fix ώστε το κλικ να μην διαρρέει | `crates/app/ui/library_tree.slint` | — |
| `6f25f9b` | Health check «λάθος encoding» (mojibake): ανίχνευση + Fix επιλογή | `crates/library/src/health.rs` (Check::WrongEncoding + mojibake fns), `crates/app/src/browser/health.rs` (FixEncoding), `browser/cleanup.rs` (Review::Encoding) | `WrongEncoding`, `review_encoding` |
| `6f25f9b` | Type filter (audio/video) στο search/filter | `crates/library/src/query.rs` (MediaType), `crates/app/src/browser/filters.rs` (Kind::Type — στο 0.9.9 συνυπάρχει με το upstream Kind::Stage) | `Kind::Type` |
| `6f25f9b` | «Move to folder» από το track menu | `crates/app/src/browser/analysis.rs` (`on_move_to_folder`), `ui/library_menus.slint`, `ui/library_state.slint` (callback) | `on_move_to_folder` |
| `a111dab` | Export crate tracks σε φάκελο (από το app menu) | `crates/app/src/app_menu.rs` (Action::ExportCrateTracks — προσοχή: το ALL array μετράει entries, πρέπει να ταιριάζει), `browser/playlist_files.rs`, `browser/tree.rs` | `ExportCrateTracks` |
| `3f6db36` | Keyboard auto-crossfade: Ctrl+Shift+←/→ glide | `crates/app/src/shortcuts.rs` (verb crossfade), `prefs/keyboard.rs`, `remote.rs` (`step_xfade_glide`), `browser/decks.rs` (glide fns), `browser.rs` (πεδίο), `install.rs` (init) | `xfade_glide`, `glide` |

## 3. Perf patches (κομμίτ 5f67511 + acfe8f7 + fa3a724)

Στόχος: βιβλιοθήκη ~35.000 (σχεδιασμός 100.000) κομμάτια σε εξωτερικό USB HDD, λάπτοπ 8GB RAM.

### 3.1 Γρήγορο startup scan (Phase 1–2)
- **`scan_changed`** (`crates/engine/src/scan.rs`): mtime+size από το directory walk (δωρεάν στο Windows) → σύγκριση με DB **πριν** διαβάσει tags· tags διαβάζονται μόνο για νέα/αλλαγμένα. `find_audio_files_stamped`, `stamp_of`, `walk(dir, stamped)`.
- **DB helpers** (`crates/library/src/lib.rs`): `file_stamps()` (path→mtime), `file_mtimes()` (id→mtime), `changes()` (rusqlite total_changes).
- **sync_library** (`crates/app/src/main.rs`): known stamps μόνο όταν τίποτα δεν αφαιρέθηκε· baseline change-counter· αν δεν άλλαξε τίποτα στη DB → στέλνει **κενό Vec** = «αμετάβλητο, κάνε μόνο check_missing». Τελική φόρτωση με `all_tracks(|_| true)` (όχι `Path::exists` ×100k stat στο startup).
- **refresh_health** (`browser/health.rs`): mtimes από DB (`file_mtimes`), fallback stat μόνο αν stamp=0 — κατάργησε 2×35k stat στο UI thread.
- **Files tab throttle** (`browser/files_tree.rs` `poll_files` + `FilesState.dirty/refreshed` σε browser.rs/install.rs): πλήρες rebuild σειρών το πολύ κάθε 600ms ενώ διαβάζονται tags.

### 3.2 Health cache (freeze στο Health)
- `HealthCache` στο `browser/health.rs`: `flags: Vec<u32>` ανά track (bit i = Check::ALL[i], top bit = in-collection), `counts/only: [usize; HEALTH_CHECKS]` όπου `HEALTH_CHECKS = Check::ALL.len()` (**ποτέ hardcoded αριθμός** — το hardcoded 13 έσπασε όταν το upstream πρόσθεσε Check::Long), `clean/total/by_stage[3]`, `valid`.
- Μέθοδοι: `health_flags`, `compute_health_cache` (ένα πέρασμα), `ensure_health_cache` (lazy), `invalidate_health_cache`, `update_health_track` (μερική ενημέρωση ανά track), `health_count`/`health_tracks` από flags, `refresh_dashboard` από cache.
- Invalidations: `refresh_health`, `refresh_dupes`, `fix()`, `refresh_album_tags()`, staging `change_stage`/`undo_stage`, inbox adopt loop.
- Partial updates: `poll_covers`, `learn_analysis`, `rate_deck`, cleanup apply-tag-changes, `change_tracks`, files adopt, `add_imported`.

### 3.3 Lazy rows + search (Phase 3)
- **`TrackRowsModel`** (`browser/rows.rs`): `RowBase` snapshot φτηνό ανά σειρά· το ακριβό `TrackRow` (cells/format) χτίζεται μόνο για ορατές σειρές (`build()` με cache). `set_bases`, `set_vec` (για store rows), `update_track` (patch μετά από info edit), `patch_built` (patch μόνο ήδη-χτισμένων, χωρίς notify — για fill_waves retain).
- **Search debounce 100ms**: `search_pending` πεδίο + `poll_search()` (rows.rs), κλήση στο poll tick του main.rs μετά το `poll_files`.
- **Cached sort keys**: `sort_by_keys` — CRATES (lowercased join) και KEY_ID (key_order) προϋπολογίζονται σε παράλληλο vec· τα υπόλοιπα κρατούν τον comparator.
- **MAX_FILES 50.000 → 1.000.000** (`engine/scan.rs`).

### 3.4 SQLite PRAGMAs (Phase 5)
Στο `Library::setup` (stay): `PRAGMA cache_size = -64000; PRAGMA mmap_size = 268435456; PRAGMA temp_store = MEMORY;`

### 3.5 Scroll covers fix
- `Art::peek` (`crates/app/src/art.rs`): lookup μόνο, κανένα request.
- `fill_rows` χρησιμοποιεί `peek` (όχι `get` για κάθε σειρά) — σταμάτησε το flood covari-αιτημάτων στον background thread.
- `poll_art` (`browser/streams.rs`): μόνο visible range + μικρό περιθώριο· patch μόνο σειρών που όντως δεν έχουν cover.

### 3.6 Background tag writes (+Cleanup batch +flush)
- **`TagWrites`** (`browser/info.rs`): ουρά με thread «tag-writer», debounce 400ms με coalescing ανά path, `left()` counter (AtomicUsize) για progress. `push(path, id, fields)`.
- Το info edit εφαρμόζει στη DB αμέσως, γράφει στο αρχείο ασύγχρονα και κάνει `update_track` patch στη σειρά αντί full rebuild.
- `Browser.tag_write_done: Option<String>` + progress στο `poll_tag_writes`: «Writing tags to the files… N to go» στο health_status, αποκατάσταση τελικού μηνύματος όταν αδειάζει η ουρά.
- Cleanup batch (`set_fields` → `(logged, unwritten, queued)`, `make_changes`, `undo_tag_changes`) περνάει από την ίδια ουρά.
- **Flush on quit**: `TagMsg::Flush` — το shutdown step «writing tags to their files» στο main.rs καλεί `flush_tag_writes()` (30s timeout) ώστε τίποτα να μη χάνεται σε debounce.

### 3.7 Preview play/stop toggle + Shift+Arrow
- Preview: το play button κάνει πλήρες stop με 2ο πάτημα (`preview_toggle` → `engine.preview(None,false)`), ΔΕΝ σταματάει όταν αλλάζεις track (`info_switched` χωρίς το παλιό stop). 3ο πάτημα: ξανά από την αρχή.
- Shift+↑/↓: στο `library_tracks.slint` key-pressed, πριν το reject — καλεί το υπάρχον `extend(next, false)` (anchor-based range). Ctrl+Shift ΔΕΝ περιλαμβάνεται.

### 3.8 Residuals (fa3a724)
- `tags_rollup` cache (`Cell<Option<usize>>` σε Browser): `tags_to_roll_up()` μία φορά, invalidation σε `invalidate_health_cache`, `update_health_track`, `push_track`, info_edit.
- `fill_waves` retain μέσω `patch_built` (χωρίς να χτίζει σειρές).

### 3.9 Batch 0.9.9 (items 1–6, SMALL_PLAN)
1. **Delete HQ stems** στο track menu για επιλεγμένα tracks: `delete-stems` callback (library_state.slint + MenuLine trash στο library_menus.slint), handler `delete_hq_stems` στο `browser/stem_files.rs` (chosen_tracks, skip streamed, status με MB), engine `cache::remove_stems` (returns bytes freed) στο `crates/engine/src/cache.rs`.
2. **write_cover στο background**: νέο `TagMsg::Cover`/`TagOutcome::Cover` στην ουρά TagWrites (`browser/info.rs`) — άμεση εγγραφή στο writer thread, optimistic UI στο keep_cover, post-steps (adopt/save_info/cover_scan) στο `cover_written` κατά το poll. Flush στο quit το καλύπτει.
3. **Search clear κρατάει current track**: `poll_search` (browser/rows.rs) — κενό νέο κείμενο + προηγούμενο μη-κενό → `refresh_rows_keeping_current()`.
4. **Visual page**: (Α) `sidecar::install()` γράφει `output_audio_mode="visual"` αν unset (ποτέ override stored "modern"). (Β) Transition chips σε δύο γραμμές: keys `output_visual_transition_a/b` (sidecar.rs), δύο PrefItem στο prefs.rs (4 / 3+Random), δύο arms στο prefs/events.rs → ίδιο TRANSITION setting.
5. **Karaoke κενή οθόνη**: `screen()` (browser/lyrics/karaoke.rs) — τρέχουσα γραμμή spacer/κενή ή πριν πρώτη → κενή οθόνη εκτός count-in 4 beats· tests ενημερωμένα.
6. **Levels sync για visuals (sidecar)**: το openDJ στέλνει `/opendj/levels` ~30Hz από το stored analysis waveform του master deck (RMS bins, θέση αναπαραγωγής) — engine `Waveform::bands_at` (track.rs), follower στο `osc_events.rs`; στο openVJ: DjEvent::Levels + DjState levels (openvj-core/opendj.rs), parse στο openvj-app/osc.rs, σύνθεση ModInputs στο app.rs update_audio όταν δεν υπάρχει audio input (Follower έγινε pub στο openvj-audio). Stale >250ms → μηδέν (decay). Standalone με πραγματική είσοδο: αμετάβλητη.

### 3.10 Startup re-scan fixes + Full rescan (batch-2)
- **[startup-log]**: `eprintln!` γραμμές (καταλήγουν στο `opendj.log`): sync known stamps/tags read/unchanged (`main.rs` sync_library), covers/sounds reused vs queued + λόγοι (`browser/health.rs` refresh_health), saves (`poll_covers`/`poll_sounds`), dupes elapsed, check_missing timing (`library_api.rs`).
- **Stamp convergence**: tracks με covers/sounds stamp ≠ `tracks.file_mtime` (2781 από import source='file', DB stamp παγωμένο 2025) force-included στο sync (`Library::stamp_mismatches()` στο library lib.rs + block στο `sync_library` μετά το walk, gated `known.is_some()`) → read_track → sync_batch γράφει το σωστό stamp → τα queues αδειάζουν μόνιμα.
- **Dupe persistence**: πίνακες `dupe_facts`/`dupe_same` (HEALTH_SCHEMA, library health.rs) + `dupe_facts()`/`save_dupe_facts()`/`dupe_same()`/`save_dupe_same()` με mtime· app `dupe_scan.rs` Found κρατά mtimes + pending queues, `seed()`/`drain_pending()`· `poll_dupe_files` (health.rs) κάνει lazy seed μία φορά (validate vs `db.file_stamps()`), σώζει arrivals· πεδίο `dupe_seeded` (browser.rs/install.rs).
- **Full rescan** (Settings → Library → «Full rescan…»): `sync_library(..., full=true)` → known=None (πλήρες scan+tags) και μετά το sync `db.clear_health_records()` (DELETE covers/sounds/dupe_facts/dupe_same) → τα Health queues ξαναχτίζονται από το μηδέν. Plumbing: `full_rescan` callback (prefs.rs field/ctor/store, main.rs install κλείνει ξεχωριστά path/tx), `"full-rescan"` arm (prefs/events.rs), BUTTON row `library_general` (prefs/library.rs). `!full` guards στο unchanged early-return.
- **Batch-2 fixes (openVJ + karaoke)**: sidecar overlay κενή πριν την πρώτη timed γραμμή (app.rs else-branch) και σύνθεση spectrum από τα OSC levels στο `update_audio` (array targets + interp bins) ώστε να αντιδρούν και οι spectrum-driven generators.

## 4. Drive letter αλλαγή (E: → άλλο γράμμα) — ΔΕΝ έγινε κώδικας (συνειδητή απόφαση)

- Η DB αποθηκεύει full paths με γράμμα (`tracks.path`)· ratings/cues/playlists κλειδώνουν σε track **id**, οπότε αν αλλάξει γράμμα η συλλογή ΔΕΝ χάνεται — απλώς εμφανίζεται missing.
- **Κίνδυνος**: αν ο χρήστης αλλάξει φάκελο στα Settings και κάνει rescan **πριν** το relink, δημιουργούνται διπλά (παλιά E: rows με ratings + καινούργια F: rows χωρίς).
- **Σωστή σειρά**: Health → Missing → Auto-fix (ή «Find in folder» με το νέο path) **πριν** από οποιοδήποτε rescan/αλλαγή φακέλου. Το relink υπάρχει ήδη (`crates/library/src/relocate.rs` + `browser/health.rs`), αλλά σαρώνει μόνο τους αποθηκευμένους roots — γι' αυτό με αλλαγμένο γράμμα θέλει το manual «Find in folder».
- Άμεση πρόληψη χωρίς κώδικα: σταθερό γράμμα στο USB HDD από Disk Management.

## 5. Διαδικασία επανεφαρμογής σε νέο upstream (σημαντικό!)

1. **Import**: φρέσκο snapshot upstream → orphan import repo → push στο Forgejo ως branch `upstream-Χ.Y` (π.χ. `upstream-0.9.9` = 62d68ff). ΠΟΤΕ απευθείας πάνω στο main.
2. **Clone**: τοπικό clone (π.χ. `Temp\opencode\rebase099`), branch `rebase-X-trial` από το `upstream-Χ.Y`. Δομή δέντρου: όλα κάτω από `opendj-main/` + `openvj-main/` + root docs (FORK_PLAN.md κ.λπ.).
3. **Κατηγοριοποίηση αρχείων**: `git diff --name-status <βάση> <δικό-μας-HEAD>` (βάση = τελευταίο upstream commit που περιέχει τα fork commits, π.χ. d38cf2b). Overlap = αρχεία που άλλαξαν και στις δύο πλευρές. **ΠΡΟΣΟΖΗ**: τα fork commits M1–M4 και τα παλιά (ενότητα 2) ζουν σε αρχεία που ΔΕΝ άλλαξαν από εμάς μετά τη βάση — το 3-way merge τα διαγράφει σιωπηλά. Γι' αυτό:
4. **3-way merge ανά αρχείο** για τα overlap: base = έκδοση βάσης, ours = δική μας, theirs = upstream. Εξαγωγή **byte-exact** με `cmd /c "git show <rev>:<path> > file"` (ΠΟΤΕ PowerShell `>` — καταστρέφει binaries/encoding). `git merge-file cur base other`.
5. **Wholesale copy** για ours-only αρχεία (π.χ. art.rs, files_tree.rs, streams.rs, tag_health.rs, engine scan.rs, sidecar.rs).
6. **Graft fork hunks** σε αρχεία που το upstream ξανάγραψε (osc.rs, osc_events.rs, prefs trio, karaoke.rs/.slint, osc crate lib.rs, engine.rs xfader_gains) — τα diffs βάση→δικό-μας δείχνουν ακριβώς τα hunks.
7. **Patch τα παλιά fork commits** (ενότητα 2): `cmd /c "git show <commit> > rb.patch"` + `git apply --3way`. **Αυτό το βήμα ξέχασα στο 0.9.9 trial** — να γίνεται ΠΡΙΝ το compile, όχι μετά.
8. **Marker audit**: grep counts ours vs trial για `sidecar::`, `TrackRowsModel`, `HealthCache`, `scan_changed`, `TagWrites`, `poll_search`, `flush_tag_writes`, `greeklish`, `suggest-hover-count`, `WrongEncoding`, `ExportCrateTracks`, `xfade_glide`, `on_move_to_folder` — σε ΟΛΑ τα αρχεία, όχι μόνο τα 20 perf.
9. **cargo check** (script τύπου check099.cmd: vcvars64 + Strawberry Perl στο PATH + ASIO INCLUDE/CPAL_ASIO_DIR + CARGO_TARGET_DIR + RUST_MIN_STACK). Διορθώνεις compile errors επαναληπτικά.
10. **GitHub**: orphan snapshot του trial δέντρου + root `.github/workflows/build-windows.yml` → force-push στο `taxiarchis75/openDj_Vj_Fork` → CI release build (~75min).
11. **Δοκιμή χρήστη** στη πραγματική βιβλιοθήκη (~35k): startup, search, Health, Files, Visual sidecar, karaoke.
12. **Μόνο αν περάσει**: το trial γίνεται το νέο Forgejo main (επισήμανση: τα histories είναι άσχετα/orphan — θέλει απόφαση merge vs force, με τον χρήστη).

Γνωστές αποκλίσεις στο 0.9.9 trial (να θυμόμαστε):
- Το fork feature «stage change δημιουργεί crate list» **επαναφέρθηκε** πάνω στο νέο API (το upstream 0.9.9 αφαίρεσε τα triage-crate subfolders· το `triage_crate()` στο staging.rs βρίσκει το crate από το path τοπικά).
- Visual page id = 29 (το upstream πήρε το 15 για Vinyl/DVS — μένει ανέπαφη).
- Το osc_events.rs αντιγράφηκε wholesale από εμάς (χάθηκαν upstream test asserts — ασήμαντο).
- `bundle-windows.ps1` (fork έκδοση για packaging) μένει ΜΟΝΟ στο misty-river — το packaging γίνεται τοπικά στο λάπτοπ.

## 6. Build περιβάλλον (quirks)

- **Τοπικό full build ΑΔΥΝΑΤΟ** στο λάπτοπ 8GB (opendj-ui generated Slint code → rustc-LLVM OOM ακόμη και -j1/opt0/cgu1). Builds ΜΟΝΟ μέσω GitHub Actions (windows-latest 16GB). Τοπικά μόνο `cargo check`.
- Scripts στο `Temp\opencode\`: `check-phase3.cmd` (misty-river), `check099.cmd` (trial). ΠΕΡΙΕΧΟΥΝ: vcvars64, Strawberry Perl portable στο PATH (αλλιώς το vendored openssl-sys σπάει με το cygwin perl του Git), ASIO SDK 2.3.4 (`Temp\asio_sdk`, zip από steinberg.net) με INCLUDE + CPAL_ASIO_DIR, `CARGO_TARGET_DIR=C:\Users\Hp_Elitebook\ojd-target`, `CARGO_INCREMENTAL=false`, `RUST_MIN_STACK=268435456`.
- Το env `CARGO_PROFILE_FAST_PACKAGE_OPENDJ_UI_CODEGEN_UNITS=16` ΔΕΝ πιάνει στο first-party opendj-ui — χρειάζεται `--config "profile.X.package.opendj-ui...."`.
- CI workflow: root `.github/workflows/build-windows.yml` στο mirror repo (2 parallel jobs: opendj release exes + openvj). Release build με `--config "profile.release.package.opendj-ui.opt-level=1"`.
- **ΠΟΤΕ μη διαγράφεις** `Temp\opencode` (perl, asio_sdk, mirrors, rebase099, scripts, logs) — ξαναδημιουργία από το μηδέν κοστίζει ώρες.
- App clippy/tests δεν τρέχουν τοπικά (θέλουν ~16.5GB RAM).
- **Έκδοση ΔΙΚΙΑ μας (από 1.0.0, 2026-12-22)**: `[workspace.package] version` στο `opendj-main/Cargo.toml` + το version του `opendj-library` path-dep σε `crates/app/Cargo.toml` (πρέπει να ταιριάζουν· το `Cargo.lock` ανανεώνεται αυτόματα στο πρώτο check/build). Η splash/About παίρνουν το `CARGO_PKG_VERSION` μέσω `version_and_badge()` (splash.rs): καθαρό `1.0.0` → αριθμός χωρίς badge (κανένα «Dev»). Από εδώ και πέρα κάθε αλλαγή ανεβάζει την έκδοση (1.0.0 → 1.0.1 μικρές διορθώσεις, 1.1.0 νέες λειτουργίες — συμφωνία με τον χρήστη να αποφασίζεται ανά batch). Το openVJ έχει δική του έκδοση (0.2.0, δεν αλλάζει μαζί).
