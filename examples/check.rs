//! Reads the keyboard and prints what it says. Sends questions only, so it is safe at any time.
//! Run it with `cargo run --example check`.

use cairn::device::Keyboard;
use cairn::protocol as p;

fn main() {
    let (mut kb, version) = match Keyboard::open_read_only() {
        Ok(k) => k,
        Err(e) => return println!("{e}"),
    };
    match version {
        Some(v) => println!("Firmware {v:x}, tested version: {}", v == p::FIRMWARE),
        None => println!("The firmware version did not come back"),
    }
    match kb.profile() {
        Ok((profile, place)) => println!("Profile {profile}, showing the effect in place {place}"),
        Err(e) => println!("Profile: {e}"),
    }
    match kb.command(&p::get_clock()) {
        Ok(r) => println!(
            "Clock {:02}/{:02} {:02}:{:02}:{:02}, format {:?}",
            r[7],
            r[6],
            r[8],
            r[9],
            r[10],
            &r[11..13]
        ),
        Err(e) => println!("Clock: {e}"),
    }
    match kb.command(&p::get_dock()) {
        Ok(r) => println!("Dock settings {:02x?}\n{:?}", &r[4..33], p::Dock::read(&p::dock_in(&r))),
        Err(e) => println!("Dock: {e}"),
    }
}
