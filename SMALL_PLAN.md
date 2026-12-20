# Πλάνο μικροαλλαγών (batch)

Μικρές αλλαγές συγκεντρώνονται εδώ, υλοποιούνται **μαζί** και βγαίνουν σε **ένα** CI build.
Όταν η λίστα κλείσει: υλοποίηση → cargo check (τοπικά) → mirror push → CI → δοκιμή → commit/push Forgejo.
Το αρχείο μένει uncommitted μέχρι την υλοποίηση (commit τότε, μαζί με τον κώδικα).

---

## 1. «Delete HQ stems» στο track menu (επιλεγμένα κομμάτια) — ΠΡΩΤΟ

**Τι:** Νέα ενέργεια στο δεξί κλικ μενού τραγουδιού που διαγράφει τα HQ stems
των επιλεγμένων tracks από το cache (`%LOCALAPPDATA%\openDJ\stems\<track folder>`).
Σήμερα υπάρχει μόνο το «Clear high quality stems» για ΌΛΑ στο Settings → Storage.

**Πού/πώς:**
- `crates/app/ui/library_menus.slint`: νέο `MenuLine` μετά το «Move to Folder…» (~γραμμή 933),
  κείμενο `count > 1 ? "Delete HQ Stems (" + count + ")" : "Delete HQ Stems"`,
  `clicked => LibraryEdit.delete-stems(track-row, track-last)`.
- `crates/app/ui/library_state.slint`: δήλωση callback `delete-stems(int, int)`.
- Rust handler (στο `browser/stem_files.rs`, δίπλα στο `install_stem_files`):
  `on_delete_stems(first, last)` → `picks.chosen(first, last, len)` →
  για κάθε track με `Source::File(path)` κάλεσε το engine helper →
  μήνυμα status: «Deleted HQ stems of N tracks (X MB freed)» ή «No HQ stems for these tracks».
- `crates/engine/src/cache.rs`: νέο `pub fn remove_stems(path: &Path) -> u64`
  (`stems_dir` είναι `pub(crate)` — επιστρέφει bytes που ελευθερώθηκαν, κάνει `remove_dir_all`).
  Αν ο φάκελος λείπει → 0.

**Σημειώσεις/κίνδυνοι:**
- Αν το τραγούδι είναι φορτωμένο σε deck, το deck κρατά το αντίγραφο στη μνήμη — κανένα πρόβλημα·
  στο επόμενο load θα ξαναγίνουν quick stems και τα HQ αυτόματα αργότερα.
- Streamed/remote πηγές παραλείπονται σιωπηλά (δεν έχουν stems στο cache).
- Χωρίς επιβεβαίωση (η διαγραφή stems είναι αναστρέψιμη — ξαναετοιμάζονται αυτόματα).

**Μέγεθος:** μικρό. **Εκτίμηση:** ~30 λεπτά υλοποίηση + το κοινό build.

## 2. write_cover στο background

**Τι:** Το `keep_cover` (`browser/info.rs:1908`) γράφει ακόμα συγχρονισμένα στο UI
thread (`tags::write_cover` στο :1915 — ξαναγράφει όλο το αρχείο· πάγωμα σε USB HDD),
όπως έκανε παλιά το tag edit πριν την ουρά `TagWrites`.

**Πού/πώς:**
- Νέο `TagMsg::Cover(PathBuf, usize, Vec<u8>)` στην ίδια ουρά/thread (`browser/info.rs`):
  το γράφει αμέσως (χωρίς debounce), αποτέλεσμα στο ίδιο results channel·
  το flush στο quit το καλύπτει κι αυτό.
- `keep_cover`: αντί για συγχρονισμένη εγγραφή → optimistic `art.set`/`album_art.set`
  αμέσως + enqueue· status «Saving the cover…» (ίδιο pattern με τα tag writes).
- Στο `poll_tag_writes`, με το Ok αποτελέσματος για το id: τα σημερινά post-steps
  (`adopt` + `db.save_info` + `cover_scan.add`)· με Err: status με το μήνυμα σφάλματος.
- Το Err string από το writer thread παίρνει prefix «Couldn't save the cover:» ώστε
  το poll να το δείχνει αυτούσιο.

**Σημειώσεις/κίνδυνοι:**
- Το `adopt` στο αποτέλεσμα ξαναδιαβάζει το αρχείο μία φορά (όπως και σήμερα) — μικρό
  hiccup μίας ανάγνωσης αντί για ολόκληρη εγγραφή στο UI thread.
- Cover writes με tag writes στο ίδιο αρχείο: σειριοποιούνται από τον ίδιο thread. OK.

**Μέγεθος:** μικρό-μεσαίο. **Εκτίμηση:** ~30-45 λεπτά υλοποίηση + το κοινό build.

## 3. Διατήρηση current track μετά το άδειασμα της αναζήτησης

