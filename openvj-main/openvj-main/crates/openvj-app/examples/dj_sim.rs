//! Fake openDJ for the M3 live gate: binds 127.0.0.1:9000, waits for the
//! sidecar's `/subscribe`, then plays a deck-1 mp4 on it the way the real
//! opendj follower does (load once, state ~20 Hz, crossfader gains).
//!
//! Run: `dj_sim [seconds]` (default 16). The clip path comes from SIM_CLIP
//! or defaults to `%TEMP%\openvj_spike_720p.mp4`.

use std::net::{Ipv4Addr, UdpSocket};
use std::time::{Duration, Instant};

use rosc::{OscMessage, OscPacket, OscType};

fn msg(addr: &str, args: Vec<OscType>) -> Vec<u8> {
    rosc::encoder::encode(&OscPacket::Message(OscMessage { addr: addr.to_string(), args })).unwrap()
}

fn main() {
    let secs: u64 = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(16);
    let clip = std::env::var("SIM_CLIP")
        .unwrap_or_else(|_| std::env::temp_dir().join("openvj_spike_720p.mp4").to_string_lossy().into_owned());
    let sock = UdpSocket::bind((Ipv4Addr::LOCALHOST, 9000)).expect("bind :9000 (is opendj running?)");
    sock.set_read_timeout(Some(Duration::from_millis(25))).unwrap();
    println!("dj_sim: listening on :9000 for {}s, clip={clip}", secs);

    let start = Instant::now();
    let mut target: Option<std::net::SocketAddr> = None;
    let mut last_load = Instant::now() - Duration::from_secs(2);
    let mut last_state = Instant::now() - Duration::from_secs(1);
    let mut last_xfade = Instant::now() - Duration::from_secs(1);
    let (mut n_load, mut n_state, mut n_xfade) = (0u64, 0u64, 0u64);
    let mut buf = [0u8; 2048];

    while start.elapsed() < Duration::from_secs(secs) {
        // Drain incoming (subscribes) without blocking the send timers.
        loop {
            match sock.recv_from(&mut buf) {
                Ok((n, from)) => {
                    if let Ok((_, OscPacket::Message(m))) = rosc::decoder::decode_udp(&buf[..n])
                        && m.addr == "/subscribe"
                    {
                        if target != Some(from) {
                            println!("dj_sim: subscribed by {from} ({} patterns)", m.args.len());
                        }
                        target = Some(from);
                    }
                }
                Err(_) => break,
            }
        }
        let Some(to) = target else {
            std::thread::sleep(Duration::from_millis(10));
            continue;
        };
        let now = Instant::now();
        if now.duration_since(last_load) >= Duration::from_millis(1000) {
            last_load = now;
            sock.send_to(
                &msg(
                    "/opendj/deck/1/load",
                    vec![
                        OscType::String(clip.clone()),
                        OscType::Double(5.0),
                        OscType::Float(120.0),
                        OscType::Double(0.0),
                    ],
                ),
                to,
            )
            .unwrap();
            n_load += 1;
        }
        if now.duration_since(last_state) >= Duration::from_millis(50) {
            last_state = now;
            let sec = now.duration_since(start).as_secs_f64() % 4.5;
            sock.send_to(
                &msg("/opendj/deck/1/state", vec![OscType::Double(sec), OscType::Float(1.0), OscType::Int(1)]),
                to,
            )
            .unwrap();
            n_state += 1;
        }
        if now.duration_since(last_xfade) >= Duration::from_millis(500) {
            last_xfade = now;
            sock.send_to(
                &msg("/opendj/mixer/crossfader", vec![OscType::Double(-1.0), OscType::Float(1.0), OscType::Float(0.0)]),
                to,
            )
            .unwrap();
            n_xfade += 1;
        }
    }
    println!("dj_sim: done load={n_load} state={n_state} xfade={n_xfade}");
}
