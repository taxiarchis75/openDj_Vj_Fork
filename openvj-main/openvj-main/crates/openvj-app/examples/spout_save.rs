//! M3 gate helper: receives the `openVJ` Spout sender (canonical loop) and
//! saves one frame as PPM after a few seconds, for pixel inspection.
//!
//! Run: `spout_save <out.ppm> [wait_secs]`

use std::time::{Duration, Instant};

fn main() {
    let out = std::env::args().nth(1).expect("usage: spout_save <out.ppm> [wait_secs]");
    let wait_secs: u64 = std::env::args().nth(2).and_then(|a| a.parse().ok()).unwrap_or(4);
    let name = std::env::var("SPIKE_NAME").ok().filter(|s| !s.is_empty());
    let mut rx = spout2::dx::Receiver::new(name.as_deref()).expect("receiver");
    let mut buf = vec![0u8; 16];
    let (mut w, mut h) = (0u32, 0u32);
    let start = Instant::now();
    let mut saved = false;
    loop {
        if rx.is_updated() {
            let (sw, sh) = rx.sender_size();
            if (sw, sh) != (w, h) && sw > 0 && sh > 0 {
                w = sw;
                h = sh;
                buf = vec![0u8; (w * h * 4) as usize];
                println!("save: sender {w}x{h}");
            }
        }
        match rx.receive_image(&mut buf, w, h, false, false) {
            Ok(true) if w > 0 && buf.len() == (w * h * 4) as usize => {
                if start.elapsed() >= Duration::from_secs(wait_secs) {
                    // BGRA -> RGB ppm
                    let mut ppm = format!("P6\n{w} {h}\n255\n").into_bytes();
                    ppm.reserve(buf.len() / 4 * 3);
                    for px in buf.chunks_exact(4) {
                        ppm.extend_from_slice(&[px[2], px[1], px[0]]);
                    }
                    std::fs::write(&out, &ppm).expect("write ppm");
                    println!("save: wrote {out} ({}x{})", w, h);
                    saved = true;
                    break;
                }
            }
            Ok(_) => {}
            Err(e) => eprintln!("save: receive_image error: {e}"),
        }
        if start.elapsed() > Duration::from_secs(wait_secs + 15) {
            break;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    if !saved {
        eprintln!("save: FAIL no frame saved");
        std::process::exit(1);
    }
}
