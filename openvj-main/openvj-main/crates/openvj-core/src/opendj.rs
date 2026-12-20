//! What openVJ knows about the music playing in openDJ, from the events openDJ
//! sends over OSC (`/beat`, `/phrase`, `/deck/N/track`, `/deck/N/cue`).
//!
//! Tempo and beat phase still come from Ableton Link or MIDI clock; this adds
//! the music's structure: where the master deck is in its phrase, the phrase's
//! name, and the tracks loaded on the decks.

/// One event from openDJ, already decoded from its OSC message.
#[derive(Debug, Clone, PartialEq)]
pub enum DjEvent {
    /// A beat of the master deck: beat in the bar (1–4), bar in the phrase (from 1), BPM.
    Beat { beat: u32, bar: u32, bpm: f32 },
    /// The master deck started a phrase: Intro, Build, Drop, Breakdown, Chorus, Verse,
    /// Outro, or "Phrase" for a track without phrase analysis; its length in bars.
    Phrase { name: String, bars: u32 },
    /// Band levels of the master deck at its play position (from the
    /// track's stored analysis), 0..1. Sent ~30x/s while playing.
    Levels { bands: [f32; 4], overall: f32 },
    /// A track loaded on a deck (1-based).
    Track { deck: u32, title: String, artist: String, bpm: f32, key: String },
    /// A hot cue fired on a deck (1-based deck and cue number).
    Cue { deck: u32, cue: u32 },
    /// A deck loaded (or emptied) a track in openDJ (1-based), with its file path.
    Load { deck: u32, path: String, duration: f64, bpm: f32, first_beat: f64 },
    /// A deck's transport: position in track seconds, signed speed, playing.
    DeckState { deck: u32, seconds: f64, speed: f32, playing: bool },
    /// Crossfader position (-1..1) and the gain of every deck, worked out by openDJ.
    XFade { x: f32, gains: Vec<f32> },
    /// A deck's lyrics document begins: `count` lines follow, timing 0=plain, 1=lines, 2=words.
    LyricsBegin { deck: u32, count: usize, timing: u8 },
    /// One timed lyric line (start/end in track seconds, -1 when untimed).
    LyricsLine { deck: u32, index: usize, start: f64, end: f64, text: String, words: Vec<(f64, f64, String)> },
    /// The lyrics document is complete.
    LyricsEnd { deck: u32 },
    /// The deck has no lyrics.
    LyricsClear { deck: u32 },
    /// The deck's cover art, as a temp PPM path (empty when none).
    Cover { deck: u32, path: String },
    /// openDJ wants the output window shown (or hidden).
    Output { visible: bool },
    /// How openDJ's output window looks for audio-only decks (mode, ambient 0..100),
    /// plus the karaoke look: on/off, layout (0 vertical, 1 horizontal), sung
    /// colour index, fill (0 word by word, 1 whole line) and font size.
    Mode {
        audio_mode: String,
        ambient: f32,
        karaoke_on: bool,
        karaoke_layout: u8,
        karaoke_color: u8,
        karaoke_fill: u8,
        karaoke_font: f32,
        karaoke_cover_bg: bool,
    },
    /// Which built-in generator/effect openDJ's Visual page picked; the host
    /// resolves "random" before sending, and an empty `fx` means no effect.
    /// `transition` is a playlist transition style id ("crossfade", "cut",
    /// "fade_through_black"), already resolved host-side.
    Visual {
        generator: String,
        fx: String,
        transition: String,
        /// How long the switch runs, in seconds; 0 = the sidecar's default.
        transition_secs: f32,
    },
}

/// A track loaded on one of openDJ's decks.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DjTrack {
    pub title: String,
    pub artist: String,
    pub bpm: f32,
    /// The key as openDJ writes it ("8A", "Am", "F#m"…).
    pub key: String,
}

