//! OSC events for visuals and lights: `/beat` and `/phrase` from the
//! master deck, `/deck/N/track` when a track loads and `/deck/N/cue` when
//! a hot cue fires.
//!
//! [`Follower`] works out the events from where the decks are; [`spawn`]
//! runs it on a thread of its own about 200 times a second while OSC is
//! on, from the same play positions the waveforms are drawn at, so a beat
//! goes out within a few milliseconds of the audio buffer that plays it.
//! It only reads: no lock the audio thread takes, nothing written.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use opendj_control::{ControlHandle, ControlRegistry};
use opendj_engine::engine::xfader_gains;
use opendj_engine::track::Source;
use opendj_engine::{LoadedTracks, Track, VisualPositions, NUM_DECKS};
use opendj_osc::{OscMessage, OscType};
use opendj_waveform::PhraseKind;

use crate::beat_counter;

/// How often the decks are looked at.
const PERIOD: Duration = Duration::from_millis(5);
/// How often deck state and crossfader gains go out (~30 Hz).
const STATE_PERIOD: Duration = Duration::from_millis(33);
/// Hot cues watched per deck (those the registry has).
const HOT_CUES: usize = 36;

/// What one deck is doing at a moment.
#[derive(Clone, Default)]
pub struct DeckNow {
    pub track: Option<Arc<Track>>,
    /// Track seconds and speed (1 at the track's own tempo, 0 paused).
    pub seconds: f64,
    pub speed: f64,
    pub playing: bool,
}

/// A track and its phrases, found once.
type TrackPhrases = (Arc<Track>, Vec<(f64, PhraseKind)>);

/// A hot cue's activate control and the version last seen.
struct Cue {
    number: usize,
    handle: ControlHandle,
    seen: u32,
}

/// The crossfader controls the gains are worked out from.
struct XFade {
    pos: ControlHandle,
    shape: ControlHandle,
    cut_in: ControlHandle,
    reverse: ControlHandle,
    enabled: ControlHandle,
    autodj: ControlHandle,
    external: ControlHandle,
}

impl XFade {
    fn find(registry: &ControlRegistry) -> Option<Self> {
        Some(Self {
            pos: registry.get("[Master]", "crossfader")?,
            shape: registry.get("[Mixer Profile]", "xFaderShape")?,
            cut_in: registry.get("[Mixer Profile]", "xFaderCutIn")?,
            reverse: registry.get("[Mixer Profile]", "xFaderReverse")?,
            enabled: registry.get("[Mixer]", "crossfader_enabled")?,
            autodj: registry.get("[AutoDJ]", "enabled")?,
            external: registry.get("[Master]", "external_mixer")?,
        })
    }
}

/// `/opendj/visual` for a raw Visual-page pick, with `"random"` resolved to
/// a concrete generator/effect/transition id at push time (an empty effect
/// is none).
fn visual_message(graw: &str, fraw: &str, traw: &str, secs: f32) -> OscMessage {
    let g = resolve_gen(graw);
    let f = resolve_fx(fraw);
    let t = resolve_transition(traw);
    message(
        "/opendj/visual",
        vec![
            OscType::String(g),
            OscType::String(f),
            OscType::String(t),
            OscType::Float(secs),
        ],
    )
}

fn resolve_gen(raw: &str) -> String {
    if raw != "random"
        && crate::sidecar::GENERATOR_IDS
            .iter()
            .any(|(id, _)| *id == raw)
    {
        return raw.to_string();
    }
    pick(&crate::sidecar::GENERATOR_IDS).0.to_string()
}

fn resolve_fx(raw: &str) -> String {
    if raw == "none" || raw.is_empty() {
        return String::new();
    }
    if raw != "random" && crate::sidecar::EFFECT_IDS.iter().any(|(id, _)| *id == raw) {
        return raw.to_string();
    }
    pick(&crate::sidecar::EFFECT_IDS).0.to_string()
}

