//! M1 spike probe (fork gate G1): proves the Spout staging path end-to-end on this
//! machine and measures its CPU cost at 1280x720.
//!
//! Two-process mode (the realistic fork topology — a sender process publishing, a
//! receiver process consuming): run twice with different args.
//!   spout_probe send   — publishes a moving gradient via `send_image` at ~60 fps for 20 s
//!   spout_probe recv   — connects to sender "openVJ-spike", pulls pixels, verifies
//!                        frames arrive and change; prints counts + sender-reported size
//! Without args both ends run in one process for 10 s (quick smoke test).

use std::time::{Duration, Instant};

const W: u32 = 1280;
const H: u32 = 720;
const NAME: &str = "openVJ-spike";

fn gradient(frame: u32, out: &mut [u8]) {
    // BGRA, moving diagonal gradient — cheap-ish to generate, obviously frame-varying.
    let w = W as usize;
    for y in 0..H as usize {
        let row = y * w * 4;
        for x in 0..w {
            let i = row + x * 4;
            out[i] = ((x as u32 + frame * 3) % 256) as u8; // B
            out[i + 1] = ((y as u32 + frame * 2) % 256) as u8; // G
            out[i + 2] = ((x + y) as u32 % 256) as u8; // R
            out[i + 3] = 255; // A
        }
    }
}

fn checksum(pixels: &[u8]) -> u64 {
    // FNV-1a over a strided sample — enough to prove frames differ.
    let mut h: u64 = 0xcbf2_9ce2_8422_2325;
    for &b in pixels.iter().step_by(997) {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

fn probe_name() -> String {
    std::env::var("SPIKE_NAME").unwrap_or_else(|_| NAME.to_string())
}

fn run_sender(seconds: u64) {
    let mut sender = spout2::dx::Sender::new(&probe_name()).expect("create sender");
    let mut pixels = vec![0u8; (W * H * 4) as usize];
    let start = Instant::now();
    let deadline = start + Duration::from_secs(seconds);
    let frame_dur = Duration::from_micros(1_000_000 / 60);
    let mut sent: u32 = 0;
    while Instant::now() < deadline {
        let t = Instant::now();
        gradient(sent, &mut pixels);
        sender.send_image(&pixels, W, H).expect("send_image");
        sent += 1;
        if sent % 120 == 0 {
            println!(
                "send: sent={sent} fps={:.1} frame={} init={}",
                sender.fps(),
                sender.frame(),
                sender.is_initialized()
            );
        }
        let elapsed = t.elapsed();
        if elapsed < frame_dur {
            std::thread::sleep(frame_dur - elapsed);
        }
    }
    let secs = start.elapsed().as_secs_f64();
    println!("SEND DONE sent={sent} rate={:.1} fps sender_fps={:.1}", sent as f64 / secs, sender.fps());
}

fn run_receiver(seconds: u64) {
    // Canonical spoutDX image-receive loop (SDK sample pattern):
    //   if IsUpdated() -> (re)size the pixel buffer to the sender size
    //   ReceiveImage(...) copies sender texture -> staging -> our buffer
    // NOTE: do NOT call receive() (ReceiveTexture) in this loop — it consumes the
    // update state and creates the class texture but never the staging textures,
    // so ReceiveImage then returns false forever ("no staging textures").
    let mut receiver = spout2::dx::Receiver::new(Some(&probe_name())).expect("create receiver");
    let mut buf: Vec<u8> = vec![0u8; 16]; // dummy non-null buffer until sender size known
    let mut cur: (u32, u32) = (0, 0);
    let start = Instant::now();
    let deadline = start + Duration::from_secs(seconds);
    let mut polls: u32 = 0;
    let mut got: u32 = 0;
    let mut changed: u32 = 0;
    let mut last_sum: Option<u64> = None;
    let mut last_report = Instant::now();
    while Instant::now() < deadline {
        polls += 1;
        if receiver.is_updated() {
            cur = receiver.sender_size();
            if cur.0 > 0 && cur.1 > 0 {
                buf = vec![0u8; (cur.0 as usize * cur.1 as usize * 4).max(1)];
                println!("recv: updated size={cur:?} name={:?}", receiver.sender_name());
            }
        }
        // MUST call receive_image every iteration, even before the size is known:
        // sender discovery (ReceiveSenderData) runs inside it. With size (0,0) the
        // first call takes the update branch (creates staging, returns true, no copy);
        // the next is_updated() then yields the real size for the buffer resize.
        match receiver.receive_image(&mut buf, cur.0, cur.1, false, false) {
            Ok(true) => {
                if cur.0 > 0 && buf.len() == (cur.0 as usize * cur.1 as usize * 4) {
                    got += 1;
                    let sum = checksum(&buf);
                    if last_sum.is_some_and(|s| s != sum) {
                        changed += 1;
                    }
                    last_sum = Some(sum);
                }
            }
            Ok(false) => {}
            Err(e) => eprintln!("recv: receive_image error: {e}"),
        }
        if last_report.elapsed() >= Duration::from_secs(2) {
            last_report = Instant::now();
            println!(
                "recv: polls={polls} got={got} changed={changed} size={cur:?} conn={} new={}",
                receiver.is_connected(),
                receiver.is_frame_new()
            );
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    let secs = start.elapsed().as_secs_f64();
    println!(
        "RECV DONE polls={polls} got={got} changed={changed} checksum-changes={changed} rate={:.1} fps",
        got as f64 / secs
    );
    if changed > 60 {
        println!("SPIKE OK");
    } else {
        println!("SPIKE FAIL");
    }
}

fn main() {
    // SPIKE_THREAD=1: run the receiver loop on a spawned thread (opendj topology).
    if std::env::var_os("SPIKE_THREAD").is_some() {
        let h = std::thread::spawn(|| run_receiver(20));
        let _ = h.join();
        return;
    }
    let mode = std::env::args().nth(1).unwrap_or_else(|| "both".into());
    match mode.as_str() {
        "send" => run_sender(20),
        "recv" => run_receiver(20),
        _ => {
            // Single-process smoke test kept simple: sender thread + receiver here.
            let (tx, rx) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                run_sender(10);
                let _ = tx.send(());
            });
            run_receiver(10);
            let _ = rx.recv();
        }
    }
}
