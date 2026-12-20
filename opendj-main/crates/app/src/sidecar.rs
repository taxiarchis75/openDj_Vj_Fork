//! The openVJ sidecar: the VJ engine that draws what the audience sees.
//!
//! openDJ stays the host — audio, decks, mixer, karaoke timing — and spawns
//! `openvj.exe --sidecar` beside itself (FORK_PLAN.md, decision #4/#5): the
//! sidecar renders the visuals and shows them itself on the output
//! screen (the receiver thread below still collects its Spout frames for
//! the local karaoke fallback window). Decks steer the
//! visuals over the local OSC link (port 9000, forced on while the sidecar
//! is on; see `osc::config`).
//!
//! Lifecycle: spawned from [`install`] at startup (and from the Settings
//! switch via [`apply`]), stopped explicitly in the shutdown sequence, and
//! bound to a Windows Job Object (`KILL_ON_JOB_CLOSE`) so the sidecar can
//! never outlive openDJ — not even if openDJ is terminated by the watchdog.

use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use crate::settings;

/// Settings key: the sidecar switch. On at first; turn it off for audio-only
/// work on a machine too small for two engines.
pub const ENABLED: &str = "sidecar_enabled";
/// Settings key: the sidecar's internal render size, 720 (default) or 1080.
pub const INTERNAL_RES: &str = "vj_internal_res";
/// Settings key: open the output window automatically (M4 state machine).
#[allow(dead_code)]
pub const OUTPUT_AUTO: &str = "output_window_auto";
/// Settings key: audio-only output look, `"visual"` (default) or `"modern"`.
pub const AUDIO_MODE: &str = "output_audio_mode";
/// Settings key: how strongly the modern look's ambient background glows,
/// 0–100, default 70.
pub const AMBIENT: &str = "output_ambient_level";
/// Settings key: the built-in generator the Visual page runs, a
/// [`GENERATOR_IDS`] id or `"random"` (default).
pub const VISUAL_GEN: &str = "output_visual_gen";
/// The two Generator chip rows (first five / rest + Random); both rows
/// write VISUAL_GEN, these ids only carry the row's pick back to prefs.
pub const VISUAL_GEN_A: &str = "output_visual_gen_a";
pub const VISUAL_GEN_B: &str = "output_visual_gen_b";
/// Settings key: the built-in effect over the whole mix, an [`EFFECT_IDS`]
/// id, `"random"`, or `"none"` (default).
pub const VISUAL_FX: &str = "output_visual_fx";
/// Settings key: how clips blend into each other on the Visual page, a
/// [`TRANSITION_IDS`] id or `"random"` (default `"crossfade"`).
pub const TRANSITION: &str = "output_visual_transition";

/// The Visual page's Transition chips, row keys (the pick itself is
/// stored under [`TRANSITION`]).
pub const TRANSITION_A: &str = "output_visual_transition_a";
pub const TRANSITION_B: &str = "output_visual_transition_b";
/// Settings key: how long a Visual-page transition runs, in seconds
/// (default 2). Ignored by the hard cut.
pub const TRANSITION_SECS: &str = "output_visual_transition_secs";
/// Settings key: timed lyrics on the output screen (default on). Off keeps
/// the follower from sending lyrics to the sidecar at all.
pub const KARAOKE_LYRICS: &str = "output_karaoke_lyrics";
/// Settings key: the karaoke layout on the output, `"vertical"` (default)
/// or `"horizontal"`.
pub const KARAOKE_LAYOUT: &str = "output_karaoke_layout";
/// Settings key: the karaoke font size (default 16, scaled to the output).
pub const KARAOKE_FONT: &str = "output_karaoke_font";
/// Settings key: cover art as the karaoke background (default on). Off puts
/// a dark tint in the cover's colours behind the lyrics instead.
pub const KARAOKE_COVER_BG: &str = "output_karaoke_cover_bg";

/// The built-in openVJ generators offered on the Visual page: (id, label).
/// Ids are the sidecar's generator names, lower-cased.
pub const GENERATOR_IDS: [(&str, &str); 10] = [
    ("plasma", "Plasma"),
    ("tunnel", "Tunnel"),
    ("bars", "Bars"),
    ("rings", "Rings"),
    ("noise", "Noise"),
    ("kaleido", "Kaleido"),
    ("gradient", "Gradient"),
    ("strobe", "Strobe"),
    ("checker", "Checker"),
    ("spectrum", "Spectrum"),
];

