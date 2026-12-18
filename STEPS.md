# STEPS — Τι κάναμε βήμα-βήμα (fork OpenDJ + openVJ sidecar)

> Καταγραφή όλων των βημάτων από την έναρξη, ώστε να ξέρουμε ακριβώς τι έγινε.
> Σχεδιασμός / αποφάσεις: `FORK_PLAN.md`. Στόχος: HP EliteBook 855 G7
> (Ryzen 4000, integrated AMD Radeon/Vega, 8 GB shared RAM), Windows 10/11 64-bit,
> σύνολο RAM+VRAM < 3,5 GB, χωρίς audio compromises.

Repo: http://100.96.183.2:3000/taxbak/OpenDj_VJ_0.9.7.git (branch `main`)
Δομή: workspace root περιέχει `opendj-main/` (openDJ) και `openvj-main/openvj-main/` (openVJ), όπως ήταν τα originals.

---

## 0. Εξερεύνηση (πριν από κάθε κώδικα)

1. Διαβάστηκε το `AGENT_BRIEF.md` (αρχικά 0 bytes, μετά συμπληρώθηκε από τον χειριστή).
2. Πλήρης χαρτογράφηση και των δύο codebases (3 παράλληλες έρευνες):
   - openDJ: Karaoke window (`crates/app/ui/karaoke.slint` + `browser/lyrics/karaoke.rs`),
     .lrc parser (`crates/engine/src/lyrics.rs`), OSC (`crates/osc` + `crates/app/src/osc_events.rs`),
     lifecycle (`main.rs` run/shutdown), subprocess precedent (plugin-host).
   - openVJ: όλα τα crates (core/audio/media/render/resolume/app), OSC port 9000,
     FFmpeg decode, wgpu render targets.
3. Κρίσιμα ευρήματα:
   - openDJ δεν είχε κανένα video/Spout/SetParent κώδικα· το karaoke window ήταν 2ο Slint window με opaque background.
   - openVJ δεν είχε headless mode, ούτε Spout sender (μόνο Syphon σε macOS), FFmpeg decode μόνο CPU (Windows), HW μόνο VideoToolbox (macOS).
   - Κανένα `/opendj/...` OSC namespace· τα `/deck/N/...` events δεν έστελναν path/duration.

## 1. Αποφάσεις σχεδιασμού (κλειδωμένες με τον χειριστή)

| # | Απόφαση |
|---|---|
| 1 | Γέφυρα **Spout** (staging path πρώτα — αξιόπιστο· zero-copy μόνο αν το spike αποδείξει όφελος στο 855 G7). SetParent μόνο ως έσχατη λύση. |
| 2 | Εσωτερική ανάλυση **720p default**, cap **1080p** (όχι 4K render targets/Spout textures). |
| 3 | Video decks v1: μόνο **mp4/m4v H.264**. |
| 4 | Sidecar **default ON** + force τοπικού OSC `127.0.0.1:9000` όσο είναι on. |
| 5 | Hidden `--sidecar` window v1, με μετρήσιμο Gate G2 στο τέλος M2 (αλλιώς true headless πριν το M3). |
| 6 | Audio-only: επιλογή **Visual** (καθαρό openVJ visual) **ή Modern** (cover αριστερά + ambient background + τίτλος/καλλιτέχνης) — ποτέ και τα δύο· επιλογή στα settings. |

UX (όπως το ζήτησε ο χειριστής): mix από τα decks του openDJ (audio, karaoke, video) με έξοδο εικόνας από **ένα** παράθυρο. Αν παίζει audio → cover/τίτλος/καλλιτέχνης ή visual· crossfade/transitions αλλάζουν σε karaoke ή video.

## 2. M1 — Windows builds + spikes (Gate G1)

### 2.1 Toolchain επαληθεύτηκε στο 855 G7
- rustc/cargo 1.100.0 x86_64-pc-windows-msvc, CMake 3.29.2, FFmpeg 9.0.2-full_build (Gyan) με `--enable-d3d11va` (επιβεβαιωμένο: `-hwaccels` περιλαμβάνει d3d11va/dxva2/d3d12va/amf).
- **Παγίδα #1:** `cl/link` δεν είναι στο PATH χωρίς vcvars64. Όλα τα cargo τρέχουν μέσα σε: `call "...\VC\Auxiliary\Build\vcvars64.bat"`.
- **Παγίδα #2:** το βαθύ workspace path σπάει το MSBuild του rusty_link (MAX_PATH >260). Λύση: σύντομο `CARGO_TARGET_DIR` — `C:\Users\Hp_Elitebook\ojv-target` (openVJ) και `...\ojd-target` (openDJ).