fn resolve_transition(raw: &str) -> String {
    if raw != "random"
        && crate::sidecar::TRANSITION_IDS
            .iter()
            .any(|(id, _)| *id == raw)
    {
        return raw.to_string();
    }
    pick(&crate::sidecar::TRANSITION_IDS).0.to_string()
}

static VISUAL_SEED: AtomicU64 = AtomicU64::new(0);

/// A pseudo-random entry: xorshift over the call count and the clock —
/// enough "roll again" variety without pulling in a rand dependency.
fn pick<'a>(ids: &'a [(&'a str, &'a str)]) -> &'a (&'a str, &'a str) {
    let tick = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let prev = VISUAL_SEED.fetch_add(0x9E37_79B9_7F4A_7C15, Ordering::Relaxed) ^ tick;
    let mut x = prev | 1;
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    &ids[(x as usize) % ids.len()]
}

pub struct Follower {
    /// The master deck: the one playing, or with several, the one that
    /// started first (as Ableton Link follows).
    master: Option<usize>,
    /// The master's last beat (deck, beat number from the first beat).
    beat: Option<(usize, i64)>,
    /// The master's last phrase (deck, phrase number from 1).
    phrase: Option<(usize, i64)>,
    loaded: [Option<Arc<Track>>; NUM_DECKS],
    phrases: [Option<TrackPhrases>; NUM_DECKS],
    cues: Vec<Vec<Cue>>,
    xfade: Option<XFade>,
    orientation: Vec<Option<ControlHandle>>,
    state_at: Option<Instant>,
    /// Each deck's last observed (seconds, speed, when): a position jump
    /// bigger than a second from where it should be (hot cue, seek,
    /// scratch) sends that deck's state at once instead of waiting for
    /// the throttled tick, so a video deck lands on the new frame now.
    pos_seen: [Option<(f64, f64, Instant)>; NUM_DECKS],
    /// Last mode (audio_mode, ambient, karaoke on/layout/color/fill/font)
    /// sent to the sidecar, for edge detection.
    mode_sent: Option<(String, i32, bool, i32, i32, i32, f32, bool)>,
    /// Last output visibility sent to the sidecar.
    output_sent: Option<bool>,
    /// Last raw Visual-page pick (generator, effect, transition, secs) pushed
    /// to the sidecar: "random" stays unresolved here so a track change can
    /// re-roll it.
    visual_sel: Option<(String, String, String, f32)>,
    /// When the last `/opendj/levels` went out (throttled to ~30 Hz).
    levels_sent: Instant,
}

impl Follower {
    /// Starts from what's loaded now, so only later loads are announced.
    pub fn new(registry: &ControlRegistry, loaded: [Option<Arc<Track>>; NUM_DECKS]) -> Self {
        let cues = (0..NUM_DECKS)
            .map(|d| {
                (1..=HOT_CUES)
                    .filter_map(|n| {
                        let handle = registry.get(
                            &format!("[Channel{}]", d + 1),
                            &format!("hotcue_{n}_activate"),
                        )?;
                        Some(Cue {
                            number: n,
                            seen: handle.version(),
                            handle,
                        })
                    })
                    .collect()
            })
            .collect();
        let xfade = XFade::find(registry);
        let orientation: Vec<Option<ControlHandle>> = (0..NUM_DECKS)
            .map(|d| registry.get(&format!("[Channel{}]", d + 1), "orientation"))
            .collect();
        Self {
            master: None,
            beat: None,
            phrase: None,
            loaded,
            phrases: Default::default(),
            cues,
            xfade,
            orientation,
            state_at: None,
            pos_seen: Default::default(),
            mode_sent: None,
            output_sent: None,
            visual_sel: None,
            levels_sent: Instant::now(),
        }
    }