**Τι:** Όταν ο χρήστης κάνει αναζήτηση, πατάει ένα τραγούδι στα αποτελέσματα και
μετά σβήνει το κείμενο από το πεδίο αναζήτησης, η λίστα επιστρέφει στο πρώτο
τραγούδι αντί να μείνει πάνω στο τραγούδι που είχε πατήσει.

**Αιτία:** Το `current-track` κρατιέται ως **αριθμός γραμμής** στο φιλτραρισμένο
αποτέλεσμα. Το `fill_rows` (`browser/rows.rs:756`) μετά το rebuild μόνο clampάρει
τον αριθμό στα όρια — δεν ξαναβρίσκει το τραγούδι. Έτσι το current δείχνει τη
γραμμή Νο 0/2 της πλήρους λίστας. (Τα picks διατηρούνται σωστά ανά id μέσω `repick`.)

**Πού/πώς:**
- `crates/app/src/browser/rows.rs`, `poll_search` (~γραμμή 510): όταν το νέο
  κείμενο είναι κενό ενώ το προηγούμενο `search` δεν ήταν, κάλεσε
  `refresh_rows_keeping_current()` αντί για `refresh_rows()`.
- Το `refresh_rows_keeping_current` (ήδη υπάρχει, χρησιμοποιείται στο re-sort)
  θυμάται το id του current τραγουδιού, ξαναχτίζει, βρίσκει τη νέα θέση και κάνει
  `set_current_track` — για streamed σειρές συγκρίνει με (title, artist, album).

**Σημειώσεις:**
- Αλλάζει μόνο το current/info row στο άδειασμα αναζήτησης· re-sort και αλλαγή
  node (view system) δεν επηρεάζονται.

**Μέγεθος:** μικρό (μερικές γραμμές). **Εκτίμηση:** ~10 λεπτά υλοποίηση + το κοινό build.

## 4. Visual page: default «Visual» + Transition chips σε δύο γραμμές

**Τι Α (default):** Στο Settings → Visual, το segmented «Audio-only output»
(Visual/Modern, `prefs.rs:1565`) να έχει ως προεπιλογή το **Visual** — ρητά και μόνιμα.
Σήμερα το Visual είναι default μόνο ως fallback: unset → Visual στο UI
(`prefs.rs:1564`, `modern = string == "modern"`) και unset → "visual" στον follower
(`osc_events.rs:371`), αλλά τίποτα δεν το γράφει στα settings.

**Πού/πώς Α:**
- `crates/app/src/sidecar.rs`, `install()`: αν το `output_audio_mode` λείπει/είναι
  κενό, γράψε `"visual"` (stored default, ίδια συμπεριφορά από εκεί και πέρα παντού).
- Σημείωση: αν στο μηχάνημα υπάρχει ήδη stored `"modern"`, το guard δεν το αλλάζει
  (δεν παρακάμπτουμε επιλογή χρήστη) — ένα κλικ «Visual» στο segmented το μονιμοποιεί.

**Τι Β (chips):** Τα chips του «Transition» (7 `TRANSITION_IDS` + Random = 8,
μία σειρά στο `prefs.rs:1634`) σπρώχνονται. Σπάσιμο σε **δύο γραμμές**, όπως ήδη
γίνεται στο Generator (`VISUAL_GEN_A/B`, `prefs.rs:1597`).

**Πού/πώς Β:**
- `crates/app/src/sidecar.rs`: νέα keys `TRANSITION_A` / `TRANSITION_B`
  (μόνο μεταφορείς της επιλογής, όπως τα VISUAL_GEN_A/B).
- `crates/app/src/prefs.rs` (~1627): δύο PrefItem — σειρά Α οι πρώτοι 4
  (Crossfade, Cut, Fade through black, Wipe) με τίτλο «Transition»· σειρά Β οι
  υπόλοιποι 3 + Random (Slide, Dissolve, Zoom crossfade, Random) χωρίς τίτλο.
  `chosen` ανά σειρά από το stored id (random → τελευταία θέση της Β· άγνωστο →
  Α: 0, Β: −1, ίδιο pattern με `gen_pos`).
- `crates/app/src/prefs/events.rs` (~587): δύο arms για TRANSITION_A/B που γράφουν
  το ίδιο `TRANSITION` setting (pattern των VISUAL_GEN_A/B στο :555).

**Μέγεθος:** μικρό-μεσαίο. **Εκτίμηση:** ~30 λεπτά υλοποίηση + το κοινό build.

---

## 5. Karaoke: κενή οθόνη πάνω σε κενή γραμμή LRC (intro/break)

**Πρόβλημα:** LRC αρχεία που ξεκινούν με κενή timestamped γραμμή (π.χ. `[00:00.00]`) δείχνουν
τον πρώτο στίχο στην οθόνη karaoke από την αρχή του intro, αντί να μείνει κενό.

