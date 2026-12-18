# ΠΛΑΝΟ FORK — openDJ (host) + openVJ (sidecar) για HP EliteBook 855 G7

Κατάσταση: **M1 ΟΛΟΚΛΗΡΩΘΗΚΕ** · **M2 ΟΛΟΚΛΗΡΩΘΗΚΕ (Gate G2 ΠΕΡΑΣΕ)** · **M3 ΟΛΟΚΛΗΡΩΘΗΚΕ (live gate ΠΕΡΑΣΕ)** · **Freeze fix + μεταφορά Output στο openVJ ΟΛΟΚΛΗΡΩΘΗΚΕ (user-verified ×2 + final sanity)** · **M4 ΟΛΟΚΛΗΡΩΘΗΚΕ + ΚΛΕΙΣΤΟ (memory acceptance PASS · Modern toggle στο UI · user-verified στο staging)** · **Bugfix μετά το M4 ΟΛΟΚΛΗΡΩΘΗΚΕ (Modern cover επανεμφάνιση + TV reopen με ένα πάτημα · user-verified)** · **Reopen crash μετά το bugfix ΔΙΟΡΘΩΘΗΚΕ (sidecar: minimize αντί `hide()` στο OutputWindow · repro5+repro2 PASS · user-verified, περιλαμβανομένου manual-minimize που πλέον μένει εκτός οθόνης)** · **M4 + όλα τα follow-up bugfixes ΚΛΕΙΣΤΑ οριστικά (085e184)**. Το git repo είναι το `http://100.96.183.2:3000/taxbak/OpenDj_VJ_0.9.7.git` (commit εκδότησης στο τέλος κάθε milestone).

Πηγές αλήθειας: `AGENT_BRIEF.md`, πλήρης έλεγχος και των δύο repos (opendj-main/,
openvj-main/openvj-main/) όπως καταγράφηκε στους ελέγχους πριν από αυτό το έγγραφο.

---

## 1. Αποφάσεις κλειδωμένες

| # | Απόφαση | Τι σημαίνει |
|---|---------|-------------|
| 1 | **Γέφυρα εικόνας: Spout** (staging copy πρώτα, zero-copy μόνο αν περάσει spike) | Το openVJ δημοσιεύει την τελική του εικόνα ως Spout texture. Το openDJ τη λαμβάνει και την βάζει ως **κάτω επίπεδο** στο Output Window. SetParent = μόνο έσχατη λύση (δεν επιτρέπει lyrics πάνω από video). |
| 2 | **Εσωτερική ανάλυση 720p default, cap 1080p προαιρετικό** | Render targets / Spout textures / video scaling κλειδωμένα ≤1280×720 (default) ή ≤1920×1080 (setting). Ποτέ πάνω από 1080p, ακόμη και για 4K πηγές. |
| 3 | **Video decks v1: μόνο mp4/m4v H.264** | Όχι mkv/mov/webm ως video decks στο v1. |
| 4 | **Sidecar default ON + force local OSC** | Όταν το sidecar είναι ενεργό: αυτόματα `127.0.0.1:9000`, κανένα extra config. Υπάρχει διακόπτης off στις προτιμήσεις. |
| 5 | **Hidden `--sidecar` v1, gate για true headless στο τέλος M2** | Το openVJ ξεκινά κρυφό (κανένα ορατό παράθυρο). Αν το gate μετρήσει πρόβλημα, γίνεται refactor σε πραγματικά windowless πριν το M3. |
| 6 | **Audio-only εμφάνιση: επιλογή Visual ή Modern — ποτέ και τα δύο μαζί** | Ρύθμιση στο openDJ (`output_audio_mode`, default `visual`). Ισχύει μόνο όταν το master track δεν έχει ούτε video ούτε χρονισμένους στίχους. |

Σκληροί κανόνες (από το brief): σύνολο opendj+openvj **< 3.5 GB RAM+VRAM** σε μηχανή με
8 GB shared μνήμη · FFmpeg **D3D11VA hardware decode** στην AMD Vega (όχι CPU decode) ·
άμεσο release buffers/textures σε unload/replace · καμία προσωρινή αποθήκευση ολόκληρου
video στη RAM · ο ήχος δεν θίγεται ποτέ (video/GPU μένουν εξ ολοκλήρου στο openVJ).

---

## 2. Τι ακριβώς θα κάνει η fork εφαρμογή (αυτό που βλέπει/κουμπάει ο χρήστης)

### 2.1 Έναρξη με ένα διπλό κλικ

- Διπλό κλικ στο `openDJ.exe` (από έναν φάκελο `dist/` που περιέχει και το `openvj.exe` δίπλα του).
- Το openDJ ξεκινά κανονικά το UI και τον ήχο του, και **αυτόματα** εκτοξεύει το
  `openvj.exe --sidecar` κρυφό: κανένα παράθυρο openVJ, κανένα taskbar button, καμία ρύθμιση.
- Το openVJ φορτώνει το composition JSON του (τι visuals υπάρχουν, ποια layers) — το ίδιο
  αρχείο μπορείς να το επεξεργαστείς τρέχοντας το openVJ αυτόνομα ως κανονική εφαρμογή
  **πριν** το gig. Κατά την παράσταση δεν χρειάζεται να αγγίξεις το openVJ καθόλου.

### 2.2 Μιξάρεις ΜΟΝΟ από το openDJ