    /// The events since the last step.
    pub fn step(&mut self, decks: &[DeckNow; NUM_DECKS]) -> Vec<OscMessage> {
        let mut out = Vec::new();
        let mut visual_pushed = false;
        for (d, now) in decks.iter().enumerate() {
            let changed = match (&self.loaded[d], &now.track) {
                (Some(a), Some(b)) => !Arc::ptr_eq(a, b),
                (None, None) => false,
                _ => true,
            };
            if changed {
                self.loaded[d] = now.track.clone();
                if let Some(t) = &now.track {
                    out.push(message(
                        &format!("/deck/{}/track", d + 1),
                        vec![
                            OscType::String(t.title.clone()),
                            OscType::String(t.artist.clone()),
                            OscType::Float(t.bpm as f32),
                            OscType::String(t.key.clone()),
                        ],
                    ));
                    let path = match &t.source {
                        Source::File(p) => p.to_string_lossy().into_owned(),
                        Source::Synth { .. } => String::new(),
                        // Fork: upstream 0.9.9 streams carry no local path.
                        Source::Stream { .. } => String::new(),
                    };
                    out.push(message(
                        &format!("/opendj/deck/{}/load", d + 1),
                        vec![
                            OscType::String(path),
                            OscType::Double(t.duration),
                            OscType::Float(t.bpm as f32),
                            OscType::Double(t.first_beat),
                        ],
                    ));
                    if crate::sidecar::enabled() {
                        if crate::sidecar::karaoke_on() {
                            send_deck_lyrics(&mut out, d, t);
                        } else {
                            out.push(message(
                                &format!("/opendj/deck/{}/lyrics/clear", d + 1),
                                vec![],
                            ));
                        }
                        send_deck_cover(&mut out, d + 1, t);
                    }
                } else {
                    out.push(message(
                        &format!("/opendj/deck/{}/load", d + 1),
                        vec![
                            OscType::String(String::new()),
                            OscType::Double(0.0),
                            OscType::Float(0.0),
                            OscType::Double(0.0),
                        ],
                    ));
                    if crate::sidecar::enabled() {
                        out.push(message(
                            &format!("/opendj/deck/{}/lyrics/clear", d + 1),
                            vec![],
                        ));
                        out.push(message(
                            &format!("/opendj/deck/{}/cover", d + 1),
                            vec![OscType::String(String::new())],
                        ));
                    }
                }
            }
            for cue in &mut self.cues[d] {
                let v = cue.handle.version();
                if v != cue.seen {
                    // Pressed now, or pressed and let go since the last look.
                    let pressed = cue.handle.get_bool() || v.wrapping_sub(cue.seen) >= 2;
                    cue.seen = v;
                    if pressed {
                        out.push(message(
                            &format!("/deck/{}/cue", d + 1),
                            vec![OscType::Int(cue.number as i32)],
                        ));
                    }
                }
            }
        }
        // A position jump (seek, hot cue, scratch past the waveform's
        // extension) goes out at once for that deck alone; otherwise the
        // video sidecar would sit on the old frame until the next tick.
        let mut jumped = [false; NUM_DECKS];
        for (d, now) in decks.iter().enumerate() {
            if now.track.is_none() {
                self.pos_seen[d] = None;
                continue;
            }
            if let Some((secs, speed, at)) = self.pos_seen[d] {
                let expected = secs + at.elapsed().as_secs_f64() * speed;
                if (now.seconds - expected).abs() > 1.0 {
                    jumped[d] = true;
                    out.push(message(
                        &format!("/opendj/deck/{}/state", d + 1),
                        vec![
                            OscType::Double(now.seconds),
                            OscType::Float(now.speed as f32),
                            OscType::Int(now.playing as i32),
                        ],
                    ));
                }
            }
            self.pos_seen[d] = Some((now.seconds, now.speed, Instant::now()));
        }
        // Deck state and crossfader gains at ~30 Hz: the position a video
        // sidecar locks its frames to, and where the fader is between them.
        if self.state_at.is_none_or(|t| t.elapsed() >= STATE_PERIOD) {
            self.state_at = Some(Instant::now());
            for (d, now) in decks.iter().enumerate() {
                if now.track.is_some() && !jumped[d] {
                    out.push(message(
                        &format!("/opendj/deck/{}/state", d + 1),
                        vec![
                            OscType::Double(now.seconds),
                            OscType::Float(now.speed as f32),
                            OscType::Int(now.playing as i32),
                        ],
                    ));
                }
            }
            if let Some(xf) = &self.xfade {
                let mut x = xf.pos.get() as f32;
                if xf.reverse.get_bool() {
                    x = -x;
                }
                let sides = xfader_gains(x, xf.shape.get() as u8, xf.cut_in.get() as f32);
                let on = xf.enabled.get_bool() || xf.autodj.get_bool();
                let external = xf.external.get_bool();
                let mut args = vec![OscType::Double(x as f64)];
                for d in 0..NUM_DECKS {
                    let o = self
                        .orientation
                        .get(d)
                        .and_then(|h| h.as_ref())
                        .map_or(1.0, |h| h.get());
                    let g = if !on || external {
                        1.0
                    } else {
                        match o.round() as i32 {
                            0 => sides[0],
                            2 => sides[1],
                            _ => 1.0,
                        }
                    };
                    args.push(OscType::Float(g));
                }
                out.push(message("/opendj/mixer/crossfader", args));
            }
            if crate::sidecar::enabled() {
                let mode = {
                    let m = crate::settings::string(crate::sidecar::AUDIO_MODE);
                    if m.is_empty() {
                        "visual".to_string()
                    } else {
                        m
                    }
                };
                let ambient = crate::settings::number(crate::sidecar::AMBIENT, 70.0) as i32;
                // The karaoke look on the output: the switch, the layout and
                // the karaoke screen's own sung colour and fill, plus the
                // font size. Layout 0 = vertical, 1 = horizontal.
                let kon = crate::sidecar::karaoke_on();
                let klayout =
                    if crate::settings::string(crate::sidecar::KARAOKE_LAYOUT) == "horizontal" {
                        1
                    } else {
                        0
                    };
                let klook = crate::karaoke_look::Look::from_settings(&crate::settings::load());
                let kcolor = klook.color_index() as i32;
                let kfill = if klook.whole_line { 1 } else { 0 };
                let kfont =
                    (crate::settings::number(crate::sidecar::KARAOKE_FONT, 28.0) as f32).max(28.0);
                let kbg = crate::settings::flag(crate::sidecar::KARAOKE_COVER_BG, true);
                let sent = (
                    mode.clone(),
                    ambient,
                    kon,
                    klayout,
                    kcolor,
                    kfill,
                    kfont,
                    kbg,
                );
                let mode_changed = self.mode_sent.as_ref() != Some(&sent);
                if mode_changed {
                    out.push(message(
                        "/opendj/mode",
                        vec![
                            OscType::String(mode.clone()),
                            OscType::Float(ambient as f32),
                            OscType::Int(kon as i32),
                            OscType::Int(klayout),
                            OscType::Int(kcolor),
                            OscType::Int(kfill),
                            OscType::Float(kfont),
                            OscType::Int(kbg as i32),
                        ],
                    ));
                    self.mode_sent = Some(sent);
                    // A karaoke change (switching lyrics back on, say) re-sends
                    // the loaded decks' lyrics, which were gated off while the
                    // switch was off.
                    if kon {
                        for (d, now) in decks.iter().enumerate() {
                            if let Some(t) = &now.track {
                                send_deck_lyrics(&mut out, d, t);
                            }
                        }
                    } else {
                        for (d, now) in decks.iter().enumerate() {
                            if now.track.is_some() {
                                out.push(message(
                                    &format!("/opendj/deck/{}/lyrics/clear", d + 1),
                                    vec![],
                                ));
                            }
                        }
                    }
                }
                let want = crate::sidecar::output_wanted();
                let output_changed = self.output_sent != Some(want);
                if output_changed {
                    out.push(message("/opendj/output", vec![OscType::Int(want as i32)]));
                    self.output_sent = Some(want);
                }
                // The Visual page's generator + effect + transition pick (`/opendj/visual`):
                // sent when the pick changes, and again whenever the mode or
                // output flips, so pressing Visual (or showing the output)
                // runs the pick at once. "random" is resolved here, at push
                // time; the re-roll on track change is below (after `switched`).
                let graw = crate::settings::string(crate::sidecar::VISUAL_GEN);
                let fraw = crate::settings::string(crate::sidecar::VISUAL_FX);
                let traw = crate::settings::string(crate::sidecar::TRANSITION);
                let secs = crate::settings::number(
                    crate::sidecar::TRANSITION_SECS,
                    crate::sidecar::TRANSITION_SECS_CHOICES[2],
                ) as f32;
                if self.visual_sel.as_ref()
                    != Some(&(graw.clone(), fraw.clone(), traw.clone(), secs))
                    || mode_changed
                    || output_changed
                {
                    out.push(visual_message(&graw, &fraw, &traw, secs));
                    self.visual_sel = Some((graw, fraw, traw, secs));
                    visual_pushed = true;
                }
            }
        }
        let playing = |d: usize| {
            let n = &decks[d];
            n.playing && n.track.as_ref().is_some_and(|t| t.bpm > 0.0)
        };
        let master = self
            .master
            .filter(|&d| playing(d))
            .or_else(|| (0..NUM_DECKS).find(|&d| playing(d)));
        let switched = master != self.master;
        self.master = master;
        // Random re-rolls on every track change, like a VJ reaching for a
        // fresh clip. Ahead of the early returns below so it goes out even
        // with no master playing: the pick still lands for the next track.
        if switched && !visual_pushed && crate::sidecar::enabled() {
            if let Some((g, f, t, s)) = self.visual_sel.clone() {
                if g == "random" || f == "random" || t == "random" {
                    out.push(visual_message(&g, &f, &t, s));
                }
            }
        }
        let Some(d) = master else {
            self.beat = None;
            self.phrase = None;
            return out;
        };
        let now = &decks[d];
        let Some(t) = now.track.clone() else {
            return out;
        };
        let phrases = match &self.phrases[d] {
            Some((cached, p)) if Arc::ptr_eq(cached, &t) => p.clone(),
            _ => {
                let p = beat_counter::track_phrases(&t);
                self.phrases[d] = Some((t.clone(), p.clone()));
                p
            }
        };
        let Some(count) = beat_counter::count(&t, now.seconds, &phrases) else {
            return out;
        };
        let beat = (t.beat_at(now.seconds) + 1e-6).floor() as i64;
        // Only forward steps of the deck that was already master: a jump,
        // a new master or a scratch backwards isn't a beat heard.
        let last = self.beat.replace((d, beat));
        let fresh =
            !switched && last.is_some_and(|(ld, lb)| ld == d && beat > lb && beat - lb <= 2);
        if fresh {
            let bpm = t.bpm * now.speed.abs();
            out.push(message(
                "/beat",
                vec![
                    OscType::Int(count.beat as i32 + 1),
                    OscType::Int(count.bar_in_phrase.max(0) as i32),
                    OscType::Float(bpm as f32),
                ],
            ));
        }
        let last_phrase = self.phrase.replace((d, count.phrase));
        let new_phrase = fresh
            && count.phrase > 0
            && count.bar_in_phrase == 1
            && count.beat == 0
            && last_phrase.is_some_and(|(ld, lp)| ld == d && lp != count.phrase);
        if new_phrase {
            let name = if phrases.is_empty() {
                "Phrase"
            } else {
                phrases
                    .get(count.phrase as usize - 1)
                    .map_or("Phrase", |&(_, kind)| phrase_name(kind))
            };
            out.push(message(
                "/phrase",
                vec![
                    OscType::String(name.into()),
                    OscType::Int(count.bars_left as i32),
                ],
            ));
        }
        // Band levels of the master track at its play position, for
        // audio-reactive visuals in the sidecar (the step runs ~200/s,
        // so this is throttled to ~30 Hz). From the stored analysis, so
        // it follows tempo and scratch alike.
        if self.levels_sent.elapsed() >= Duration::from_millis(33) {
            if let Some(bands) = t.waveform.bands_at(now.seconds) {
                out.push(message(
                    "/opendj/levels",
                    bands.iter().map(|v| OscType::Float(*v)).collect(),
                ));
                self.levels_sent = Instant::now();
            }
        }
        out
    }
}