**Αιτία:** το parse κρατάει τις κενές γραμμές, το `sung()` τις αποκλείει, αλλά το `screen()`
προωθεί πάντα την επόμενη γραμμή με στίχο ως κεντρική και την δείχνει ολόκληρη στο `rest`
(ακόμη και πολύ πριν την ώρα της· dots μόνο στα τελευταία 4 beats).

**Σχεδιασμός (εγκρίθηκε από τον χρήστη):**
- `crates/app/src/browser/lyrics/karaoke.rs` `screen()` (~239, το `else` κλαδί «δεν τραγουδάει»):
  αν η τρέχουσα γραμμή είναι κενή-κείμενο (spacer) ή δεν υπάρχει ακόμη τρέχουσα (πριν την πρώτη
  timestamped γραμμή) → κενή οθόνη: επιστροφή `Screen` με μόνο `count_in` όταν είμαστε μέσα στο
  παράθυρο των 4 beats πριν τον focus στίχο (ίδιος υπολογισμός όπως τώρα), όλα τα υπόλοιπα κενά
  (`rest`/`before`/`next`/`after` κενά).
- Στα κανονικά κενά **μετά** από τραγουδισμένη γραμμή (instrumental break χωρίς spacer γραμμή)
  η συμπεριφορά μένει όπως είναι (δείχνει την επόμενη). Spacer γραμμή στη μέση του τραγουδιού
  = σκόπιμο κενό break.
- **Test:** το υπάρχον test "Long before: the first line waits, with no count yet" (~779) θα
  αλλάξει προσδοκία (κενή οθόνη)· προσθήκη case με leading `[00:00.00]` κενή γραμμή.

**Μέγεθος:** μικρό. **Εκτίμηση:** ~15 λεπτά υλοποίηση + το κοινό build.

---

## 6. Visuals συγχρονισμός έντασης (levels από openDJ μέσω OSC)

**Τι:** Τα visuals στο sidecar (openVJ) να αντιδρούν στην ένταση/συχνότητες της μουσικής,
όχι μόνο στο beat. Σήμερα στο sidecar mode τα band levels είναι πάντα μηδέν.

**Αιτία:** Το openDJ στέλνει ήδη `/beat` + `/phrase` (από το grid και τη θέση — ίδιο
συγχρονισμό με τα waveforms) αλλά κανένα level. Στο openVJ, ο Analyzer τροφοδοτείται
μόνο από πραγματική συσκευή ήχου (`update_audio`, `self.audio None` → spectrum None,
bands μηδέν)· το sidecar δεν ανοίγει ποτέ audio input.

**Πηγή δεδομένων (υπάρχει ήδη):** το analysis του track κρατά band peaks/RMS ανά
δευτερόλεπτο (`crates/engine/src/analysis.rs`, `per_second` slices — ίδια δεδομένα που
ζωγραφίζουν τα deck waveforms). Αντίστοιχα accessors `stems::levels(rate)` /
`vocals::Levels` δείχνουν το pattern ανά-θέση.

**Σχεδιασμός (εγκρίθηκε η επιλογή Α — levels από openDJ):**
- openDJ (`crates/app/src/osc_events.rs`, follower με master deck + position/speed):
  νέο OSC `/opendj/levels` ~30Hz (ή με την αλλαγή δευτερολέπτου): overall RMS +
  4 bands στο-position του master track από το analysis. Paused/stopped → ένα
  μηδενικό μήνυμα στην αλλαγή κατάστασης.
- openVJ core (`openvj-core/src/opendj.rs`): νέο `DjEvent::Levels` + πεδία στο
  `DjState` (+ timestamp· decay στο app αν stale >250ms). OSC parse στο
  `openvj-app/src/osc.rs` δίπλα στο `/beat`.
- openVJ app (`app.rs update_audio`): όταν δεν υπάρχει audio input αλλά υπάρχουν
  φρέσκα OSC levels → χτίσε `ModInputs` από το DjState (bands + overall·
  hits/presence/clock συνθετικά από το level, με τον ίδιο smoothing τύπο του
  Analyzer). Standalone λειτουργία με πραγματική είσοδο: αμετάβλητη.
- Αν κατά την υλοποίηση λείπει accessor για bands ανά θέση πάνω στο Track,
  προστίθεται μικρό accessor πάνω στα υπάρχοντα analysis data (κανένα νέο FFT).

**Σημειώσεις:** τα analysis bands είναι της πηγής (όχι μετά EQ/stems) — για visuals
είναι το σωστό (συγχρονισμένα με τη θέση, δουλεύουν και με scratch/tempo).
Αντίθετη εναλλακτική (απορρίφθηκε): WASAPI loopback μέσα στο openVJ.

**Μέγεθος:** μεσαίο (και στις δύο πλευρές). **Εκτίμηση:** ~1-1,5 ώρα υλοποίηση + το κοινό build.

---

## Προς προσθήκη από τον χρήστη

_(κενό — προσθέτουμε εδώ ό,τι άλλο προκύψει πριν το batch)_