### 2.2 αλλαγές openVJ (μόνο `openvj-main/openvj-main/`)
1. `crates/openvj-media/src/lib.rs` — **FFmpeg D3D11VA** στα Windows: `-hwaccel d3d11va -hwaccel_output_format d3d11` + φίλτρο `hwdownload,format=nv12,scale=W:H,format=rgba` (macOS VideoToolbox και explicit decoders DXV/HAP αμετάβλητα· opt-out με `OPENVJ_NO_HWACCEL`).
2. `crates/openvj-render/src/lib.rs` — **clamp 1080p**: `MAX_WIDTH=1920/MAX_HEIGHT=1080` + `clamped_size()` (aspect-preserving, ποτέ upscale) στο `Engine::resize()` + unit test.
3. `crates/openvj-app/Cargo.toml` — dependency `spout2-rs 0.1.1` (features `dx`, μόνο Windows· vendored Spout2 SDK 2.007.017).
4. **Νέο** `crates/openvj-app/src/spout_out.rs` — Spout sender (καθρέφτης του `syphon_out.rs`): δημιουργεί `Sender` στο πρώτο frame, `set_format(87)` (DXGI_FORMAT_B8G8R8A8_UNORM), δημοσιεύει με `send_image` από `Engine::read_target()` (BGRA staging path). No-op εκτός Windows (δεν πειράζει το macOS Syphon)· opt-out `OPENVJ_NO_SPOUT`.
5. **Νέο παράδειγμα** `crates/openvj-app/examples/spout_probe.rs` — sender/receiver probe για το spike.

### 2.3 Gate G1 — αποτελέσματα
- **Spout probe PASS** (δύο διεργασίες, 1280×720, moved gradient): ~625 changed frames / 20s.
  - **Παγίδα #3 (κρίσιμη):** ο canonical receiver loop ΔΕΝ πρέπει να καλεί ποτέ `receive()` (ReceiveTexture): καταναλώνει το update flag χωρίς να φτιάχνει staging textures → `receive_image` επιστρέφει false για πάντα. Σωστό loop: `receive_image` **κάθε iteration** (ακόμα και με size 0,0 — εκεί γίνεται το sender discovery) + `is_updated()` για το μέγεθος.
- **FFmpeg benchmark** (5s clip, 720p→RGBA, idle): SW CPU 1.77s vs HW D3D11VA 1.55s (−12%)· το HW decode ενεργοποιείται στην AMD (`pix_fmt: d3d11` στα logs). Το wall-time σε κοντό κλιπ κυριαρχείται από startup/driver overhead — επανάληψη με μεγάλα κλιπ στο M3.
- Baseline: `cargo check` openVJ και openDJ πέρασαν πριν τις αλλαγές.

### 2.4 Git
- Δημιουργήθηκε root repo στο workspace root, remote `http://100.96.183.2:3000/taxbak/OpenDj_VJ_0.9.7.git`, root `.gitignore` (`**/target/`, `dist/`…).
- Commit `8942e68` "Initial fork: opendj + openvj unified app (FORK_PLAN, M1 Windows spikes)" — pushed.

## 3. M2 — Sidecar lifecycle + Spout bridge (Gate G2)

### 3.1 openVJ side
1. **Νέο** `crates/openvj-app/src/sidecar.rs`: parse `--sidecar` / `--internal-res 720|1080` από τα args· φόρτωση composition από `%APPDATA%\openVJ\sidecar.json` (fallback: δίπλα στο exe), αλλιώς demo composition· clamp στο internal res.
2. `main.rs`: σε sidecar mode — φορτώνει το sidecar composition, **δεν** κάνει ποτέ `ui.show()` (παράθυρα κρυφά), παρακάμπτει το κανονικό demo autoplay (κάνει μόνο `column_clicked(0)` όταν δεν υπάρχει sidecar.json, ώστε να υπάρχει κινούμενη εικόνα για το Output), παρακάμπτει `sync()`/redraws προς τα κρυφά παράθυρα.
3. `app.rs`: πεδίο `sidecar: bool` + `set_sidecar()` (κάνει και `set_opendj(true)` — το OSC listener για openDJ είναι πάντα on σε sidecar). Το frame loop συνεχίζει να κάνει render + Spout publish.

### 3.2 openDJ side
1. **Νέο** `crates/app/src/sidecar.rs` — supervisor:
   - Ενώνει το αδελφό `openvj.exe` (ίδιο pattern με το `plugin_helper()` του engine)· spawn με `CREATE_NO_WINDOW`, args `--sidecar --internal-res 720|1080`.
   - **Job Object** (`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`): αν πεθάνει το openDJ (ακόμα και με TerminateProcess από το watchdog), το openVJ σκοτώνεται — ποτέ ορφανό.
   - `stop()` = kill+wait (καλείται και στο shutdown)· `Drop` = stop.
   - **Receiver thread** (Spout, canonical loop από το M1): δημοσιεύει το τελευταίο frame (BGRA→RGBA swap) σε κοινό slot με sequence number.
   - Keys settings: `sidecar_enabled` (default ON), `vj_internal_res`, `output_window_auto`, `output_audio_mode`, `output_ambient_level` (τα 3 τελευταία για M4).