/// The phrase name sent with `/phrase`.
pub fn phrase_name(kind: PhraseKind) -> &'static str {
    match kind {
        PhraseKind::Intro => "Intro",
        PhraseKind::Build => "Build",
        PhraseKind::Drop => "Drop",
        PhraseKind::Breakdown => "Breakdown",
        PhraseKind::Outro => "Outro",
        PhraseKind::Chorus => "Chorus",
        PhraseKind::Verse => "Verse",
    }
}

fn message(address: &str, args: Vec<OscType>) -> OscMessage {
    OscMessage {
        addr: address.into(),
        args,
    }
}

/// Sidecar: one deck's lyrics document over OSC (begin/line/end, or clear).
fn send_deck_lyrics(out: &mut Vec<OscMessage>, d: usize, t: &Track) {
    let addr = format!("/opendj/deck/{}/lyrics", d + 1);
    let lyrics = match &t.source {
        Source::File(p) => opendj_engine::lyrics::find_with(p, crate::lrclib::store().as_deref()),
        Source::Synth { .. } => None,
        // Fork: streams have no timed lyrics to mirror.
        Source::Stream { .. } => None,
    };
    let Some(lyrics) = lyrics else {
        out.push(message(&format!("{addr}/clear"), vec![]));
        return;
    };
    let timing = match lyrics.timing() {
        opendj_engine::lyrics::Timing::Plain => 0,
        opendj_engine::lyrics::Timing::Lines => 1,
        opendj_engine::lyrics::Timing::Words => 2,
    };
    out.push(message(
        &format!("{addr}/begin"),
        vec![
            OscType::Int(lyrics.lines.len() as i32),
            OscType::Int(timing),
        ],
    ));
    for (i, line) in lyrics.lines.iter().enumerate() {
        let next_start = lyrics.lines.get(i + 1).and_then(|l| l.start);
        let start = line.start.unwrap_or(-1.0);
        let end = next_start.or(line.end).unwrap_or(-1.0);
        let words =
            serde_json::to_string(&line.word_times(next_start)).unwrap_or_else(|_| "[]".into());
        out.push(message(
            &format!("{addr}/line"),
            vec![
                OscType::Int(i as i32),
                OscType::Double(start),
                OscType::Double(end),
                OscType::String(line.text.trim().to_string()),
                OscType::String(words),
            ],
        ));
    }
    out.push(message(&format!("{addr}/end"), vec![]));
}