/// The built-in openVJ (ISF) effects offered on the Visual page: (id, label).
pub const EFFECT_IDS: [(&str, &str); 22] = [
    ("color", "Color"),
    ("invert", "Invert"),
    ("transform", "Transform"),
    ("mirror", "Mirror"),
    ("kaleido", "Kaleido"),
    ("pixelate", "Pixelate"),
    ("rgb_split", "RGB Split"),
    ("wave", "Wave"),
    ("posterize", "Posterize"),
    ("blur", "Blur"),
    ("edges", "Edges"),
    ("acuarela", "Acuarela"),
    ("luma_key", "Luma Key"),
    ("chroma_key", "Chroma Key"),
    ("trails", "Trails"),
    ("strobe", "Strobe"),
    ("threshold", "Threshold"),
    ("tile", "Tile"),
    ("slide", "Slide"),
    ("bloom", "Bloom"),
    ("vignette", "Vignette"),
    ("infinite_zoom", "Infinite Zoom"),
];

/// The transition styles offered on the Visual page: (id, label). Ids are
/// the sidecar's transition style names, lower-cased.
pub const TRANSITION_IDS: [(&str, &str); 7] = [
    ("crossfade", "Crossfade"),
    ("cut", "Cut"),
    ("fade_through_black", "Fade through black"),
    ("wipe", "Wipe"),
    ("slide", "Slide"),
    ("dissolve", "Dissolve"),
    ("zoom_crossfade", "Zoom crossfade"),
];

/// The transition durations offered on the Visual page, in seconds (the
/// default first). Ignored by the hard cut.
pub const TRANSITION_SECS_CHOICES: [f64; 5] = [0.5, 1.0, 2.0, 3.0, 5.0];

/// The karaoke layouts offered on the Visual page: (id, label).
pub const KARAOKE_LAYOUTS: [(&str, &str); 2] =
    [("vertical", "Vertical"), ("horizontal", "Horizontal")];

/// The karaoke font sizes offered on the Visual page (the default in the
/// middle); the sidecar scales them to the output height.
pub const KARAOKE_FONT_CHOICES: [f64; 10] =
    [28.0, 32.0, 36.0, 40.0, 44.0, 48.0, 52.0, 56.0, 60.0, 64.0];

/// Whether timed lyrics go to the output screen (the switch, on at first).
pub fn karaoke_on() -> bool {
    settings::flag(KARAOKE_LYRICS, true)
}

/// Whether the sidecar is on (the switch, on at first).
pub fn enabled() -> bool {
    settings::flag(ENABLED, true)
}

/// Applies the switch right away (Settings › Controllers calls this): spawn
/// the sidecar when turned on, stop it when turned off.
pub fn apply() {
    if enabled() {
        start();
    } else {
        stop();
    }
}

/// At startup, after `osc::install`: spawn the sidecar if it is on, and
/// start listening for its Spout frames either way (cheap while it is off).
pub fn install() {
    // Fork: default the Audio-only output to Visual the first time, so the
    // stored setting itself says Visual from the start (until now it was
    // only the fallback for an unset value). A chosen mode is never touched.
    if settings::string(AUDIO_MODE).is_empty() {
        settings::set(AUDIO_MODE, serde_json::json!("visual"));
    }
    if enabled() {
        start();
    }
    start_receiver();
}

fn supervisor() -> &'static Mutex<Supervisor> {
    static SUPERVISOR: OnceLock<Mutex<Supervisor>> = OnceLock::new();
    SUPERVISOR.get_or_init(|| Mutex::new(Supervisor::default()))
}

/// Spawns `openvj.exe --sidecar` beside this exe, if it is not running.
pub fn start() {
    if let Ok(mut supervisor) = supervisor().lock() {
        supervisor.start();
    }
}

/// Stops the sidecar (kill and wait). Called in the shutdown sequence; the
/// Job Object is the safety net if this is ever skipped.
pub fn stop() {
    if let Ok(mut supervisor) = supervisor().lock() {
        supervisor.stop();
    }
}

/// `openvj.exe` beside this exe (the plugin host's arrangement), if present.
fn sidecar_exe() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let path = exe
        .parent()?
        .join(opendj_engine::process::exe_name("openvj"));
    path.is_file().then_some(path)
}