2. `main.rs`: `sidecar::install()` αμέσως μετά το `osc::install()`· στο shutdown, πρώτο `quit.step('stopping the VJ sidecar', sidecar::stop)`.
3. `osc.rs`: όταν το sidecar είναι on, το `config()` επιστρέφει πάντα τοπικό OSC (127.0.0.1:9000) ακόμα κι αν το γενικό OSC switch είναι off (απόφαση #4)· τα user targets διατηρούνται μόνο όταν το OSC switch είναι επίσης on.
4. `ui/karaoke.slint`: το KaraokeWindow έγινε Output Window — πρώτο παιδί η εικόνα Spout (`vj-frame` + `vj-opacity`), από πάνω cover/στίχοι (κενό image = τίποτα δεν ζωγραφίζεται).
5. `browser/lyrics/karaoke.rs`: στο `poll_karaoke`, αν άλλαξε το sequence, βάζει το frame στο `vj-frame` (`Image::from_rgba8`) + `request_redraw()`.
   - *Απόκλιση από το plan:* CPU `Image::from_rgba8` αντί για persistent wgpu texture — ο Browser δεν έχει device/queue (ζουν στο main.rs notifier)· το wgpu texture είναι M4 optimization.
6. Prefs: switch **"VJ visuals (openVJ sidecar)"** στο CONTROLLERS page (δίπλα στο OSC), immediate apply (`sidecar::apply()` + `osc::apply()`).
7. `Cargo.toml`: `spout2-rs` (windows-only, dx) + `windows-sys` feature `Win32_System_JobObjects`.
8. `scripts/bundle-windows.ps1`: αντιγράφει το `openvj.exe` δίπλα στο `openDJ.exe` στο dist (και το υπογράφει).

### 3.3 Παγίδες που βρέθηκαν και λύθηκαν στο M2
- **Build OOM στο opendj-ui:** το τεράστιο generated Slint lib με `-C codegen-units=256` έσκαγε (LLVM out of memory) ακόμα και σειριακά. Λύση που δούλεψε: `CARGO_PROFILE_FAST_PACKAGE_OPENDJ_UI_CODEGEN_UNITS=16` + `CARGO_INCREMENTAL=0` + `RUST_MIN_STACK=268435456` (256 MB) + `-j 2`. **Όλα τα opendj builds χρειάζονται αυτό το recipe.**
- **Probe name bug:** το probe receiver άκουγε `'openVJ-spike'` ενώ η εφαρμογή δημοσιεύει `'openVJ'` — ο sender ήταν πάντα υγιής. Το probe τώρα διαβάζει `SPIKE_NAME`.
- **Χαμένο stderr:** το openDJ.exe είναι GUI subsystem (PE subsystem=2)· τα eprintln χάνονται με Start-Process redirect → χρησιμοποιήθηκε προσωρινό file log για τη διάγνωση (αφαιρέθηκε μετά). Τα προσωρινά diag logs και στις δύο πλευρές αφαιρέθηκαν πριν το τελικό build· έμεινε μόνο το `set_format(87)`.

### 3.4 Gate G2 — αποτελέσματα (staging: `%TEMP%\opencode\g2\`)
- Builds: openVJ release + openDJ fast πέρασαν· `cargo check` και στα δύο πέρασαν· clippy καθαρό (εκτός από το σκόπιμα dead_code SpoutOutput API, mirror του SyphonOutput).
- Supervisor: spawn του παιδιού `openvj.exe --sidecar --internal-res 720` ✓
- Κρυφό: και τα 3 Slint windows `Visible=False` ✓ (το hidden `--sidecar` αρκεί — **δεν** χρειάζεται true headless πριν το M3)
- RAM: openDJ ~1,08 GB + openVJ ~0,42 GB ≈ **1,5 GB σύνολο** (budget 3,5 GB) ✓
- Receiver: frames δημοσιεύονται στο pair (αποδεδειγμένο με file log) ✓
- Shutdown: graceful close του openDJ → **κανένα ορφανό** openVJ ✓
- CPU openDJ ~145% κατά το μακρύ pair test — σημειώθηκε ως watch item για M4.
- **Οπτικός έλεγχος χειριστή: ΠΕΡΑΣΕ** — τρέχοντας το staging `openDJ.exe` και πατώντας το κουμπί **Karaoke**, το Output window δείχνει το κινούμενο openVJ visual.

### 3.5 Git
- Commit `d011b9b` "M2: sidecar lifecycle + Spout bridge (Gate G2 PASS)" (17 files, +653/−21) — pushed.

## 4. Πώς τρέχει / πώς γίνεται οπτικός έλεγχος (τώρα, M2)

1. Φάκελος: `C:\Users\Hp_Elitebook\AppData\Local\Temp\opencode\g2\` περιέχει `openDJ.exe`, `openvj.exe`, `dxcompiler.dll`, `dxil.dll`.
2. Τρέξε το **`openDJ.exe`** από εκεί (το sidecar εντοπίζει το `openvj.exe` δίπλα του και το ξεκινά μόνο του, κρυφά).
3. Στο UI του openDJ πάτα το κουμπί **Karaoke** (lyrics panel, ή τα αντίστοιχα toggles σε now-playing/main, ή το menu item) → ανοίγει το Output/Karaoke window fullscreen με το openVJ visual στο background.
4. Κλείνοντας το openDJ, το openVJ τερματίζεται καθαρά μαζί του.

## 5. M3 — ολοκληρώθηκε (λεπτομέρειες στο §7)

- OSC extensions και στις δύο πλευρές:
  - openDJ εκπέμπει: `/opendj/deck/{1,2}/load` (path), state (position σε δευτερόλεπτα, signed rate, play/paused, pitch), `/opendj/mixer/crossfader` gains — με πηγές `VisualPositions` + `xfader_gains()` (τα υπάρχοντα generic controls δεν φτάνουν: playposition 0..1 χωρίς path, speed χωρίς πρόσημο).
  - openVJ καταναλώνει: `comp.bpm` + BeatClock anchor (beat phase), load/play/seek/rate κλιπ για Deck1/2, crossfader A/B blending.
- Frame-accurate κλείδωμα βίντεο στα decks (pitch, reverse, scratch), και τα 3 σενάρια: audio-only visual, karaoke, video.

## 6. Build recipes (σημαντικό — μην τα ξαναψάξεις)

Και τα δύο: cargo **μόνο** μέσα σε vcvars64 shell, σύντομο `CARGO_TARGET_DIR`.

- openVJ: `CARGO_TARGET_DIR=C:\Users\Hp_Elitebook\ojv-target`, `cargo build --release -p openvj-app`
- openDJ: `CARGO_TARGET_DIR=C:\Users\Hp_Elitebook\ojd-target` + `RUST_MIN_STACK=268435456` + `CARGO_INCREMENTAL=0` + `CARGO_PROFILE_FAST_PACKAGE_OPENDJ_UI_CODEGEN_UNITS=16`, `cargo build --profile fast -p opendj -j 2`
- Πάντα `cargo fmt` + `cargo clippy` + `cargo check` ανά crate που αλλάζει (AGENTS του openDJ). Χωρίς pipes του PowerShell μέσα στο `cmd /c` (σπάνε).

## 7. M3 — OSC contract + deck sync (ολοκληρώθηκε)

1. **openDJ εκπομπή** (στον υπάρχοντα 200 Hz follower `osc_events.rs`, ~30 Hz throttle): `/opendj/deck/<n>/load` `[path, duration, bpm, first_beat]` σε load/unload (κενό path στο unload), `/opendj/deck/<n>/state` `[seconds, signed speed, playing]` από το `VisualPositions` (περιλαμβάνει scratch), `/opendj/mixer/crossfader` `[x, gains…]` με τα πραγματικά `xfader_gains` του engine (curve/reverse/cut-in/orientation — η συνάρτηση έγινε `pub`).
2. **openVJ κατανάλωση**: `DjState` κρατά per-deck load/state + xfade gains. Το sidecar δημιουργεί δύο deck layers («Deck 1/2») στην κορυφή: mp4/m4v → video clip με anchor reset κάθε frame στη θέση του deck (frame-accurate: pitch/cue/scratch/pause), opacity = xfader gain· audio deck → κενό layer (φαίνεται το visual από κάτω). Το tempo του sidecar παίρνει BPM + beat phase από το master deck.
3. **Bug που βρέθηκε στο live gate**: το per-frame re-anchor έκανε το `decoders.retain` (`update_videos`) να πετάει και να ξανανοίγει τον FFmpeg decoder κάθε frame → το deck clip φαινόταν σχεδόν στατικό. Διόρθωση: οι deck decoders εξαιρούνται από τον έλεγχο `started_at` στο retain και κάνουν εσωτερικό seek (changed frames στο τεστ: 45 → 439).
4. **Παγίδες**: (α) τα dev-profile builds του openDJ κάνουν OOM στο opendj-ui πάνω σε αυτό το μηχάνημα — τα tests τρέχουν με `--profile fast` (χρησιμοποιεί τα ήδη χτισμένα fast artifacts· το φίλτρο πρέπει να είναι όνομα test π.χ. `a_load`, όχι το module `osc_events`, αλλιώς «0 tests» στο lib binary)· (β) το `OPENVJ_SNAPSHOT` τραβά screenshot του κρυφού window και τερματίζει το process — δεν χρησιμεύει για sidecar gate.
5. **Live gate (πέρασε, στο 855 G7)**: fake-DJ sim `examples/dj_sim.rs` (bind :9000, απαντά στο `/subscribe`, στέλνει load/state/xfade) + standalone sidecar + Spout receiver (`spout_probe`/`spout_save` examples): το mp4 φορτώθηκε στο Deck 1 layer, αποκωδικοποιήθηκε (D3D11VA) και αποδόθηκε — επιβεβαιώθηκε pixel-proof από αποθηκευμένο frame (χρωματικές μπάρες testsrc2). Tests: openvj-core 6/6, openvj-app osc 5/5, opendj osc_events 5/5· clippy καθαρό στα δικά μας αρχεία.
6. **Χειροκίνητος έλεγχος χειριστή**: τρέξε `C:\Users\Hp_Elitebook\AppData\Local\Temp\opencode\g2\openDJ.exe`, φόρτωσε mp4 σε deck, πάτα play, άνοιξε το Output με το κουμπί **Karaoke** — το βίντεο ακολουθεί θέση/ταχύτητα/crossfader του deck. Audio-only track → το visual μένει από πίσω· karaoke (.lrc) → lyrics πάνω από το visual (το πλήρες state machine εικόνων είναι M4).
7. Επόμενο: **M4** (ενοποίηση transitions/μνήμη/αποδοχή: Modern vs Visual state machine, ambient cover, release textures σε unload, τελικό dist layout) — με έγκριση χειριστή.

## 8. Freeze fix + μεταφορά Output στο openVJ (ολοκληρώθηκε)

1. **Σύμπτωμα:** όποιο window δεν είναι focused παγώνει (main UI opendj ↔ Karaoke TV), αμφίδρομα, με οποιοδήποτε περιεχόμενο deck. Το Extend επιβεβαιώθηκε — δεν ήταν duplicate displays.
2. **Διάγνωση poll:** με προσωρινό TEMP-DIAG file log (sidecar diag_log + recv seq/120 + poll tick/30 + BeforeRendering counters · αφαιρέθηκε στο τέλος): το receiver ήταν υγιές πάντα (~72fps)· ο 16ms Slint timer δένεται σε per-window timer list και τρέχει 47–170ms/tick ανάλογα με το focus. **Διόρθωση:** heartbeat thread → `invoke_from_event_loop` + thread_local dispatch με dedupe 14ms στο UI thread + απευθείας winit `request_redraw` κάθε tick. Ο ρυθμός ομαλοποιήθηκε (~0.48s/30 ticks παντού).
3. **Απομένων πρόβλημα:** τα draws του inactive Slint window καταρρέουν (BeforeRendering πλατό ~5/s → σταματά) ακόμα και με απευθείας winit redraw κάθε tick. Το winit-Windows δεν εκπέμπει ποτέ `WindowEvent::Occluded`· το bottleneck είναι η παράδοση draws του Slint adapter, όχι ο poll ούτε το receiver.
4. **Overlay απόπειρα (εγκαταλείφθηκε):** dedicated raw-winit παράθυρο κάτω από transparent karaoke window (Slint `video-behind`). Το transparency δούλεψε (πρώτο frame ορατό) αλλά μετά μόνιμο Occluded — το karaoke window καλύπτει ακριβώς το overlay (ακόμα και με 4px inset). Ο κώδικας έμεινε dormant στο `sidecar.rs`.
5. **Τελική λύση (επιλογή χειριστή):** το Output window μεταφέρθηκε στο openVJ — ένα μόνο παράθυρο εξόδου.
   - openDJ: ο follower εκπέμπει lyrics doc (`/opendj/deck/N/lyrics/begin|line|end|clear` με word-times σε JSON), cover (temp PPM από `Track.cover`, P6 χειροποίητο), `/opendj/output`, `/opendj/mode` — μόνο όταν το sidecar είναι enabled. Το κουμπί Karaoke με sidecar on δεν ανοίγει τοπικό παράθυρο (fallback τοπικό μόνο με sidecar off).
   - openVJ: `DjState` επεκτάθηκε (lyrics/cover/output_visible/mode)· OutputWindow overlay (cover/τίτλος/καλλιτέχνης/στίχοι με γραμμή προόδου)· Spout disabled σε sidecar· heartbeat invokes. **Bug που βρέθηκε:** το πρώτο OutputWindow δεν καλούνταν ποτέ `show()` σε sidecar (το `show()` υπήρχε μόνο στον standalone toggle handler) — τώρα δείχνεται/κρύβεται στο `sync_screen_outputs`.
6. **Επαλήθευση (χειριστής, 2 runs + final sanity σε clean build):** audio→visuals· video παίζει σωστά (μικρή καθυστέρηση στο seek από το waveform — αποδεκτή, από τα 30Hz state msgs)· karaoke→visuals+στίχοι από κάτω. Καμία παύση στην TV με εναλλαγή focus. Το main του openDJ μπορεί ακόμα να παγώνει όσο η TV είναι focused (δευτερεύον, γνωστό).
7. **Παγίδες:** `settings::string` επιστρέφει String (όχι Option)· winit 0.30: `request_inner_size` (όχι set_outer_size), `dpi::Size`/`Position::Physical`, `MonitorHandle::position()` όχι Option· wgpu 30: `CurrentSurfaceTexture` enum + `queue.present()`· τα edit tools μερικές φορές λένε success χωρίς να γράψουν — πάντα grep-verify. Τα osc_events tests φιλτράρουν τα sidecar msgs (lyrics/cover/mode/output) στις assertions τους.
8. Επόμενο: **M4** — με έγκριση χειριστή.

## 9. M4 — ενοποίηση prefs/Modern/seek, μνήμη, αποδοχή (ολοκληρώθηκε)

1. **Prefs rows (opendj Settings → Controllers, sidecar section):** `sidecar_items()` πρόσθεσε SEGMENTED `output_audio_mode` [Visual, Modern] και (μόνο στο Modern) MENU `output_ambient_level` [0,20,40,70,100]· τα `picked()` arms γράφουν τα settings keys και ο υπάρχων follower edge-send (`/opendj/mode`) εφαρμόζει αμέσως — χωρίς restart, χωρίς νέο OSC. Ο ambient slider δεν υπάρχει ως kind στα prefs → MENU επίπεδα.
2. **Modern ambient glow (openVJ `main.slint` OutputWindow):** νέο full-screen `Image` με το cover στο 110% (`image-fit: ImageFit.cover`, opacity `0.55 × ambient`) κάτω από το tint. **Παγίδα:** το σκέτο `image-fit: cover` δεν κομπαιλάρει εδώ («Cannot convert image to ImageFit») γιατί το `cover` συγκρούεται με το property `root.cover` του component — πάντα qualified `ImageFit.cover` όταν υπάρχει property με το ίδιο όνομα.
3. **Seek-jump (opendj `osc_events.rs`):** `pos_seen` ανά deck· αν `|seconds − expected| > 1.0s` στέλνεται άμεσο `/opendj/deck/N/state` παρακάμπτοντας το `STATE_PERIOD` throttle για εκείνο το deck (το throttled block το παραλείπει για να μην διπλασιάσει).
4. **Καθαρισμός dormant overlay:** διεγράφη πλήρως το raw-winit overlay από το `sidecar.rs` (τρεντ/δομές/κλήσεις)· το `karaoke.rs` fallback επέστρεψε σε maximized borderless και το `karaoke.slint` σε solid φόντο (το `vj-frame` layer έμεινε για sidecar-off). Κανένα `OVERLAY_ON`/`video-behind` δεν έμεινε.
5. **Bundle:** `opendj-main/scripts/bundle-windows.ps1` αντιγράφει `ffmpeg.exe`+`ffprobe.exe` δίπλα στο `openvj.exe` (warning αν λείπουν). Δεν χρειάστηκε spawn env: το `tool_path()` του openvj-media ελέγχει ήδη `OPENVJ_FFMPEG_DIR` → exe dir → PATH. Στο μηχάνημα: WinGet Gyan FFmpeg στο `%LOCALAPPDATA%\Microsoft\WinGet\Packages\Gyan.FFmpeg_...\ffmpeg-9.0.2-full_build\bin`.
6. **Μνήμη — επαλήθευση κώδικα:** το `collect_garbage` (openvj-app) κρατά μόνο alive clips σε όλα τα maps + `engine.retain_clips(&alive)` (openvj-render) που ρίχνει τα GPU textures· το drop των entries απελευθερώνει textures και σκοτώνει τα decoder children.
7. **Μνήμη — scripted acceptance:** staging `%TEMP%\opencode\g2` (νέα `openDJ.exe` + `openvj.exe` + ffmpeg/ffprobe). **Παγίδα OSC injection:** το openVJ **δεν** ακούει στο 9000 — το 9000 είναι η θύρα του openDJ· το openVJ ακούει σε εφήμερη θύρα (`LINK_PORT=0`) και μαθαίνει αποστολέα από το subscribe του. Για injection: netstat UDP βρες τις θύρες του openVJ PID (5353 mDNS + εφήμερη) και στείλε εκεί (το sender filter δέχεται loopback IP από οποιαδήποτε θύρα — `is_local`). Αποτελέσματα (1080p clip, OSC load/play/seek/unload ×2): idle **891 MB** (openDJ 613 + openVJ 278)· PLAY κορυφή **1.208 MB** (ffmpeg +105 MB, openVJ 501 MB)· UNLOAD → ffmpeg τέλος, openVJ 392 MB· 2ος κύκλος ίδιος (499/393) → plateau allocator, **όχι leak**· κλείσιμο καθαρό, κανένα orphan. Στόχος <3.5 GB με μεγάλο περιθώριο ✔.
8. **Παγίδες build:** το `set "CARGO_PROFILE_FAST_PACKAGE_OPENDJ_UI_CODEGEN_UNITS=16"` μέσα σε `cmd /c '... && set ... && cargo ...'` **δεν** έπιασε (πήρε `codegen-units=256` → LLVM OOM στο opendj-ui)· αξιόπιστη μέθοδος: `$env:` στο PowerShell session πριν το cmd + επιβεβαίωση με `echo `%VAR%``. PowerShell: το `return $list` σε functions ξεδιπλώνει το enumerable — χρειάζεται `return ,$list`.
9. **Tests/builds:** ojv core `opendj` 6/6 · ojv app `osc` 5/5 · ojd (fast, `$env:` recipe, `-j 2`) `a_load` 2 + `beats_and_eight`/`a_jump`/`a_hot_cue` 1+1+1 = 5/5 · openVJ release 57,314,816 B · openDJ fast 226,007,552 B · `cargo fmt --all` καθαρό και στα δύο (μόνο τα 8 αρχεία M4 στο diff).
10. **Εκκρεμεί:** οπτικός έλεγχος χειριστή στο staging — Modern toggle (Visual↔Modern άμεσα από τα Settings, ambient menu μόνο στο Modern, φόντο glow χωρίς visual texture) και γρήγορο seek σε video deck μετά από hotcue.

## 10. Bugfix μετά το M4 — Modern cover ξανά + reopen TV με ένα πάτημα (ολοκληρώθηκε κώδικας/tests/builds)

1. **Bug 1 (cover):** στο openVJ `update_output_overlay` το path του cover φορτωνόταν μόνο όταν άλλαζε· στο Visual το `overlay_has_cover` γινόταν false χωρίς να καθαρίσει το path → επιστροφή στο Modern: ίδιο path → skip load → cover/ambient κρυφά (ο τίτλος/καλλιτέχνης φαίνονταν). **Fix:** στο else branch καθαρίζουμε και το `overlay_cover_path` (+ tint reset όταν δεν υπάρχει νέο cover), ώστε η επιστροφή στο Modern να ξαναφορτώσει.
2. **Bug 2 (reopen):** το X-close της TV δεν ενημέρωνε ποτέ το openDJ· το `OUTPUT_WANTED` και το `LyricsUi.karaoke` έμεναν true → το επόμενο πάτημα Karaoke έστελνε «off» (no-op) αντί για «on». **Fix (feedback δύο κατευθύνσεων):** το openVJ στο φυσικό close στέλνει `/opendj/output 0` (`notify_output_closed` → `OpenDj::notify_output(false)` προς τα targets, `Int(0)`)· το opendj-osc έχει νέο dispatch arm + `on_output_closed` callback· ο handler στο app θέτει `set_output_wanted(false)` + `note_output_closed()` (AtomicBool στο `sidecar.rs`). Κατανάλωση στο main thread: το poll dispatch (main.rs) θέτει `LyricsUi.set_karaoke(false)` και το `Browser::set_karaoke` φλιπάρει το toggle αν εκκρεμεί αναφορά κλεισίματος — έτσι το επόμενο πάτημα ανοίγει με **ένα** πάτημα.
3. **Παγίδα:** το `slint::Weak<AppWindow>` **δεν** είναι `Send` — δεν μπορεί να κλείσει μέσα στο OSC handler closure (E0277 σε όλο το crate). Γι' αυτό η ανασχεδίαση με AtomicBool flag που καταναλώνεται στο UI thread. Επίσης στη main.rs το `app` στο poll scope είναι strong `Rc<AppWindow>` — απευθείας `app.global::<LyricsUi>()`, χωρίς `upgrade()`.
4. **Reopen fight στο openVJ:** το `output_shown(false)` πλέον καθαρίζει και το `dj.output_visible` — αλλιώς το επόμενο frame το ξανάνοιγε επειδή το state έλεγε ακόμα «θέλω οθόνη».
5. **Loop-safety:** close → notify(0) → handler (wanted=false, flag) → follower edge στέλνει output 0 μία φορά → openVJ `output_shown(false)` (ήδη false) — τερματίζει. Το notify βγαίνει μόνο από τον φυσικό close handler, ποτέ από το receive path.
6. **Tests/builds:** ojv core 6/6 · ojv app osc 5/5 · opendj-osc 14/14 (νέο `an_output_closed_report_runs_the_handler`: Int(1) δεν πυροδοτεί, Int(0) πυροδοτεί) · ojd 5/5 · openVJ release 57,277,952 B · openDJ fast 226,011,136 B · staging ανανεώθηκε.
7. **Sanity note:** το scripted `CloseMainWindow` στο staging **δεν** τερμάτισε το app σε 25s — είναι το upstream quit-prompt (`ask_before_quit`, Busy mode: το session restore έχει playing deck → ερώτηση «really quit;»). Δεν είναι regression (το close path δεν αγγίχτηκε)· το Job Object tree-kill επιβεβαιώθηκε ξανά (openDJ→openVJ→ffmpeg όλα πεθαίνουν μαζί).
8. **Εκκρεμεί:** GUI retest χειριστή — (α) Visual→Modern→Visual→Modern: το cover φαίνεται **και** τις δύο φορές στο Modern· (β) X-close της TV → ένα πάτημα Karaoke στο openDJ ξανανοίγει την TV. Commit `0f29a63` ήταν το M4· αυτό το round = επόμενο commit.

## 11. Reopen crash — το `hide()` του OutputWindow σκοτώνει το sidecar (διορθώθηκε με minimize)

1. **Retest χειριστή στο §10:** (α) cover ΟΚ ✔· (β) reopen **αποτυγχάνει** — η διαδικασία openVJ τερματίζεται μετά το X-close (η υπόθεση του χειριστή ήταν σωστή).
2. **Repro (scripts `%TEMP%\opencode\bf_repro2/3/4.ps1`):** **κάθε** κύκλος hide→show σκοτώνει το sidecar openVJ (και το toggle από το openDJ, όχι μόνο το X-close)· το πρώτο show πάντα ΟΚ· το stderr έχει μόνο τη γραμμή GPU (καμία Rust panic) → native crash. WER/Event Log: `KERNELBASE.dll`, exception `0x0000087a`, offset `0xc56ca` — **ντετερμινιστικό** σε όλα τα builds. Το two-phase hide που δοκιμάστηκε πρώτα (suppress `request_redraw` ένα tick πριν το hide, `output_hide_pending`) **δεν** βοήθησε.
3. **Env πειράματα (`OPENVJ_HIDE_MODE`, ένα build, scripts bf_repro5):** `keepshown` **PASS** (2 κύκλοι)· `minimize` **PASS** (2 κύκλοι)· `nosetframe` FAIL (χωρίς κανένα set_frame/request_redraw, πάλι πέθανε στο hide)· `hideonly` FAIL (το crash είναι μέσα στο ίδιο το `hide()`, όχι στο `set_fullscreen(false)`). Συμπέρασμα: το winit `hide()` στο sidecar OutputWindow κάνει crash στο surface teardown — δεν διορθώνεται από πλευράς redraw/texture.
4. **Production fix:** στο sidecar **δεν καλούμε ποτέ `hide()`** — αντί αυτού `set_minimized(true)` (το οποίο είναι οπτικά ίδιο: η TV εξαφανίζεται από την οθόνη)· στο επόμενο show το `set_minimized(false)` την επαναφέρει. Αλλαγές: `mapping_ui.rs` (ο minimize arm έγινε το default στο sidecar hide branch· το show arm επαναφέρει minimized· το `placed[0]` δεν πειράζεται → κανένα fullscreen re-placement churn), `main.rs` (ο X-close handler στο sidecar κάνει minimize + `output_shown(false)` αντί για `show(false)` — το notify προς openDJ μένει ίδιο)· `app.rs` (`pub sidecar` για πρόσβαση από το main.rs).
5. **Παγίδα:** το `main.rs` χρειάζεται ρητό `use slint::winit_030::WinitWindowAccessor;` για το `with_winit_window` (E0599 στον πρώτο build6· στα άλλα αρχεία ήταν ήδη import).
6. **Επαλήθευση:** `bf_repro5` σε **default mode** (χωρίς env): 2 πλήρεις toggle κύκλοι επιβιώνουν· `bf_repro2` μέσω πραγματικού openDJ + WM_CLOSE (X): η openVJ μένει ζωντανή (minimized) και ξανανοίγει με `/opendj/output 1` ✔. Build6b release 57,283,584 B στο staging.
7. **Checkpoints:** τα env-gated `OPENVJ_DEBUG_REOPEN` / `OPENVJ_HIDE_MODE` μένουν στον κώδικα (harmless· χρήσιμα αν ξανακυνηγηθεί surface issue).
8. **Εκκρεμεί:** GUI retest χειριστή — (α) X-close TV → **ένα** πάτημα Karaoke ξανανοίγει (το παράθυρο τώρα minimizes/restores αντί hide/show· σημείωση: το minimized μπορεί να αφήνει εικονίδιο στην taskbar — ελέγξτε το)· (β) επανειλημμένο on/off Karaoke χωρίς να πεθαίνει η openVJ.
9. **Retest χειριστή: ΟΚ ✔** — δουλεύει, το taskbar εικονίδιο δεν ενοχλεί. Μόνη παρατήρηση: όταν ο χειριστής έκανε χειροκίνητα minimize στο ανοικτό παράθυρο TV, αυτό **δεν έφευγε από την οθόνη** (επανερχόταν αμέσως).

## 12. Χειροκίνητο minimize της TV πρέπει να μένει minimize

1. **Αιτία:** το show arm στο `sync_screen_outputs` έκανε restore (`set_minimized(false)`) σε **κάθε** minimized παράθυρο όταν το output ήταν ανοικτό — δεν ξεχώριζε το δικό μας minimize (toggle off / X-close) από το χειροκίνητο minimize του χειριστή → επόμενο tick (16 ms) το ξανασήκωνε.
2. **Fix:** νέο flag `output_we_minimized` (`app.rs`): τίθεται μόνο στα δικά μας minimize σημεία (`output_shown(false)` + sync minimize arm)· το show arm επαναφέρει **μόνο** όταν το flag είναι true (και το καθαρίζει μετά). Χειροκίνητο minimize → flag false → μένει minimized όσο το output είναι ανοικτό.
3. **Επαλήθευση (script `bf_repro6.ps1`, standalone):** show#1 `showCmd=1` → χειροκίνητο `SW_MINIMIZE` → μετά 3 s `showCmd=2` (μένει minimized ✔) → toggle off ζωντανό → toggle on `showCmd=1` (επαναφορά ✔). Build7 release 57,284,096 B στο staging· συν τα tests ojv αυτού του round.
