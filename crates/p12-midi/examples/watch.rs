//! A developer tool: prints what changes on the synth while its panel is used,
//! to find where settings without an NRPN number are stored. It only asks for
//! the edit buffer and the Global parameters, again and again, and prints the
//! bytes that differ and the NRPN the synth sends. While it runs, the synth's
//! Global menu closes as soon as it is opened; the synth announces changes
//! there by NRPN, so listening is enough for them.
//!
//! ```bash
//! cargo run --release -p p12-midi --example watch -- PORT
//! ```

use std::error::Error;
use std::thread;
use std::time::{Duration, Instant};

use p12_midi::{FromSynth, Synth};

/// Time between one reading and the next.
const PAUSE: Duration = Duration::from_millis(500);

/// Prints the bytes of `new` that differ from `old`.
fn report(since: Instant, what: &str, old: &[u8], new: &[u8]) {
    let changed: Vec<String> = old
        .iter()
        .zip(new)
        .enumerate()
        .filter(|(_, (a, b))| a != b)
        .map(|(i, (a, b))| format!("{i}:{a}>{b}"))
        .collect();
    if !changed.is_empty() {
        let shown = changed.len().min(16);
        println!(
            "{:7.1} {what} {} ({} changed)",
            since.elapsed().as_secs_f32(),
            changed[..shown].join(" "),
            changed.len()
        );
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let port = std::env::args().nth(1).ok_or("usage: watch PORT")?;
    let since = Instant::now();
    let mut synth = Synth::connect_following(&port, &port, move |event| {
        let at = since.elapsed().as_secs_f32();
        match event {
            FromSynth::Changed(change) => {
                println!("{at:7.1} nrpn {} = {}", change.number, change.value)
            }
            FromSynth::Selected(location) => println!("{at:7.1} selected {location}"),
            FromSynth::Played(played) => println!("{at:7.1} {played:?}"),
        }
    })?;
    let mut sound = synth.fetch_edit_buffer()?;
    let mut globals = synth.fetch_globals()?;
    println!("Watching {:?}", sound.name());
    loop {
        thread::sleep(PAUSE);
        // A reading missed while the synth is busy is made up by the next.
        if let Ok(now) = synth.fetch_edit_buffer() {
            report(since, "sound", sound.as_bytes(), now.as_bytes());
            sound = now;
        }
        if let Ok(now) = synth.fetch_globals() {
            report(since, "global", &globals, &now);
            globals = now;
        }
    }
}
