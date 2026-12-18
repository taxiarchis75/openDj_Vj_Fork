//! Headless sidecar mode (`openvj --sidecar`), spawned by openDJ.
//!
//! The window is created but never shown: the frame loop still renders and
//! publishes the composition over Spout, and the openDJ OSC link is forced
//! on, so the host's decks drive the visuals. The composition comes from
//! `%APPDATA%\openVJ\sidecar.json` (or a `sidecar.json` beside the exe),
//! which the user can edit by running openVJ standalone; without a file the
//! demo composition plays. See FORK_PLAN.md §2/§4 (M2).

use std::path::PathBuf;

use openvj_core::Composition;

/// Internal Spout resolutions the sidecar host may ask for (decision #2:
/// 720p by default, 1080p as the cap).
pub const RES_720P: (u32, u32) = (1280, 720);
pub const RES_1080P: (u32, u32) = (1920, 1080);

/// Parses the command line: `--sidecar`, an optional `--internal-res` with
/// the value `720` or `1080` (or joined as `--internal-res=1080`), and at
/// most one positional path (composition file or media folder).
pub fn parse_args() -> (bool, Option<PathBuf>, (u32, u32)) {
    let mut sidecar = false;
    let mut max = RES_720P;
    let mut positional: Option<PathBuf> = None;
    let mut args = std::env::args_os().skip(1).peekable();
    while let Some(arg) = args.next() {
        let text = arg.to_string_lossy();
        if text == "--sidecar" {
            sidecar = true;
        } else if text == "--internal-res" {
            if let Some(v) = args.next() {
                max = res_from(v.to_string_lossy().as_ref());
            }
        } else if let Some(v) = text.strip_prefix("--internal-res=") {
            max = res_from(v);
        } else if positional.is_none() {
            positional = Some(PathBuf::from(arg));
        }
    }
    (sidecar, positional, max)
}

fn res_from(v: &str) -> (u32, u32) {
    match v {
        "1080" | "1080p" | "1920x1080" => RES_1080P,
        _ => RES_720P,
    }
}

/// Where the sidecar composition lives: `%APPDATA%\openVJ\sidecar.json`
/// first, then a `sidecar.json` beside this exe.
pub fn composition_path() -> Option<PathBuf> {
    let in_appdata = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .map(|d| d.join("openVJ").join("sidecar.json"))
        .filter(|p| p.is_file());
    if in_appdata.is_some() {
        return in_appdata;
    }
    std::env::current_exe().ok().and_then(|exe| exe.parent().map(|d| d.join("sidecar.json"))).filter(|p| p.is_file())
}

/// Scales the composition down to fit `max` (never up), preserving aspect.
pub fn clamp_to(comp: &mut Composition, max: (u32, u32)) {
    let (w, h) = (comp.width.max(16), comp.height.max(16));
    let scale = (max.0 as f32 / w as f32).min(max.1 as f32 / h as f32).min(1.0);
    if scale < 1.0 {
        comp.width = ((w as f32 * scale) as u32).max(16);
        comp.height = ((h as f32 * scale) as u32).max(16);
    }
}

/// The composition the sidecar starts with: the saved `sidecar.json` when
/// there is one (its playing clips are restored as saved), otherwise the
/// demo composition, whose first column the caller launches so the output
/// is alive before openDJ sends its first deck state. The returned flag
/// says which case happened.
pub fn initial_composition(max: (u32, u32)) -> (Composition, bool) {
    if let Some(path) = composition_path()
        && let Ok(json) = std::fs::read_to_string(&path)
    {
        match Composition::from_json(&json) {
            Ok(mut comp) => {
                clamp_to(&mut comp, max);
                eprintln!("openVJ sidecar: composition from {}", path.display());
                return (comp, true);
            }
            Err(e) => eprintln!("openVJ sidecar: {} unreadable ({e}); using the demo", path.display()),
        }
    }
    let mut comp = Composition::demo();
    clamp_to(&mut comp, max);
    (comp, false)
}