#[derive(Default)]
struct Supervisor {
    child: Option<Child>,
    job: Option<Job>,
}

impl Supervisor {
    fn running(&mut self) -> bool {
        match &mut self.child {
            Some(child) => matches!(child.try_wait(), Ok(None)),
            None => false,
        }
    }

    fn start(&mut self) {
        if self.running() {
            return;
        }
        // A child that died on its own: forget it and its (now empty) job.
        self.child = None;
        self.job = None;
        let Some(exe) = sidecar_exe() else {
            eprintln!("sidecar: no openvj beside openDJ, so no visuals (is the bundle complete?)");
            return;
        };
        let res = if settings::number(INTERNAL_RES, 720.0) >= 1080.0 {
            "1080"
        } else {
            "720"
        };
        let mut cmd = Command::new(&exe);
        cmd.arg("--sidecar")
            .arg("--internal-res")
            .arg(res)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        let mut cmd = opendj_engine::process::background(cmd);
        match cmd.spawn() {
            Ok(child) => {
                // Ready when the process is alive; the receiver thread logs
                // the first frame. Bound to the job before anything else can
                // outlive us.
                let job = Job::assign(&child);
                eprintln!("sidecar: openVJ started (pid {})", child.id());
                self.child = Some(child);
                self.job = job;
            }
            Err(e) => eprintln!("sidecar: starting {}: {e}", exe.display()),
        }
    }

    fn stop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        // Closing the job handle kills anything left in it.
        self.job = None;
    }
}

impl Drop for Supervisor {
    fn drop(&mut self) {
        self.stop();
    }
}

/// A Windows Job Object holding the sidecar: closing the last handle (on
/// stop, on drop, or when openDJ's process ends however it ends) kills
/// everything in the job. Empty on other platforms (no sidecar there yet).
#[cfg(windows)]
struct Job(windows_sys::Win32::Foundation::HANDLE);

// The handle is only ever touched under the supervisor's mutex.
#[cfg(windows)]
unsafe impl Send for Job {}

#[cfg(windows)]
impl Job {
    fn assign(child: &Child) -> Option<Job> {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::JobObjects::*;
        unsafe {
            let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            if job.is_null() {
                eprintln!("sidecar: CreateJobObject failed; the sidecar is not job-bound");
                return None;
            }
            let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            let size = std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32;
            let set = SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                &raw const info as *const std::ffi::c_void,
                size,
            );
            if set == 0 || AssignProcessToJobObject(job, child.as_raw_handle()) == 0 {
                CloseHandle(job);
                eprintln!("sidecar: binding openVJ to its job failed; close may orphan it");
                return None;
            }
            Some(Job(job))
        }
    }
}

#[cfg(windows)]
impl Drop for Job {
    fn drop(&mut self) {
        unsafe {
            windows_sys::Win32::Foundation::CloseHandle(self.0);
        }
    }
}

#[cfg(not(windows))]
struct Job;

#[cfg(not(windows))]
impl Job {
    fn assign(_child: &Child) -> Option<Job> {
        None
    }
}

// ---------------------------------------------------------------- receiver

/// One frame from openVJ, RGBA and ready to hand to Slint. `seq` rises with
/// every frame so the output window can skip the ones it has already shown.
#[derive(Clone)]
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub rgba: Arc<Vec<u8>>,
    pub seq: u64,
}

static LATEST: Mutex<Option<Frame>> = Mutex::new(None);

/// The newest frame received, if any.
pub fn latest() -> Option<Frame> {
    LATEST.lock().ok()?.clone()
}

static RECEIVER: OnceLock<()> = OnceLock::new();

/// Starts the Spout receiver thread (once). It polls cheaply while openVJ
/// is not publishing.
pub fn start_receiver() {
    RECEIVER.get_or_init(|| {
        std::thread::spawn(receiver_loop);
    });
}

