//! Prints the figures the dial would get, and how long they take to read.
//! Run it with `cargo run --example stats`. It does not touch the keyboard.

use cairn::audio::Sound;
use cairn::programs;
use cairn::stats::Stats;
use std::time::{Duration, Instant};

fn main() {
    let t = Instant::now();
    let mut stats = Stats::new();
    let speaker = Sound::new();
    println!("Start-up {:?}", t.elapsed());
    for _ in 0..5 {
        std::thread::sleep(Duration::from_secs(1));
        let t = Instant::now();
        let s = stats.sample();
        let sampled = t.elapsed();
        let t = Instant::now();
        let volume = speaker.volume();
        let heard = t.elapsed();
        let t = Instant::now();
        let there = programs::base_camp_runs();
        println!(
            "{s:?} in {sampled:?}, volume {volume:?} in {heard:?}, Base Camp {there} in {:?}",
            t.elapsed()
        );
    }
}