/// One deck's loaded track and transport, as openVJ last heard it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DjDeckState {
    pub path: String,
    pub duration: f64,
    pub bpm: f32,
    pub first_beat: f64,
    pub seconds: f64,
    pub speed: f32,
    pub playing: bool,
    pub loaded: bool,
    /// The track's timed lyrics, as openDJ sent them on load.
    pub lyrics: Vec<DjLine>,
    /// 0 = plain (untimed), 1 = lines, 2 = words.
    pub lyrics_timing: u8,
    /// Temp PPM of the track's cover art (empty when none).
    pub cover_path: String,
}

/// One timed lyric line of a deck's track.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DjLine {
    /// Line start in track seconds (-1 when untimed).
    pub start: f64,
    /// Line end in track seconds (-1 when untimed).
    pub end: f64,
    pub text: String,
    /// (start, end, word) per word, in track seconds.
    pub words: Vec<(f64, f64, String)>,
}

/// openDJ's master deck as openVJ last heard it.
#[derive(Debug, Clone, Default)]
pub struct DjState {
    /// Beat in the bar (1–4) of the last `/beat`; 0 before the first.
    pub beat: u32,
    /// Bar in the phrase (from 1) of the last `/beat`; 0 before the first.
    pub bar: u32,
    pub bpm: f32,
    /// The current phrase's name, once a `/phrase` arrived.
    pub phrase: Option<String>,
    /// The current phrase's length in bars, once a `/phrase` arrived.
    pub phrase_bars: u32,
    /// Tracks by deck (index 0 = deck 1).
    pub decks: Vec<Option<DjTrack>>,
    /// The deck whose track matches the master deck's tempo best, if any.
    pub master_deck: Option<usize>,
    /// Counts every phrase start, so callers can tell a new phrase from the same one.
    pub phrase_count: u64,
    /// Counts every hot cue, with the last one fired.
    pub cue_count: u64,
    pub last_cue: Option<(u32, u32)>,
    /// Loaded track and transport by deck (index 0 = deck 1).
    pub deck_state: Vec<Option<DjDeckState>>,
    /// Crossfader position and per-deck gains from the last `/opendj/mixer/crossfader`.
    pub xfade_x: f32,
    pub xfade_gains: Vec<f32>,
    /// Counts loads and deck-state updates, so callers can spot changes.
    pub load_count: u64,
    pub state_count: u64,
    /// openDJ wants the output window shown.
    pub output_visible: bool,
    /// How the output looks for audio-only decks: "visual" or "modern".
    pub audio_mode: String,
    /// Ambient level 0..100 for the modern look.
    pub ambient: f32,
    /// Timed lyrics show beside the cover on the output (off until the
    /// first mode message says otherwise).
    pub karaoke_on: bool,
    /// Karaoke layout: 0 = vertical (cover left, lyrics right), 1 = horizontal.
    pub karaoke_layout: u8,
    /// Sung-word colour index into openDJ's karaoke palette.
    pub karaoke_color: u8,
    /// How the line lights up: 0 = word by word, 1 = whole line.
    pub karaoke_fill: u8,
    /// Karaoke font size as picked (14/16/18); 0 = unspecified, use 16.
    pub karaoke_font: f32,
    /// Cover art as the karaoke background; off = dark cover-colour tint.
    pub karaoke_cover_bg: bool,
    /// The generator openDJ's Visual page picked last (host-resolved id).
    pub visual_gen: String,
    /// The effect openDJ's Visual page picked last (host-resolved id, empty = none).
    pub visual_fx: String,
    /// The transition style openDJ's Visual page picked last (host-resolved id).
    pub visual_transition: String,
    /// How long that transition runs, in seconds (0 = default).
    pub visual_transition_secs: f32,
    /// Counts every Visual pick, so callers can spot changes.
    pub visual_count: u64,
    /// Latest band levels from openDJ (see [`DjEvent::Levels`]).
    pub levels: [f32; 4],
    /// Latest overall level from openDJ.
    pub levels_overall: f32,
    /// Counts every Levels event, so callers can spot staleness.
    pub levels_count: u64,
}