/// The canonical spoutDX image-receive loop (see openvj's `spout_probe`):
/// `is_updated()` yields the sender size, and `receive_image` must be called
/// every iteration — sender discovery runs inside it, and calling
/// `receive()` (ReceiveTexture) instead would consume the update state
/// without ever creating the staging textures `receive_image` needs.
#[cfg(windows)]
fn receiver_loop() {
    let mut receiver = match spout2::dx::Receiver::new(Some("openVJ")) {
        Ok(receiver) => receiver,
        Err(e) => {
            eprintln!("sidecar: Spout receiver: {e}");
            return;
        }
    };
    let mut buf: Vec<u8> = vec![0u8; 16]; // dummy buffer until the size is known
    let mut cur: (u32, u32) = (0, 0);
    let mut seq: u64 = 0;
    let mut announced = false;
    loop {
        // Fork: while the sidecar is on, openVJ owns the output screen and
        // nobody reads these frames (the local karaoke window is not
        // opened then, and its frame is transparent anyway). Polling
        // would only burn CPU on the BGRA->RGBA swap and event-loop
        // wakeups, so idle here until the sidecar is switched off, when
        // the local window may show them again.
        if enabled() {
            std::thread::sleep(Duration::from_millis(50));
            continue;
        }
        if receiver.is_updated() {
            cur = receiver.sender_size();
            if cur.0 > 0 && cur.1 > 0 {
                buf = vec![0u8; (cur.0 as usize * cur.1 as usize * 4).max(1)];
            }
        }
        let mut got = false;
        match receiver.receive_image(&mut buf, cur.0, cur.1, false, false) {
            Ok(true) => {
                let need = cur.0 as usize * cur.1 as usize * 4;
                if cur.0 > 0 && buf.len() == need {
                    got = true;
                    // Spout sends BGRA; Slint wants RGBA.
                    for px in buf.as_chunks_mut::<4>().0 {
                        px.swap(0, 2);
                    }
                    seq += 1;
                    let frame = Frame {
                        width: cur.0,
                        height: cur.1,
                        rgba: Arc::new(std::mem::replace(&mut buf, vec![0u8; need])),
                        seq,
                    };
                    if let Ok(mut slot) = LATEST.lock() {
                        *slot = Some(frame);
                    }
                    if !announced {
                        announced = true;
                        eprintln!("sidecar: receiving openVJ frames at {}x{}", cur.0, cur.1);
                    }
                    // Fork: wake the Slint event loop per published frame.
                    // The global 16ms poll timer is starved of loop wakeups
                    // depending on window focus (~170ms/tick with the TV
                    // window focused vs ~16ms nominal), which froze BOTH
                    // windows alternately. An empty invoke per frame (~60/s
                    // while the sidecar publishes) forces loop iterations
                    // so timers run and poll_karaoke pushes the latest
                    // frame regardless of focus.
                    let _ = slint::invoke_from_event_loop(|| {});
                }
            }
            Ok(false) => {}
            Err(_) => std::thread::sleep(Duration::from_millis(5)),
        }
        // Idle poll is cheap; when frames flow, stay tight for low latency.
        std::thread::sleep(Duration::from_millis(if got { 1 } else { 4 }));
    }
}

#[cfg(not(windows))]
fn receiver_loop() {}

// ---------------------------------------------------------------------------
// Output wanted (fork: the output window lives in openVJ)
//
// The karaoke toggle no longer opens a local window while the sidecar is
// on: it only records that the openVJ output screen is wanted, and the
// follower edge-sends /opendj/output so openVJ shows or hides it. The
// raw-winit overlay that used to sit under a transparent karaoke window
// is gone with that move (it presented one frame, then stayed Occluded
// under the window above it).

/// The output window in openVJ should be shown (karaoke toggle mirrors into this).
static OUTPUT_WANTED: AtomicBool = AtomicBool::new(false);

pub fn set_output_wanted(on: bool) {
    OUTPUT_WANTED.store(on, Ordering::Relaxed);
}

pub fn output_wanted() -> bool {
    OUTPUT_WANTED.load(Ordering::Relaxed)
}

/// Fork: openVJ reported its output window closed by the user. Raised on
/// the OSC thread; consumed on the UI thread (karaoke poll / toggle),
/// which a Slint `Weak` cannot cross to — hence a plain flag.
static OUTPUT_CLOSED: AtomicBool = AtomicBool::new(false);

pub fn note_output_closed() {
    OUTPUT_CLOSED.store(true, Ordering::Relaxed);
}

pub fn take_output_closed() -> bool {
    OUTPUT_CLOSED.swap(false, Ordering::Relaxed)
}