Όλα γίνονται από τα decks του openDJ, όπως σήμερα: φόρτωση/pick από τη βιβλιοθήκη, play/pause,
pitch/tempo, sync, hotcues, scratch, crossfader, εφέ. Το openVJ είναι «όργανο» πίσω από τη
σκηνή: δέχεται εντολές OSC και δημοσιεύει εικόνα. Δεν υπάρχει δεύτερο UI στην παράσταση.

### 2.3 Ένα Output Window σε δεύτερη οθόνη / projector

Το υπάρχον KaraokeWindow του openDJ γίνεται **το μοναδικό Output Window**. Ανοίγει αυτόματα
όταν παίζει το πρώτο deck (και μπορεί να κλείσει/ανοίξει από toggle). Δεν υπάρχει δεύτερο
παράθυρο εικόνας. Η κατάσταση του παραθύρου υπολογίζεται κάθε poll (~60 Hz) από:

- ποιο deck είναι master (μεγαλύτερο xfader gain),
- αν το master track έχει video,
- αν το master track έχει χρονισμένους στίχους (.lrc).

**Τέσσερις αυτόματες εικόνες, με ομαλές μεταβάσεις (crossfade των layers):**

1. **Audio-only (mp3/flac/wav)** — δύο αμοιβαία αποκλειόμενες εμφανίσεις, επιλογή από τα
   Settings του openDJ (Output Window → «Εμφάνιση audio-only»), αλλαγή άμεση χωρίς restart:
   - **Visual (default):** το visual του openVJ γεμάτη οθόνη, τίποτα άλλο από πάνω — ούτε
     cover ούτε τίτλος. Beat-synced στο πραγματικό BPM/φάση του deck.
   - **Modern:** καθαρά openDJ/Slint, χωρίς το texture του openVJ. Αριστερά το cover art
     μεγάλο από πάνω, ολόκληρη η οθόνη φωτισμένη απαλά με τα χρώματα του cover
     (μεγάλη, πολύ θολωμένη/χαμηλής ανάλυσης εκδοχή της ίδιας εικόνας + μέσο χρώμα tint),
     και δίπλα στο cover: τραγουδιστής/καλλιτέχνης + τίτλος. Αν το κομμάτι δεν έχει cover:
     σκούρο gradient φόντο + τίτλος/καλλιτέχνης αριστερά, ίδιες θέσεις.
   Η επιλογή ισχύει μόνο για audio-only· karaoke και video εικόνες (§2.3 #2–4) μένουν ως έχουν.
2. **Karaoke (audio + .lrc):** ίδια visual φόντο · το cover μικραίνει σε inset γωνία ·
   ο τίτλος μικραίνει · οι στίχοι εμφανίζονται κεντραρισμένοι με το υπάρχον sweep λέξεων
   του karaoke.slint, πάνω σε ήπια σκούρα λωρίδα (scrim) για αντίθεση.
3. **Video deck (mp4/m4v):** το video του deck γεμάτη οθόνη · cover/τίτλος σβήνουν ·
   η μετάβαση visual→video γίνεται με το opacity/blend transition του openVJ.
4. **Video + Karaoke:** video γεμάτη οθόνη + σκούρο scrim κάτω + στίχοι από πάνω idem.
   **Video A → B:** καθαρό crossfade στο openVJ ακολουθώντας τα πραγματικά xfader gains
   του openDJ (όχι διακόπτης στη μέση).

Όταν μετακινείς το crossfader, η «πηγή beat» αλλάζει στο κέντρο προς το deck με το
μεγαλύτερο gain — το visual ακολουθεί πάντα το deck που ακούγεται.

### 2.4 Κλείσιμο

Κλείνοντας το openDJ τερματίζεται και το openVJ καθαρά — χωρίς οrphans. Τεχνικά: Windows
**Job Object** με `KILL_ON_JOB_CLOSE` γύρω από το sidecar process (σήμερα δεν υπάρχει
πουθενά Job Object στο openDJ· η σειρά shutdown στο main.rs:2620-2646 θα καλεί kill+wait).

### 2.5 Τι ΔΕΝ κάνει το v1 (συνειδητοί περιορισμοί)

- Όχι video decks mkv/mov/webm (μόνο mp4/m4v H.264).
- Κανένα clip audio από το openVJ (όπως και σήμερα upstream): ο ήχος έρχεται πάντα από το
  openDJ deck — για τα video decks το openDJ ήδη εξάγει/μιξάρει τον embedded ήχο του mp4.
- Scratch σε video deck: το H.264 δεν παίζει ανάποδα φθηνά — στο v1 το video θα ακολουθεί
  τη θέση με seek/πάγωμα στο πλησιέστερο frame, όχι πραγματικό reverse scratch. (Ο ήχος
  κάνει κανονικά scratch στο openDJ.)
- Όχι >1080p output, όχι Resolume output, όχι ενοποίηση κώδικα των δύο repos (sidecar pattern).
- Το openVJ standalone UI δεν αλλάζει στην παράσταση· είναι εργαλείο προετοιμασίας.

---

## 3. Αρχιτεκτονική (3 γραμμές)

```
openDJ.exe (host: ήχος, decks, karaoke, UI)
   │  OSC 127.0.0.1:9000  /opendj/vj/*  (deck path/θέση/ταχύτητα/gains/beat)
   ▼
openvj.exe --sidecar (κρυφό: decode D3D11VA + visuals + μίξη A/B)
   │  Spout texture 720p (staging copy v1 · zero-copy αν περάσει spike G1)
   ▼
openDJ Output Window = [video/visual] → [cover/τίτλος] → [scrim] → [.lrc]
```

Γιατί Spout και όχι SetParent: μόνο με texture στο ίδιο παράθυρο μπορούν οι στίχοι/cover να
ζωγραφιστούν **πάνω** από το video με animated opacity ακολουθώντας το crossfader. Child HWND
(SetParent) ζωγραφίζει πάντα πάνω από το Slint surface του parent — τα lyrics δεν μπορούν
να το σκεπάσουν στοιχειωδώς.

---

## 4. Milestones — ακριβή αρχεία ανά milestone

### M1 — Και τα δύο compile στα Windows + spikes (καμία αλλαγή συμπεριφοράς)

Στόχος: αποδεδειγμένη βάση στο πραγματικό 855 G7 / Win11.

| Αρχείο | Αλλαγή |
|---|---|
| `openvj-main/openvj-main/Cargo.toml` | Windows profile: χωρίς Syphon/Link default paths όπου χρειάζεται (`--no-default-features --features camera` δρόμος ήδη τεκμηριωμένος στο README) |
| `openvj-main/openvj-main/crates/openvj-media/src/lib.rs` | **`ffmpeg_command`**: προσθήκη `-hwaccel d3d11va -hwaccel_output_format d3d11` (opt-out env `OPENVJ_NO_HWACCEL`, default ON στα Windows) πριν το input, `hwdownload,format=nv12,scale=…,format=rgba` μετά — GPU decode, CPU upload μόνο του τελικού frame. Σήμερα: πάντα CPU RGBA pipe, HW μόνο macOS VideoToolbox. |
| `openvj-main/openvj-main/crates/openvj-render/src/lib.rs` | **`resize()`**: clamp στα 1920×1080 (σήμερα μόνο `.max(16)`, κανένα ταβάνι). Targets σήμερα ~174 MiB @1080p base — μετράμε budget. |
| `openvj-main/openvj-main/crates/openvj-app/src/spout_out.rs` | **ΝΕΟ** (απόκλιση M1 από το πλάνο: στο app κατά το πρότυπο `syphon_out.rs`, όχι στο render): minimal Spout sender μέσω crate `spout2-rs 0.1.1` (`dx`, staging `send_image`) πάνω στο hook `Engine::set_shared_output` + `Engine::read_target` (σήμερα χρησιμοποιείται μόνο για Syphon/macOS). |
| `opendj-main/` (κανένα αρχείο παραγωγής) | Απόδειξη: `cargo build --release` + τρέξιμο. Το πιθανότερο: μηδέν αλλαγές. |
| εργαλεία | VS2022 C++ workload, Windows SDK, CMake (Ableton Link SDK του openVJ), FFmpeg full/Gyan shared build με d3d11va (το υπάρχον `dxcompiler.dll` pipeline του bundle-windows.ps1 μένει ως έχει). |

**Gate G1 (μετρήσεις στο 855 G7, αποφασίζει τα πάντα):** (α) Spout staging copy 720p60 —
κόστος CPU/RAM; (β) zero-copy DXGI shared handle wgpu import — δουλεύει με AMD + DX12-first
του Slint; (γ) D3D11VA decode H.264 720p — CPU% vs CPU decode. Αν το (β) αποτύχει: staging
το v1. Αν και τα δύο αποτύχουν: επιστροφή συζήτησης (SetParent degraded fallback).

**Αποτελέσματα M1 (855 G7 / Win11):** builds `cargo check -p openvj-app` ✔ (12m50s φρέσκος target, incl. compile του vendored Spout2 C++ SDK) και `cargo check -p opendj` ✔ (29m51s) — πλήρη `cargo build --release` στο M4. Build περιβάλλον: cargo μόνο σε vcvars64 shell και **υποχρεωτικά short target dir** (`C:\Users\Hp_Elitebook\ojv-target` / `ojd-target`) γιατί το rusty_link MSBuild σπάει στο MAX_PATH >260 του βαθιού workspace path.
- (α) Spout staging: **PASS** — two-process probe (`crates/openvj-app/examples/spout_probe.rs`): 625 distinct frames σε 20s @720p, ανακάλυψη sender ακαριαία, καθαρή αποσύνδεση όταν κλείνει ο sender. **Canonical receiver loop για το M2** (από `SpoutDX.cpp`): κάθε tick — `is_updated()` → resize buffer στο `sender_size()`· `receive_image()` **κάθε tick ακόμη και πριν γίνει γνωστό το size** (η ανακάλυψη sender γίνεται μέσα του)· **ποτέ `receive()` (`ReceiveTexture`) στο ίδιο loop** — καταναλώνει το update flag χωρίς να φτιάχνει staging textures και το `ReceiveImage` επιστρέφει false για πάντα. Προσοχή: το `receive_image` επιστρέφει `true` και στο update branch χωρίς αντίγραφο — νέα frames επιβεβαιώνονται με checksum/`is_frame_new()`.
- (β) Zero-copy DXGI: **δεν δοκιμάστηκε** — το staging εγκρίθηκε ως δρόμος v1· το zero-copy (`send_texture` στο device του sender / `dx12` feature του crate) μένει προαιρετική βελτιστοποίηση M2/M4 αν η CPU μέτρηση του ολοκληρωμένου app το δείξει αναγκαίο. **Gate G1: PASS μέσω staging** (το SetParent fallback δεν χρειάζεται).
- (γ) D3D11VA: engages κανονικά στο AMD Vega (`pix_fmt: d3d11`). Benchmark κλιπ 5s/150f 720p→RGBA: SW CPU 1.77s vs HW 1.55s (−12%), wall 0.46s vs 1.13s, RSS 74MB vs 129MB — σε κοντό κλιπ κυριαρχεί startup/driver overhead· το steady-state ξαναμετριέται στο M3 με μεγάλα κλιπ/1080p. Escape hatch: `OPENVJ_NO_HWACCEL`.
- Clamp: `clamped_size()` 1920×1080 aspect-preserving στο `Engine::resize()` + unit test ✔.

### M2 — Sidecar lifecycle + Output skeleton

openDJ:

| Αρχείο | Αλλαγή |
|---|---|
| `opendj-main/crates/app/src/sidecar.rs` | **ΝΕΟ**: supervisor. Spawn sibling `openvj.exe --sidecar` (παράδειγμα: `engine/src/process.rs:9-19` CREATE_NO_WINDOW + `plugin_helper()` engine/lib.rs:234 για εύρεση sibling). Job Object. Handshake «ready» με timeout (precedent: plugin client.rs:420-516, 10 s). Kill+wait σε Drop. |
| `opendj-main/crates/app/src/main.rs` | Εγκατάσταση μετά το `osc::install` (~1706)· κλήση kill στη σειρά shutdown (2620-2646). |
| `opendj-main/crates/app/src/settings.rs` + prefs (`prefs.rs` osc_items pattern ~1490, `prefs/events.rs:102-105`) | Καινούργια flags: `sidecar_enabled` (default 1), `vj_internal_res` (720p default / 1080 cap), `output_window_auto`, `output_audio_mode` (`visual` default / `modern`), `output_ambient_level` (0–100, default ~70 — ένταση του φωτισμού φόντου στο Modern). Εφαρμογή άμεσα στο events handler, χωρίς restart (precedent OSC prefs). |
| `opendj-main/crates/app/ui/karaoke.slint` | Το KaraokeWindow γίνεται Output Window: πρώτο παιδί = `Image` για το Spout texture (default κενό/μαύρο), από πάνω cover/τίτλος με `opacity` properties + scrim `Rectangle`. Νέα properties για τα transitions. |
| `opendj-main/crates/app/src/browser/lyrics/karaoke.rs` | Το texture μπαίνει στο νέο Image slot με το ίδιο pattern `Image::try_from(texture)` (`deck_display.rs:949`, ίδια wgpu30 device που μοιράζεται το Slint). **Νέα ανάγκη**: σήμερα το karaoke παράθυρο δεν έχει rendering notifier/`request_redraw` — προσθήκη redraw όταν έρχεται νέο texture. Σήμερα το poll είναι στο 16 ms timer του main. |
| `opendj-main/bundle-windows.ps1` | Αντιγραφή `openvj.exe` sibling δίπλα στο `openDJ.exe` (ακριβώς όπως σήμερα `opendj-plugin-host.exe`). |

openVJ:

| Αρχείο | Αλλαγή |
|---|---|
| `openvj-main/openvj-main/crates/openvj-app/src/main.rs` | `--sidecar` flag: MainWindow φτιαγμένο αλλά **ποτέ `show()`**, παράλειψη demo autoplay (main.rs:176), παράλειψη `App::sync` προς main/preview surfaces. |
| `openvj-main/openvj-main/crates/openvj-app/src/sidecar.rs` | **ΝΕΟ**: mode logic — composition από JSON (`%APPDATA%\openVJ\sidecar.json`, fallback beside-exe default), δημοσίευση Spout στο internal res, OSC listener πάντα ενεργός. |
| `openvj-main/openvj-main/crates/openvj-render/src/spout_out.rs` | Από spike σε production sender (μόνο όταν υπάρχει νέο composite frame). |

**Gate G2:** 60 s κρυφής λειτουργίας στα 60 fps χωρίς ορατό window/taskbar/focus steal ·
μετρημένο RAM delta sidecar · καθαρός τερματισμός. Αν αποτύχει → true headless refactor
(εξαγωγή του OSC/tempo drive από τα App methods του openVJ) **πριν** το M3.

**Υλοποίηση M2 (κώδικας ολοκληρωμένος, Gate G2 ΠΕΡΑΣΕ):**

- openDJ `crates/app/src/sidecar.rs` (ΝΕΟ): supervisor με static `Mutex`, spawn
  `openvj.exe --sidecar --internal-res <720|1080>` (stdio null, `CREATE_NO_WINDOW`),
  Windows Job Object `KILL_ON_JOB_CLOSE` (`Win32_System_JobObjects`), kill+wait σε
  `stop()`/Drop· καλείται από `main.rs` μετά το `osc::install` και πρώτο βήμα στο
  shutdown. Settings keys ορισμένα εκεί: `sidecar_enabled` (default on),
  `vj_internal_res`, `output_window_auto`, `output_audio_mode`,
  `output_ambient_level` (τα τρία τελευταία για M3/M4, προς το παρόν αχρησιμοποίητα).
  Switch στο Settings › Controllers (`sidecar_items()` δίπλα στο OSC), άμεση
  εφαρμογή στο `prefs/events.rs` (`sidecar::apply()` + `osc::apply()`).
- Απόκλιση handshake: αντί για pipe-handshake 10 s, «ready» = ζωντανή διεργασία μετά
  το spawn· η πραγματική ετοιμότητα καταγράφεται όταν ο receiver thread πάρει το
  πρώτο Spout frame. Job Object = εγγύηση κανένα orphan ακόμη και σε watchdog kill.
- `osc::config()`: με το sidecar ενεργό, το link ανοίγει πάντα σε 127.0.0.1:9000
  (local_only, send_only off)· targets χρήστη διατηρούνται μόνο αν το OSC switch
  είναι επίσης on (απόφαση #4).
- Output skeleton: `karaoke.slint` νέο πρώτο παιδί `Image` (`vj-frame`/`vj-opacity`,
  `ImageFit.cover`) κάτω από cover/sticks· `karaoke.rs` το γεμίζει από το receiver
  thread (BGRA→RGBA swap εκεί, publish σε `Arc<Mutex<Frame{seq}>>`) και καλεί
  `request_redraw()` στο παράθυρο του karaoke όταν έρχεται νέο frame.
  **Απόκλιση από το `Image::try_from(texture)`:** το Browser δεν έχει πρόσβαση σε
  device/queue (η Gpu ζει στο main.rs closure)· το CPU `Image::from_rgba8` είναι
  backend-independent όπως το cover pipeline σήμερα· persistent wgpu texture = M4.
- `bundle-windows.ps1` (στην πραγματικότητα `opendj-main/scripts/`): αντιγράφει +
  υπογράφει `openvj.exe` sibling όπως το plugin-host.
- openVJ: νέο `crates/openvj-app/src/sidecar.rs` — parse `--sidecar`/
  `--internal-res`, composition από `%APPDATA%\openVJ\sidecar.json` (fallback
  beside-exe) αλλιώς demo, clamp στο internal res (720 default). `main.rs`: χωρίς
  `show()`, χωρίς αρχικό `sync`, χωρίς `sync_screen_outputs`· `App::set_sidecar()`
  (πεδίο `sidecar` στο app.rs) αναγκάζει το openDJ OSC link on και το frame loop
  παραλείπει `sync`/`request_redraw` προς τα κρυφά παράθυρα.
  **Απόκλιση:** χωρίς `sidecar.json`, το sidecar παίζει το demo column 0 ώστε το
  Output να είναι ζωντανό από την πρώτη στιγμή (το M3 OSC το παρακάμπτει)· με
  αρχείο, η αποθηκευμένη κατάσταση παίζει όπως είναι.
- Builds: `cargo check` και στα δύο ✔ (μόνο γνωστά dead-code warnings στο
  `SpoutOutput` API)· `cargo fmt` καθαρό και στα δύο. Το `spout_out.rs` μένει στο
  `openvj-app` από το M1 (όχι `openvj-render` όπως έγραφε ο πίνακας).

**Gate G2 — αποτελέσματα (πραγματικό HP EliteBook 855 G7, staging pair):**

- Release/fast builds και στα δύο ✔. Σημείωση build περιβάλλοντος: το opendj-ui
  χρειάζεται `CARGO_PROFILE_FAST_PACKAGE_OPENDJ_UI_CODEGEN_UNITS=16` +
  `RUST_MIN_STACK=268435456` (το `codegen-units=256` του profile κάνει OOM στα 8 GB).
- Supervisor: το `openDJ.exe` ξεκινά παιδί `openvj.exe --sidecar --internal-res 720` ✔
  (default ON, απόφαση #4)· το OSC `127.0.0.1:9000` ανοίγει αυτόματα με το sidecar.
- Κρυφό: και τα 3 παράθυρα Slint του openVJ (`openVJ`, `openVJ Output`,
  `openVJ Output mapping`) είναι `Visible=False`· κανένα taskbar/focus steal ✔.
  → Το hidden-window `--sidecar` αρκεί· **δεν χρειάζεται true headless refactor** πριν το M3.
- RAM ζευγαριού: openDJ ~1,08 GB + openVJ ~0,42 GB ≈ **1,5 GB συνολικά** (προϋπ.
  < 3,5 GB) ✔. Παρατήρηση για M4: το openDJ κρατούσε ~145% CPU (~1,5 πυρήνα)
  κατά το μακρύ pair test — να διερευνηθεί (πιθανά startup indexing / receiver spin·
  ο receiver έχει ήδη idle-sleep 4 ms όταν δεν ρέουν frames).
- Frames: ο receiver thread του openDJ λαμβάνει κανονικά Spout frames 1280×720
  στο πραγματικό ζευγάρι (πρώτο frame + seq publishing σε file log, πριν τον
  καθαρισμό των προσωρινών διαγνωστικών· το stderr του GUI-subsystem exe χάνεται
  με redirect, γι' αυτό δεν φάνηκε στο `err.log`).
- Τερματισμός: graceful close του openDJ → **κανένα orphan** `openvj.exe`
  (quit.step `stopping the VJ sidecar` + Job Object `KILL_ON_JOB_CLOSE`) ✔.
- Clippy και στα δύο ✔ (μόνο το σκόπιμο dead-code API του `SpoutOutput`, για
  μελλοντικό wiring στο M3).
- Υπολειπόμενο χειροκίνητο: το οπτικό στο Karaoke/Output παράθυρο (άνοιγμα από το
  UI toggle) — ο κώδικας είναι κομπαρισμένος και ο publisher/receiver ζωντανός.

### M3 — OSC contract + deck sync (και τα 3 σενάρια)

Σήμερα το openDJ εκπέμπει μόνο `/deck/N/track|cue`, `/beat`, `/phrase` (osc_events.rs,
200 Hz follower) και generic `/channelN/*`, `/master/crossfader` (≤30 Hz). Λείπουν: path,
signed speed, θέση σε δευτερόλεπτα, xfader gains. Η ακριβής πηγή υπάρχει ήδη:
`VisualPositions::position(deck, now)` (max προέκταση 0.1 s, περιλαμβάνει scratch) και
`xfader_gains()` (engine.rs:202-215) — απλώς δεν εκτίθενται σε OSC.

Νέο namespace (αποφεύγει συγκρούσεις με τα υπάρχοντα generic controls), προς 127.0.0.1:9000:

| Μήνυμα | Τύπος/συχνότητα | Περιεχόμενο |
|---|---|---|
| `/opendj/vj/deck/<n>/load` | event | `s:path, b:has_video, b:has_lyrics, f:duration` |
| `/opendj/vj/deck/<n>/unload` | event | — (σήμερα το unload δεν στέλνει τίποτα· διορθώνεται εδώ) |
| `/opendj/vj/deck/<n>/state` | ~30 Hz | `f:position_seconds, f:speed_signed, b:playing, i:beat_in_bar, f:beat_phase, f:effective_bpm` |
| `/opendj/vj/deck/<n>/seek` | event | `f:seconds` (hotcue jump, load, χειροκίνητο seek) |
| `/opendj/vj/deck/<n>/cue` | event | `i:index, f:position_seconds` |
| `/opendj/vj/master` | ~30 Hz | `f:gain1, f:gain2, i:master_deck, f:xfade(-1..1)` |
| `/opendj/vj/beat` | event | `i:deck, i:beat_in_bar, f:phase, f:effective_bpm` (phase reset για κλείδωμα visual) |

Αρχεία:

| Αρχείο | Αλλαγή |
|---|---|
| `opendj-main/crates/app/src/osc_events.rs` | Εκπομπή των παραπάνω· πηγή θέσης = VisualPositions, gains = xfader_gains (δημόσια έκθεση αν χρειάζεται στο `engine.rs`). |
| `opendj-main/crates/engine/src/track.rs` + `decode.rs` | `Track` σήμερα δεν έχει has_video. Προσθήκη: ανίχνευση mp4/m4v (extension + container sniff — το symphonia δεν βλέπει video· επιβεβαίωση από το openVJ στο decode). |
| `openvj-main/openvj-main/crates/openvj-app/src/osc.rs` | PATTERNS + χειριστές `/opendj/vj/*` δίπλα στα υπάρχοντα `/beat /phrase /deck/*/track` του openDJ-sync. |
| `openvj-main/openvj-main/crates/openvj-core/src/opendj.rs` | Το `DjState` σήμερα είναι display-only και **δεν** οδηγεί το BeatClock — εδώ γίνεται drive: comp.bpm, beat phase reset, master deck, deck states. |
| `openvj-main/openvj-main/crates/openvj-media/src/player.rs` (+ `lib.rs`) | Νέο **external position lock** API: `set_target_position(seconds, speed)` · drift > κατώφλι → frame-accurate seek (input seeking + decode discard) · αλλιώς rate mapping από pts. Σήμερα ο χρόνος clip είναι elapsed-based anchor, χωρίς εξωτερική θέση — αυτό είναι το νέο κομμάτι. |
| `openvj-main/openvj-main/crates/openvj-core/src/clip.rs` (timing) | External-sync mode δίπλα στα speed/sync_beats/play_mode. BPM uniform σήμερα δεν στέλνεται ποτέ στα shaders — διόρθωση εν passing. |

Σενάρια: (a) audio-only → deck state οδηγεί μόνο BeatClock/visual layers· (b) karaoke →
ίδιο + το openDJ ζωγραφίζει lyrics (κανένα OSC lyrics χρειάζεται, μόνο `has_lyrics` για το
auto mode)· (c) video → load με path, position lock ±1 frame, gains οδηγούν το A/B crossfade
του openVJ, pitch ακολουθεί μέσω `speed_signed` (το pitch shift του openDJ είναι key shift
−6..6 st, όχι tempo — το tempo έρχεται από `Deck::speed()` deck.rs:283).

**Υλοποίηση M3 (κώδικας + live gate ολοκληρώθηκαν):** το υλοποιημένο namespace προέκυψε
απλούστερο από τον πίνακα: `/opendj/deck/<n>/load` `[path, duration, bpm, first_beat]`
(event σε load/unload, κενό path στο unload), `/opendj/deck/<n>/state`
`[seconds, speed_signed, playing]` ~30 Hz από το `VisualPositions`, και
`/opendj/mixer/crossfader` `[x, gain…]` με τα πραγματικά `xfader_gains` του engine
(curve/reverse/cut-in/orientation). Χωρίς ξεχωριστά seek/cue/beat μηνύματα: το state
στα 30 Hz + η προέκταση στο openVJ καλύπτουν seek/cue/scratch/pitch, και το beat phase
υπολογίζεται από τη θέση του master deck (`(secs−first_beat)·bpm/60`). Στο openVJ:
`DjState` κρατά per-deck load/state + gains· δύο deck layers «Deck 1/2» στην κορυφή
του stack — mp4/m4v φορτώνεται ως clip με anchor re-set κάθε frame στη θέση του deck
(frame-accurate, opacity = xfader gain), audio deck = κενό layer (φαίνεται το visual)·
το sidecar tempo-branch παίρνει BPM + beat phase από το master deck.
**Gate (live, στο 855 G7):** fake-DJ sim (`examples/dj_sim.rs`) + standalone sidecar +
Spout receiver: load/state/xfade έφτασαν, το mp4 του deck αποκωδικοποιήθηκε και
αποδόθηκε — pixel-proof: οι χρωματικές μπάρες του testsrc2 clip στο ληφθέν frame.
Βρέθηκε και διορθώθηκε bug: το per-frame re-anchor επέτρεπε στο `decoders.retain`
να πετάει/ξανανοίγει τον FFmpeg decoder κάθε frame (κλιπ σχεδόν στατικό)· τώρα οι
deck decoders επιβιώνουν των anchor αλλαγών και κάνουν εσωτερικό seek (changed
frames 45→439 στο ίδιο τεστ). Tests: openvj-core opendj 6/6, openvj-app osc 5/5,
opendj osc_events 5/5· clippy καθαρό στα δικά μας αρχεία. Υπολειπόμενο χειροκίνητο:
οπτικός έλεγχος με πραγματικό mp4 στα decks του openDJ (staging `g2\openDJ.exe`).

### Freeze fix + μεταφορά Output window στο openVJ (ΟΛΟΚΛΗΡΩΘΗΚΕ, user-verified ×2 + final sanity)

- **Σύμπτωμα:** το μη-εστιασμένο παράθυρο (main UI opendj ↔ Karaoke TV) παγώνει, αμφίδρομα, με οποιοδήποτε περιεχόμενο deck (το Extend επιβεβαιώθηκε — δεν ήταν duplicate displays).
- **Διάγνωση:** ο 16ms poll timer του openDJ δένεται σε per-window timer list που επεξεργάζεται μόνο στα batches του main window (47–170ms/tick ανάλογα με το focus). Διόρθωση: heartbeat thread → `invoke_from_event_loop` + thread_local dispatch (14ms dedupe) + απευθείας winit `request_redraw` κάθε tick — ο ρυθμός poll ομαλοποιήθηκε παντού. Απομένει: το Slint/winit δεν παραδίδει draws στο inactive window (BeforeRendering πλατό ~5/s → σταματά), ακόμα και με απευθείας winit redraws.
- **Overlay απόπειρα (εγκαταλείφθηκε):** raw-winit παράθυρο κάτω από transparent karaoke: το transparency δούλεψε (πρώτο frame ορατό) αλλά μετά μόνιμο Occluded — το karaoke window καλύπτει ακριβώς το overlay. Το 4px inset δεν έφτιαξε. Ο κώδικας μένει dormant (ποτέ δεν ενεργοποιείται όταν το sidecar είναι on).
- **Τελική αρχιτεκτονική (επιλογή χειριστή):** ένα παράθυρο εξόδου, στο openVJ. Το openDJ στέλνει OSC: lyrics doc σε load (begin/line/end/clear με word times σε JSON), cover ως temp PPM path, `/opendj/output`, `/opendj/mode` — όλα gated με `sidecar::enabled()`. Το κουμπί Karaoke στο openDJ, με sidecar on, δεν ανοίγει τοπικό παράθυρο (ζητά το output του openVJ)· το τοπικό KaraokeWindow μένει μόνο ως fallback με sidecar off. Στο openVJ: `OutputWindow` + overlay (cover/τίτλος/καλλιτέχνης/στίχοι με progress), Spout disabled σε sidecar, heartbeat invokes, και `sync_screen_outputs` δείχνει/κρύβει το πρώτο παράθυρο (bug: το `show()` υπήρχε μόνο στον standalone toggle handler του openVJ).
- **Επαλήθευση:** 2 runs χειριστή — audio→visuals, video παίζει σωστά (μικρή καθυστέρηση στο seek από το waveform, αποδεκτή — 30Hz state msgs), karaoke→visuals + στίχοι από κάτω. Καμία παύση στην TV με εναλλαγή focus. Το TEMP-DIAG αφαιρέθηκε, clean rebuilds + tests πέρασαν (ojv core 6/6, ojv osc ✓, ojd osc_events 5/5 μετά από test-filter patches).
- **Γνωστό υπόλειμμα:** το main window του openDJ εξακολουθεί να μην ζωγραφίζεται ενώ η TV είναι focused (δευτερεύον· η έξοδος ζει στο openVJ).

### M4 — Ενοποίηση, transitions, μνήμη, αποδοχή

| Αρχείο | Αλλαγή |
|---|---|
| `opendj-main/crates/app/src/browser/lyrics/karaoke.rs` + `karaoke.slint` | State machine εικόνων (§2.3) με animated opacity· cover από το υπάρχον `artwork.rs` pipeline· lyrics timing αμετάβλητο (`lyrics.rs` parser: sidecar/tag/store, word sweep ήδη υπάρχει). Στο ίδιο αρχείο: όταν φορτώνει track, παράγεται και η ambient εκδοχή του cover (μικρή θολωμένη εικόνα + μέσο χρώμα) για το Modern layout. |
| `opendj-main/crates/app/ui/karaoke.slint` (τμήμα Modern) | Νέο αμοιβαίο layer: φόντο = ambient image τεντωμένη σε όλη την οθόνη με opacity από το `output_ambient_level` + tint χρώμα, cover αριστερά, κείμενα (καλλιτέχνης/τίτλος) δεξιά του. Το Spout `Image` layer παίρνει opacity 0 σε αυτή την κατάσταση — δηλαδή το texture του openVJ δεν εμφανίζεται ποτέ μαζί με το Modern. |
| `opendj-main/crates/app/src/browser/lyrics/artwork.rs` | Επέκταση: εκτός από το κανονικό cover, εξαγωγή ambient (downscale ~64×36 + upscale θολούρα στο Slint/image scaling) και μέσου χρώματος (μέσος όρος pixels) με cache ανά track ώστε να μην επανυπολογίζεται σε κάθε poll. |
| `openvj-main/openvj-main/crates/openvj-render/src/lib.rs` | Release textures/decoders σε unload/replace (σήμερα τα per-clip GPU textures μένουν για όλο το grid· cache 96 MiB/decoder — μείωση για video decks)· σκληρό cap από setting. |
| `opendj-main/bundle-windows.ps1` + dist layout | Ένας φάκελος: `openDJ.exe`, `openvj.exe`, `dxcompiler.dll`, FFmpeg dlls αν χρειάζονται, default `sidecar.json`, άδειες (GPL-3 τελικό binary λόγω Slint· έλεγχος άδειας Spout2 SDK). |
| tests | Σενάρια αποδοχής §5 αυτοματοποιημένα όπου γίνεται (OSC contract unit tests και στις δύο πλευρές). |

**Αποτελέσματα M4 (ολοκληρώθηκε):** λόγω της μεταφοράς του Output στο openVJ (freeze-fix milestone), το Modern layout υλοποιήθηκε στο openVJ OutputWindow (`main.slint`), όχι στο opendj karaoke· το τοπικό KaraokeWindow έμεινε fallback με sidecar off (solid φόντο, το dormant raw-overlay νήμα διεγράφη τελείως από το `sidecar.rs`).
- **Prefs UI (opendj Settings → Controllers, sidecar section):** `output_audio_mode` Visual/Modern (SEGMENTED) + `output_ambient_level` 0/20/40/70/100 (MENU, μόνο στο Modern)· άμεση εφαρμογή μέσω του υπάρχοντος follower edge-send `/opendj/mode` — χωρίς restart.
- **Modern ambient (openVJ):** cover blown-up full-screen (110%, `ImageFit.cover`, opacity `0.55×ambient`) κάτω από το tint· αμοιβαία αποκλειστικότητα Visual/Modern τηρείται από το state machine (§2.3) όπως πριν.
- **Seek-jump:** ο follower εκπέμπει άμεσο `/opendj/deck/N/state` όταν η θέση αποκλίνει >1s από την αναμενόμενη (hotcue/waveform), παρακάμπτοντας το 30Hz throttle μόνο για εκείνο το deck — διορθώνει την «μικρή καθυστέρηση seek» του M3.
- **Μνήμη:** επαληθεύτηκε ότι το `collect_garbage`/`retain_clips` του openVJ απελευθερώνει decoders + GPU textures σε unload/replace. Scripted acceptance (OSC injection απευθείας στη θύρα του openVJ — βλ. STEPS §9): idle **891 MB**, κορυφή με 1080p video **1.208 MB** (στόχος <3.5 GB ✔), unload → ffmpeg τερματίζεται, residual plateau σταθερό σε 2 κύκλους (όχι leak), κανένα orphan.
- **Bundle:** το `bundle-windows.ps1` αντιγράφει πλέον και `ffmpeg.exe`/`ffprobe.exe` δίπλα στο `openvj.exe` (το media `tool_path()` ελέγχει ήδη exe dir)· staging στο Temp\opencode\g2 ενημερώθηκε με τα νέα binaries.
- **Tests/builds:** ojv core `opendj` 6/6, ojv app `osc` 5/5, ojd `osc_events` 5/5· release/fast builds ✔. Εκκρεμεί μόνο ο οπτικός έλεγχος του Modern toggle από τον χειριστή.

---

## 5. Κριτήρια αποδοχής (Definition of Done, στο πραγματικό 855 G7)

1. Διπλό κλικ `openDJ.exe` → και οι δύο διεργασίες, μηδέν config, μηδέν ορατά παράθυρα openVJ.
2. Audio-only mp3/flac: στο Output Window είτε καθαρό beat-synced visual είτε Modern
   (cover αριστερά + απαλός φωτισμός φόντου στα χρώματα του cover + καλλιτέχνης/τίτλος) —
   ποτέ και τα δύο μαζί· αλλαγή από τα Settings με άμεση εφαρμογή, χωρίς restart.
3. .lrc: στίχοι συγχρονισμένοι πάνω από visual **και** πάνω από video.
4. mp4 στα Deck A & B: pitch, hotcues, crossfader με ±1 frame ακρίβεια @720p, crossfade
   ακολουθεί τα πραγματικά gains.
5. Συνδυασμένο RAM+VRAM < 3.5 GB (μετρημένο), μηδέν audio glitches σε 30λεπτη μίξη.
6. Κλείσιμο openDJ → κανένα orphan process.

---

## 6. Κίνδυνοι που παρακολουθούμε ρητά

- AMD driver: DX12-first Slint vs Vulkan fallback — ο staging δρόμος είναι backend-agnostic,
  γι' αυτό είναι πρώτος.
- FFmpeg διανομή: δυναμικά DLLs + GPL υποχρεώσεις στο bundle.
- Reverse/scratch σε H.264: περιορισμός v1 (§2.5), όχι κρυφό bug.
- Κρυφό παράθυρο vs true headless: απόφαση μετρημένη στο Gate G2, όχι με εικασία.
- Spout2 SDK: έλεγχος άδειας πριν το vendor· αν δεν περνάει, minimal reimplementation του
  sender protocol ή επιστροφή στη συζήτηση.

**Επόμενο βήμα:** έγκριση αυτού του πλάνου → εκκίνηση M1 spikes/builds (Build agent),
με αναφορά μόνο μετά και κάθε gate.