impl DjState {
    /// Takes one event into the state.
    pub fn apply(&mut self, event: DjEvent) {
        match event {
            DjEvent::Beat { beat, bar, bpm } => {
                // A bar number lower than the last one without a `/phrase` means a phrase
                // started that openDJ didn't name (its first phrase, or a jump).
                if bar < self.bar && bar <= 1 && self.phrase.is_some() {
                    self.phrase = None;
                    self.phrase_bars = 0;
                }
                self.beat = beat;
                self.bar = bar;
                self.bpm = bpm;
                self.master_deck = self.guess_master();
            }
            DjEvent::Phrase { name, bars } => {
                self.phrase = Some(name);
                self.phrase_bars = bars;
                self.bar = 1;
                self.beat = 1;
                self.phrase_count += 1;
            }
            DjEvent::Levels { bands, overall } => {
                self.levels = bands;
                self.levels_overall = overall;
                self.levels_count += 1;
            }
            DjEvent::Track { deck, title, artist, bpm, key } => {
                let i = deck.saturating_sub(1) as usize;
                if i >= 16 {
                    return;
                }
                if self.decks.len() <= i {
                    self.decks.resize(i + 1, None);
                }
                self.decks[i] = Some(DjTrack { title, artist, bpm, key });
                self.master_deck = self.guess_master();
            }
            DjEvent::Cue { deck, cue } => {
                self.last_cue = Some((deck, cue));
                self.cue_count += 1;
            }
            DjEvent::Load { deck, path, duration, bpm, first_beat } => {
                let i = deck.saturating_sub(1) as usize;
                if i >= 16 {
                    return;
                }
                if self.deck_state.len() <= i {
                    self.deck_state.resize(i + 1, None);
                }
                let prev = self.deck_state[i].clone().unwrap_or_default();
                let mut s = DjDeckState {
                    path,
                    duration,
                    bpm,
                    first_beat,
                    seconds: prev.seconds,
                    speed: prev.speed,
                    playing: prev.playing,
                    loaded: false,
                    lyrics: vec![],
                    lyrics_timing: 0,
                    cover_path: String::new(),
                };
                // A load with an empty path is an unload.
                s.loaded = !s.path.is_empty();
                self.deck_state[i] = Some(s);
                self.load_count += 1;
            }
            DjEvent::DeckState { deck, seconds, speed, playing } => {
                let i = deck.saturating_sub(1) as usize;
                if i >= 16 {
                    return;
                }
                if self.deck_state.len() <= i {
                    self.deck_state.resize(i + 1, None);
                }
                let s = self.deck_state[i].get_or_insert_with(Default::default);
                s.seconds = seconds;
                s.speed = speed;
                s.playing = playing;
                self.state_count += 1;
            }
            DjEvent::XFade { x, gains } => {
                self.xfade_x = x;
                self.xfade_gains = gains;
            }
            DjEvent::LyricsBegin { deck, count, timing } => {
                let i = deck.saturating_sub(1) as usize;
                if i >= 16 {
                    return;
                }
                if self.deck_state.len() <= i {
                    self.deck_state.resize(i + 1, None);
                }
                let s = self.deck_state[i].get_or_insert_with(Default::default);
                s.lyrics.clear();
                s.lyrics.resize(count, DjLine::default());
                s.lyrics_timing = timing;
            }
            DjEvent::LyricsLine { deck, index, start, end, text, words } => {
                let i = deck.saturating_sub(1) as usize;
                if i >= 16 {
                    return;
                }
                if self.deck_state.len() <= i {
                    self.deck_state.resize(i + 1, None);
                }
                let s = self.deck_state[i].get_or_insert_with(Default::default);
                if s.lyrics.len() <= index {
                    s.lyrics.resize(index + 1, DjLine::default());
                }
                s.lyrics[index] = DjLine { start, end, text, words };
            }
            DjEvent::LyricsEnd { .. } => {}
            DjEvent::LyricsClear { deck } => {
                let i = deck.saturating_sub(1) as usize;
                if let Some(Some(s)) = self.deck_state.get_mut(i) {
                    s.lyrics.clear();
                    s.lyrics_timing = 0;
                }
            }
            DjEvent::Cover { deck, path } => {
                let i = deck.saturating_sub(1) as usize;
                if i >= 16 {
                    return;
                }
                if self.deck_state.len() <= i {
                    self.deck_state.resize(i + 1, None);
                }
                self.deck_state[i].get_or_insert_with(Default::default).cover_path = path;
            }
            DjEvent::Output { visible } => {
                self.output_visible = visible;
            }
            DjEvent::Mode {
                audio_mode,
                ambient,
                karaoke_on,
                karaoke_layout,
                karaoke_color,
                karaoke_fill,
                karaoke_font,
                karaoke_cover_bg,
            } => {
                self.audio_mode = audio_mode;
                self.ambient = ambient;
                self.karaoke_on = karaoke_on;
                self.karaoke_layout = karaoke_layout;
                self.karaoke_color = karaoke_color;
                self.karaoke_fill = karaoke_fill;
                self.karaoke_font = karaoke_font;
                self.karaoke_cover_bg = karaoke_cover_bg;
            }
            DjEvent::Visual { generator, fx, transition, transition_secs } => {
                self.visual_gen = generator;
                self.visual_fx = fx;
                self.visual_transition = transition;
                self.visual_transition_secs = transition_secs;
                self.visual_count += 1;
            }
        }
    }