/// Sidecar: the deck's cover art as a temp PPM (openVJ stays image-codec free).
fn send_deck_cover(out: &mut Vec<OscMessage>, deck1: usize, t: &Track) {
    let path = t.cover.as_ref().and_then(|cover| {
        let mut ppm = format!("P6\n{} {}\n255\n", cover.width, cover.height).into_bytes();
        ppm.reserve(cover.width as usize * cover.height as usize * 3);
        for px in cover.rgba.chunks_exact(4) {
            ppm.extend_from_slice(&px[..3]);
        }
        let path = std::env::temp_dir().join(format!("opendj_cover_{deck1}.ppm"));
        std::fs::write(&path, ppm)
            .ok()
            .map(|()| path.to_string_lossy().into_owned())
    });
    out.push(message(
        &format!("/opendj/deck/{deck1}/cover"),
        vec![OscType::String(path.unwrap_or_default())],
    ));
}

/// Runs a [`Follower`] while OSC is on, handing its events to `send`.
pub fn spawn(
    registry: Arc<ControlRegistry>,
    loaded: LoadedTracks,
    visual: Arc<VisualPositions>,
    running: impl Fn() -> bool + Send + 'static,
    send: impl Fn(Vec<OscMessage>) + Send + 'static,
) {
    let play: Vec<ControlHandle> = (0..NUM_DECKS)
        .map(|d| registry.toggle(&format!("[Channel{}]", d + 1), "play"))
        .collect();
    let _ = std::thread::Builder::new()
        .name("osc events".into())
        .spawn(move || {
            let mut follower: Option<Follower> = None;
            loop {
                if !running() {
                    follower = None;
                    std::thread::sleep(Duration::from_millis(250));
                    continue;
                }
                let tracks = loaded.read().map(|t| t.clone()).unwrap_or_default();
                let now = Instant::now();
                let decks: [DeckNow; NUM_DECKS] = std::array::from_fn(|d| {
                    let (seconds, speed) = visual.position(d, now);
                    DeckNow {
                        track: tracks[d].clone(),
                        seconds,
                        speed,
                        playing: play[d].get_bool(),
                    }
                });
                let f = follower.get_or_insert_with(|| Follower::new(&registry, tracks.clone()));
                let events = f.step(&decks);
                if !events.is_empty() {
                    send(events);
                }
                std::thread::sleep(PERIOD);
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use opendj_control::Behavior;

    /// 120 BPM from 0 s: a beat every half second, a bar every two.
    fn track(title: &str) -> Arc<Track> {
        let mut t = (*opendj_engine::sample_library()[0]).clone();
        t.title = title.into();
        t.bpm = 120.0;
        t.first_beat = 0.0;
        t.grid = Default::default();
        t.duration = 600.0;
        t.waveform = Default::default();
        Arc::new(t)
    }

    fn decks(track: &Arc<Track>, seconds: f64, playing: bool) -> [DeckNow; NUM_DECKS] {
        let mut d: [DeckNow; NUM_DECKS] = Default::default();
        d[0] = DeckNow {
            track: Some(track.clone()),
            seconds,
            speed: 1.0,
            playing,
        };
        d
    }

    fn addresses(m: &[OscMessage]) -> Vec<&str> {
        m.iter().map(|m| m.addr.as_str()).collect()
    }

    #[test]
    fn a_load_is_announced_once() {
        let reg = ControlRegistry::new();
        let mut f = Follower::new(&reg, Default::default());
        let t = track("Song");
        let out = f.step(&decks(&t, 0.0, false));
        // Sidecar extras (lyrics/cover/mode/output/visual) ride along when
        // the sidecar is on; this test only pins the track/load/state trio.
        let core: Vec<&str> = addresses(&out)
            .into_iter()
            .filter(|a| {
                !a.contains("/lyrics/")
                    && !a.ends_with("/cover")
                    && *a != "/opendj/mode"
                    && *a != "/opendj/output"
                    && *a != "/opendj/visual"
            })
            .collect();
        assert_eq!(
            core,
            [
                "/deck/1/track",
                "/opendj/deck/1/load",
                "/opendj/deck/1/state"
            ]
        );
        assert_eq!(out[0].args[0], OscType::String("Song".into()));
        let again = f.step(&decks(&t, 0.0, false));
        assert!(addresses(&again).into_iter().all(|a| {
            a.contains("/lyrics/")
                || a.ends_with("/cover")
                || a == "/opendj/mode"
                || a == "/opendj/output"
                || a == "/opendj/visual"
        }));
    }

    #[test]
    fn a_load_carries_the_file_path() {
        let reg = ControlRegistry::new();
        let mut f = Follower::new(&reg, Default::default());
        let mut t = (*track("Clip")).clone();
        t.source = Source::File("clip.mp4".into());
        t.duration = 321.0;
        t.first_beat = 0.25;
        let t = Arc::new(t);
        let out = f.step(&decks(&t, 0.0, false));
        let load = out
            .iter()
            .find(|m| m.addr == "/opendj/deck/1/load")
            .expect("load sent");
        assert_eq!(
            load.args,
            vec![
                OscType::String("clip.mp4".into()),
                OscType::Double(321.0),
                OscType::Float(120.0),
                OscType::Double(0.25),
            ]
        );
        // Unloading announces an empty path.
        let none: [DeckNow; NUM_DECKS] = Default::default();
        let out = f.step(&none);
        let load = out
            .iter()
            .find(|m| m.addr == "/opendj/deck/1/load")
            .expect("unload sent");
        assert_eq!(load.args[0], OscType::String(String::new()));
    }

    #[test]
    fn beats_and_eight_bar_phrases_follow_the_playing_deck() {
        let reg = ControlRegistry::new();
        let t = track("Song");
        let mut loaded: [Option<Arc<Track>>; NUM_DECKS] = Default::default();
        loaded[0] = Some(t.clone());
        let mut f = Follower::new(&reg, loaded);
        // Paused: no beats (deck state still goes out, for a paused video).
        assert!(!addresses(&f.step(&decks(&t, 0.2, false))).contains(&"/beat"));
        let mut beats = Vec::new();
        let mut phrases = Vec::new();
        // Play 17 seconds in 5 ms steps: 34 beats, into the second phrase.
        let mut s = 0.2;
        while s < 17.2 {
            for m in f.step(&decks(&t, s, true)) {
                match m.addr.as_str() {
                    "/beat" => beats.push(m.args),
                    "/phrase" => phrases.push(m.args),
                    "/opendj/deck/1/state" | "/opendj/visual" => {}
                    other => panic!("unexpected {other}"),
                }
            }
            s += 0.005;
        }
        assert_eq!(beats.len(), 34);
        assert_eq!(
            beats[0],
            vec![OscType::Int(2), OscType::Int(1), OscType::Float(120.0)]
        );
        // Beat 1 of bar 1 of phrase 2 at 16 s, and the phrase with it.
        assert_eq!(
            phrases,
            vec![vec![OscType::String("Phrase".into()), OscType::Int(8)]]
        );
    }

    #[test]
    fn a_jump_is_not_a_beat() {
        let reg = ControlRegistry::new();
        let t = track("Song");
        let mut loaded: [Option<Arc<Track>>; NUM_DECKS] = Default::default();
        loaded[0] = Some(t.clone());
        let mut f = Follower::new(&reg, loaded);
        f.step(&decks(&t, 10.1, true));
        assert!(!addresses(&f.step(&decks(&t, 30.1, true))).contains(&"/beat"));
        assert!(!addresses(&f.step(&decks(&t, 5.1, true))).contains(&"/beat"));
        assert!(addresses(&f.step(&decks(&t, 5.5, true))).contains(&"/beat"));
    }

    #[test]
    fn a_hot_cue_press_is_sent() {
        let reg = ControlRegistry::new();
        let cue = reg.create(
            "[Channel2]",
            "hotcue_3_activate",
            0.0,
            0.0,
            1.0,
            Behavior::Push,
        );
        let mut f = Follower::new(&reg, Default::default());
        let none: [DeckNow; NUM_DECKS] = Default::default();
        // Sidecar mode/output/visual one-shot edges may ride along on the
        // first throttled tick; they are not cue messages.
        let no_cue = |m: &[OscMessage]| {
            addresses(m)
                .into_iter()
                .all(|a| a == "/opendj/mode" || a == "/opendj/output" || a == "/opendj/visual")
        };
        assert!(no_cue(&f.step(&none)));
        cue.set(1.0);
        let out = f.step(&none);
        assert_eq!(addresses(&out), ["/deck/2/cue"]);
        assert_eq!(out[0].args, vec![OscType::Int(3)]);
        // Let go: nothing more. Pressed and let go between looks: sent.
        cue.set(0.0);
        assert!(no_cue(&f.step(&none)));
        cue.set(1.0);
        cue.set(0.0);
        assert_eq!(addresses(&f.step(&none)), ["/deck/2/cue"]);
    }
}
