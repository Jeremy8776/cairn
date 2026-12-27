//! Writes the parcels of our dashes to a file, with a made-up load, for `firmware/preview.py`.
//! Run it with `cargo run --example dash_parcels -- FILE`. It does not touch the keyboard. A second file with
//! a dash of one's own, such as `examples/own-dash.json`, gives the parcels for that one alone. The dial is one
//! that has the figures of the spinning dash.

use cairn::dash::Dash;
use cairn::dash::looks::{Look, Looks};
use cairn::protocol::Time;
use cairn::stats::Sample;
use std::time::{Duration, Instant};

fn main() -> std::io::Result<()> {
    let Some(file) = std::env::args().nth(1) else {
        println!("Say which file to write.");
        return Ok(());
    };
    let (mut dash, mut now) = (Dash::new(), Instant::now());
    if let Some(own) = std::env::args().nth(2) {
        let own = serde_json::from_str::<Look>(&std::fs::read_to_string(own)?)?;
        let looks = Looks { shown: vec![own.name.clone()], own: vec![own], films: true, ..Looks::default() };
        looks.check().map_err(std::io::Error::other)?;
        dash.show(&looks.to_show());
    } else {
        dash.show(&Looks { films: true, ..Looks::default() }.to_show());
    }
    // Two and a half minutes of a PC that gets busy, then all that the dial still has to hear.
    let time = Time { month: 12, day: 26, hour: 14, minute: 25, second: 0 };
    for second in 0..150u16 {
        let t = f32::from(second);
        let wave = |low: f32, high: f32, every: f32| low + (high - low) * (0.5 + 0.5 * (t / every).sin());
        let busy = (t / 150.0).powi(2);
        dash.note(
            Sample {
                cpu: (wave(8.0, 30.0, 5.0) + 40.0 * busy + wave(0.0, 9.0, 1.3)) as u16,
                gpu: (wave(20.0, 45.0, 11.0) + 45.0 * busy) as u16,
                disk: if second % 40 < 12 {
                    wave(30.0, 85.0, 2.0) as u16
                } else {
                    wave(1.0, 6.0, 3.0) as u16
                },
                network: (wave(0.0, 60.0, 9.0) * wave(0.2, 1.0, 3.1)) as u16,
                ram: 52 + second / 14,
            },
            time,
            false,
        );
    }
    dash.around(Some(54), Some((12 * 60 + 40, 25 * 60)), Some(true));
    let mut parcels = Vec::new();
    for _ in 0..600 {
        now += Duration::from_millis(120);
        parcels.extend(dash.next(now).into_iter().flatten());
    }
    std::fs::write(&file, &parcels)?;
    println!("{} parcels in {file}", parcels.len() / 20);
    Ok(())
}