    /// The master deck's track, when openVJ can tell which deck that is.
    pub fn master_track(&self) -> Option<&DjTrack> {
        self.decks.get(self.master_deck?)?.as_ref()
    }

    /// The gain the crossfader gives one deck (index 0 = deck 1), before any arrived.
    pub fn deck_gain(&self, deck: usize) -> f32 {
        self.xfade_gains.get(deck).copied().unwrap_or(if deck == 0 { 1.0 } else { 0.0 })
    }

    /// The deck that should drive tempo: a playing, loaded deck with the
    /// highest crossfader gain; otherwise the loaded deck with the highest gain.
    pub fn master_deck_state(&self) -> Option<(usize, &DjDeckState)> {
        let loaded = self
            .deck_state
            .iter()
            .enumerate()
            .filter_map(|(i, s)| s.as_ref().filter(|s| s.loaded && s.bpm > 0.0).map(|s| (i, s)));
        loaded
            .clone()
            .filter(|(_, s)| s.playing)
            .max_by(|a, b| self.deck_gain(a.0).total_cmp(&self.deck_gain(b.0)))
            .or_else(|| loaded.max_by(|a, b| self.deck_gain(a.0).total_cmp(&self.deck_gain(b.0))))
    }

    /// How far through the current phrase the master deck is, 0 at its first beat
    /// to just under 1 at its last; None until a phrase with a length arrived.
    pub fn phrase_position(&self) -> Option<f32> {
        if self.phrase.is_none() || self.phrase_bars == 0 || self.bar == 0 {
            return None;
        }
        let beats = (self.phrase_bars * 4) as f32;
        let done = ((self.bar - 1) * 4 + self.beat.clamp(1, 4) - 1) as f32;
        Some((done / beats).clamp(0.0, 1.0))
    }

    /// A short label for the toolbar: "DROP 5/16", "BAR 3", or "" before the first beat.
    pub fn label(&self) -> String {
        match (&self.phrase, self.bar) {
            (_, 0) => String::new(),
            (Some(name), bar) if self.phrase_bars > 0 => {
                format!("{} {}/{}", name.to_uppercase(), bar.min(self.phrase_bars), self.phrase_bars)
            }
            (Some(name), bar) => format!("{} {}", name.to_uppercase(), bar),
            (None, bar) => format!("BAR {bar}"),
        }
    }

    /// openDJ doesn't say which deck is the master, so pick the loaded deck whose BPM
    /// is closest to the beat's (allowing for the tempo fader, half and double time).
    /// With only one loaded deck, that one.
    fn guess_master(&self) -> Option<usize> {
        let loaded: Vec<(usize, &DjTrack)> =
            self.decks.iter().enumerate().filter_map(|(i, t)| t.as_ref().map(|t| (i, t))).collect();
        if loaded.len() == 1 {
            return Some(loaded[0].0);
        }
        if self.bpm <= 0.0 {
            return self.master_deck;
        }
        let distance = |t: &DjTrack| {
            if t.bpm <= 0.0 {
                return f32::MAX;
            }
            [0.5, 1.0, 2.0].iter().map(|m| (t.bpm * m / self.bpm).ln().abs()).fold(f32::MAX, f32::min)
        };
        loaded
            .iter()
            .map(|&(i, t)| (i, distance(t)))
            .filter(|&(_, d)| d < 0.1)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
            .or(self.master_deck)
    }
}

/// A key's place on the Camelot wheel: (1–12, minor). Reads Camelot ("8A", "12B"),
/// Open Key ("1m", "6d") and standard names ("Am", "F#m", "Bb", "C# minor", "Ebmaj").
pub fn camelot(key: &str) -> Option<(u8, bool)> {
    let k = key.trim();
    if k.is_empty() {
        return None;
    }
    let lower = k.to_ascii_lowercase();
    // Camelot: number then A (minor) or B (major).
    if let Some(n) = lower
        .strip_suffix('a')
        .or_else(|| lower.strip_suffix('b'))
        .and_then(|n| n.parse::<u8>().ok())
        .filter(|n| (1..=12).contains(n))
    {
        return Some((n, lower.ends_with('a')));
    }
    // Open Key: number then m (minor) or d (major); 1m = 6A (A minor), 1d = 6B (C major).
    if let Some(n) = lower
        .strip_suffix('m')
        .or_else(|| lower.strip_suffix('d'))
        .and_then(|n| n.parse::<u8>().ok())
        .filter(|n| (1..=12).contains(n))
    {
        return Some(((n + 4) % 12 + 1, lower.ends_with('m')));
    }
    // Standard names.
    let mut chars = k.chars();
    let letter = chars.next()?.to_ascii_uppercase();
    let base: i32 = match letter {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    let rest = chars.as_str();
    // A sharp or flat sign right after the letter ("Bb" is B flat: no mode word starts with b).
    let (shift, rest) = if let Some(r) = rest.strip_prefix(['#', '♯']) {
        (1, r)
    } else if let Some(r) = rest.strip_prefix(['b', '♭']) {
        (-1, r)
    } else {
        (0, rest)
    };
    let mode = rest.trim();
    let minor = match mode.to_ascii_lowercase().as_str() {
        _ if mode == "M" => false,
        "" | "maj" | "major" => false,
        "m" | "min" | "minor" => true,
        _ => return None,
    };
    let pitch = (base + shift).rem_euclid(12) as usize;
    // Camelot numbers by pitch class: majors (B) and minors (A).
    const MAJOR: [u8; 12] = [8, 3, 10, 5, 12, 7, 2, 9, 4, 11, 6, 1];
    const MINOR: [u8; 12] = [5, 12, 7, 2, 9, 4, 11, 6, 1, 8, 3, 10];
    Some((if minor { MINOR[pitch] } else { MAJOR[pitch] }, minor))
}

/// A key as a value from 0 to 1 around the Camelot wheel (1A/1B at 0, 12A/12B at 11/12),
/// so neighbouring keys get neighbouring values: suited to driving a hue.
pub fn key_value(key: &str) -> Option<f32> {
    camelot(key).map(|(n, _)| (n - 1) as f32 / 12.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(deck: u32, bpm: f32, key: &str) -> DjEvent {
        DjEvent::Track { deck, title: format!("T{deck}"), artist: "A".into(), bpm, key: key.into() }
    }

    #[test]
    fn phrase_and_bars_make_a_label_and_a_position() {
        let mut s = DjState::default();
        assert_eq!(s.label(), "");
        s.apply(DjEvent::Beat { beat: 1, bar: 3, bpm: 124.0 });
        assert_eq!(s.label(), "BAR 3");
        assert_eq!(s.phrase_position(), None);
        s.apply(DjEvent::Phrase { name: "Drop".into(), bars: 16 });
        assert_eq!(s.phrase_count, 1);
        s.apply(DjEvent::Beat { beat: 1, bar: 1, bpm: 124.0 });
        assert_eq!(s.label(), "DROP 1/16");
        assert_eq!(s.phrase_position(), Some(0.0));
        s.apply(DjEvent::Beat { beat: 3, bar: 9, bpm: 124.0 });
        assert_eq!(s.label(), "DROP 9/16");
        assert!((s.phrase_position().unwrap() - 34.0 / 64.0).abs() < 1e-6);
    }

    #[test]
    fn an_unnamed_restart_forgets_the_phrase() {
        let mut s = DjState::default();
        s.apply(DjEvent::Phrase { name: "Build".into(), bars: 8 });
        s.apply(DjEvent::Beat { beat: 4, bar: 8, bpm: 128.0 });
        s.apply(DjEvent::Beat { beat: 1, bar: 1, bpm: 128.0 });
        assert_eq!(s.phrase, None);
        assert_eq!(s.label(), "BAR 1");
    }

    #[test]
    fn master_deck_is_the_one_at_the_beat_tempo() {
        let mut s = DjState::default();
        s.apply(track(1, 124.0, "8A"));
        assert_eq!(s.master_track().unwrap().title, "T1");
        s.apply(track(2, 140.0, "5B"));
        s.apply(DjEvent::Beat { beat: 1, bar: 1, bpm: 141.0 });
        assert_eq!(s.master_track().unwrap().title, "T2");
        // Half time still counts.
        s.apply(DjEvent::Beat { beat: 2, bar: 1, bpm: 62.5 });
        assert_eq!(s.master_track().unwrap().title, "T1");
    }

    #[test]
    fn loads_states_and_xfade_are_kept_per_deck() {
        let mut s = DjState::default();
        s.apply(DjEvent::Load { deck: 2, path: "clip.mp4".into(), duration: 321.0, bpm: 128.0, first_beat: 0.25 });
        s.apply(DjEvent::DeckState { deck: 2, seconds: 12.5, speed: -0.5, playing: true });
        s.apply(DjEvent::XFade { x: 0.5, gains: vec![0.25, 0.75] });
        let st = s.deck_state[1].as_ref().unwrap();
        assert_eq!((st.path.as_str(), st.duration, st.bpm, st.first_beat), ("clip.mp4", 321.0, 128.0, 0.25));
        assert_eq!((st.seconds, st.speed, st.playing, st.loaded), (12.5, -0.5, true, true));
        assert_eq!((s.load_count, s.state_count), (1, 1));
        assert_eq!((s.deck_gain(0), s.deck_gain(1)), (0.25, 0.75));
        assert_eq!(s.master_deck_state().map(|(i, _)| i), Some(1));
        // An unload clears the deck.
        s.apply(DjEvent::Load { deck: 2, path: String::new(), duration: 0.0, bpm: 0.0, first_beat: 0.0 });
        assert!(!s.deck_state[1].as_ref().unwrap().loaded);
        assert_eq!(s.master_deck_state(), None);
    }

    #[test]
    fn cues_count() {
        let mut s = DjState::default();
        s.apply(DjEvent::Cue { deck: 2, cue: 3 });
        assert_eq!((s.cue_count, s.last_cue), (1, Some((2, 3))));
    }

    #[test]
    fn keys_map_to_the_camelot_wheel() {
        assert_eq!(camelot("8A"), Some((8, true)));
        assert_eq!(camelot("12b"), Some((12, false)));
        assert_eq!(camelot("Am"), Some((8, true)));
        assert_eq!(camelot("C"), Some((8, false)));
        assert_eq!(camelot("F#m"), Some((11, true)));
        assert_eq!(camelot("Bb"), Some((6, false)));
        assert_eq!(camelot("Bbm"), Some((3, true)));
        assert_eq!(camelot("Eb minor"), Some((2, true)));
        assert_eq!(camelot("B"), Some((1, false)));
        assert_eq!(camelot("1m"), Some((6, true)));
        assert_eq!(camelot("1d"), Some((6, false)));
        assert_eq!(camelot(""), None);
        assert_eq!(camelot("H"), None);
        assert_eq!(key_value("1A"), Some(0.0));
        assert_eq!(key_value("7B"), Some(0.5));
    }
}
