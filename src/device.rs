//! One open connection to the keyboard.
//!
//! Invariants:
//! - [`Keyboard::open`] is the only way in for writing, and it refuses any firmware other than the
//!   tested one, so a write can never reach a keyboard that has not been identified.
//! - The keyboard sends every reply to every program that has it open, so replies are matched by
//!   command and never by "the next packet".
//! - Key events that arrive while waiting for a reply are kept for [`Keyboard::events`].

use crate::protocol::{self as p, ClockFace, Dock, Place, Report};
use hidapi::{HidApi, HidDevice};
use std::collections::VecDeque;
use std::thread::sleep;
use std::time::{Duration, Instant};

const VENDOR: u16 = 0x3282;
const EVEREST_MAX: u16 = 0x0001;
const COMMAND_PAGE: u16 = 0xFF00;

#[derive(Debug, Clone, PartialEq)]
pub enum Error {
    NotFound,
    Firmware(Option<u8>),
    /// The connection failed: unplugged, asleep or taken by something else.
    Io(String),
    /// The keyboard answered, but not with what was asked.
    Refused(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::NotFound => write!(f, "Keyboard not found"),
            Error::Firmware(Some(v)) => {
                write!(f, "Firmware {v:x} is not supported (tested: {:x})", p::FIRMWARE)
            }
            Error::Firmware(None) => write!(f, "The keyboard did not report its firmware"),
            Error::Io(e) | Error::Refused(e) => write!(f, "{e}"),
        }
    }
}

pub type Result<T> = std::result::Result<T, Error>;

fn io(e: hidapi::HidError) -> Error {
    Error::Io(format!("Keyboard connection: {e}"))
}

pub struct Keyboard {
    hid: HidDevice,
    events: VecDeque<Report>,
}

impl Keyboard {
    pub fn open() -> Result<Keyboard> {
        let (kb, version) = Keyboard::open_read_only()?;
        if version == Some(p::FIRMWARE) { Ok(kb) } else { Err(Error::Firmware(version)) }
    }

    /// Opens whatever is there and reports its firmware. Callers must only read.
    pub fn open_read_only() -> Result<(Keyboard, Option<u8>)> {
        let api = HidApi::new().map_err(io)?;
        let info = api
            .device_list()
            .find(|d| {
                d.vendor_id() == VENDOR && d.product_id() == EVEREST_MAX && d.usage_page() == COMMAND_PAGE
            })
            .ok_or(Error::NotFound)?;
        let hid = info.open_device(&api).map_err(io)?;
        let mut kb = Keyboard { hid, events: VecDeque::new() };
        let version = (0..3).find_map(|_| kb.command(&p::get_device_info()).ok()).map(|r| r[4]);
        Ok((kb, version))
    }

    fn read(&mut self, timeout: Duration) -> Result<Option<Report>> {
        let mut r = [0u8; 64];
        let n = self.hid.read_timeout(&mut r, timeout.as_millis() as i32).map_err(io)?;
        Ok((n > 0).then_some(r))
    }

    fn keep(&mut self, r: Report) {
        if r[0] == 0x01 && self.events.len() < 256 {
            self.events.push_back(r);
        }
    }

    /// Waits up to `timeout` and returns the next key state report.
    pub fn next_event(&mut self, timeout: Duration) -> Result<Option<Report>> {
        if let Some(r) = self.events.pop_front() {
            return Ok(Some(r));
        }
        Ok(self.read(timeout)?.filter(|r| r[0] == 0x01))
    }

    /// Sends a command and waits for its own reply.
    pub fn command(&mut self, cmd: &Report) -> Result<Report> {
        while let Some(r) = self.read(Duration::ZERO)? {
            self.keep(r);
        }
        let mut out = [0u8; 65];
        out[1..].copy_from_slice(cmd);
        self.hid.write(&out).map_err(io)?;
        let end = Instant::now() + reply_time(cmd);
        while let Some(left) = end.checked_duration_since(Instant::now()) {
            let Some(r) = self.read(left)? else { break };
            if is_reply(cmd, &r) {
                return Ok(r);
            }
            if r[..2] == [0xFF, 0xAA] {
                return Err(Error::Refused(format!(
                    "The keyboard refused command {:02x} {:02x}",
                    cmd[0], cmd[1]
                )));
            }
            self.keep(r);
        }
        Err(Error::Refused(format!("No reply to command {:02x} {:02x}", cmd[0], cmd[1])))
    }

    pub fn commands(&mut self, cmds: &[Report]) -> Result<()> {
        cmds.iter().try_for_each(|c| self.command(c).map(drop))
    }

    /// The profile in use and the place of the effect it shows.
    pub fn profile(&mut self) -> Result<(u8, u8)> {
        let r = self.command(&p::get_device_info())?;
        let profile = p::profile_in(&r).ok_or_else(|| Error::Refused("No profile in the reply".into()))?;
        Ok((profile, r[11]))
    }

    pub fn clock_face(&mut self) -> Result<ClockFace> {
        self.command(&p::get_clock()).map(|r| p::face_in(&r))
    }

    pub fn dock(&mut self) -> Result<Dock> {
        self.command(&p::get_dock()).map(|r| Dock::read(&p::dock_in(&r)))
    }

    /// Which of our dashes the dial shows, see [`p::dash_up`].
    pub fn dash_up(&mut self) -> Result<Option<u8>> {
        self.command(&p::get_dock()).map(|r| p::dash_up(&r))
    }

    /// Changes the dock's settings and leaves everything else in them alone.
    pub fn set_dock(&mut self, dock: &Dock) -> Result<()> {
        let mut bytes = p::dock_in(&self.command(&p::get_dock())?);
        dock.write_into(&mut bytes);
        self.command(&p::set_dock(&bytes)).map(drop)
    }

    // ---- Pictures --------------------------------------------------------------------------

    /// Sends a picture into the keyboard's flash, which wears, so never on a timer. Takes from
    /// several seconds to a few minutes and holds up everything else, so `progress` is told the
    /// percentage as it goes.
    pub fn set_picture(&mut self, place: Place, rgb565: &[u8], progress: &mut dyn FnMut(u8)) -> Result<()> {
        assert_eq!(rgb565.len(), place.bytes());
        if let Place::Key { profile, key } = place {
            assert!(key < 4 && (1..=5).contains(&profile));
        }
        let mut last = Error::NotFound;
        for _ in 0..2 {
            match self.try_picture(place, rgb565, progress) {
                Ok(()) => return Ok(()),
                Err(e) => last = e,
            }
            // Leaves transfer mode, so that the keyboard accepts commands again.
            let _ = self.command(&p::picture_abort());
        }
        Err(last)
    }

    fn feature(&mut self, data: &[u8], wait: Duration) -> Result<Report> {
        let mut out = [0u8; 65];
        out[1..=data.len()].copy_from_slice(data);
        self.hid.send_feature_report(&out).map_err(io)?;
        sleep(wait);
        let mut back = [0u8; 65];
        self.hid.get_feature_report(&mut back).map_err(io)?;
        let mut r = [0u8; 64];
        r.copy_from_slice(&back[1..]);
        Ok(r)
    }

    /// Repeats a setup step while the keyboard says it is busy.
    fn feature_until_ready(&mut self, data: &Report, wait: Duration) -> Result<()> {
        for _ in 0..10 {
            let r = self.feature(data, wait)?;
            match (r[2] == data[2], r[3]) {
                (true, 0xFA) => return Ok(()),
                (_, 0xFE) => return Err(Error::Refused("The keyboard refused the picture".into())),
                _ => sleep(Duration::from_millis(120)),
            }
        }
        Err(Error::Refused("The keyboard is not ready for a picture".into()))
    }

    fn try_picture(&mut self, place: Place, data: &[u8], progress: &mut dyn FnMut(u8)) -> Result<()> {
        let mut data = data.to_vec();
        if p::picture_sum(&data) == 0 {
            // The keyboard reads a zero sum as "none", so nudge one pixel.
            data[0] = data[0].wrapping_add(1);
        }
        let sum = p::picture_sum(&data);
        self.feature_until_ready(&p::picture_target(place), Duration::from_millis(1))?;
        let header = p::picture_header(data.len() as u32, sum, place);
        self.feature_until_ready(&header, Duration::from_millis(110))?;
        sleep(Duration::from_millis(120));
        let blocks = data.len().div_ceil(64);
        // The keyboard checks the whole picture after the last block, which takes longer for more.
        let check = Duration::from_millis(610 + 600 * (data.len() as u64 >> 16));
        for (i, block) in data.chunks(64).enumerate() {
            let sent = (i * 64 + block.len()) as u32;
            self.send_block(block, sent, (i + 1 == blocks).then_some((sum, check)))?;
            progress(((i + 1) * 100 / blocks) as u8);
        }
        Ok(())
    }

    /// Sends one block. `sent` is the running total and `last` has the sum and the wait of the last one.
    fn send_block(&mut self, block: &[u8], sent: u32, last: Option<(u16, Duration)>) -> Result<()> {
        let wait = last.map_or(Duration::from_millis(1), |l| l.1);
        for _ in 0..200 {
            let r = self.feature(block, wait)?;
            let got = u32::from_le_bytes([r[4], r[5], r[6], 0]);
            match r[3] {
                0xFC => return Ok(()),
                0xFA if got == sent => {
                    return match last {
                        Some((s, _)) if s != u16::from_le_bytes([r[7], r[8]]) => {
                            Err(Error::Refused("The picture arrived damaged".into()))
                        }
                        _ => Ok(()),
                    };
                }
                0xFA if got > sent => {
                    return Err(Error::Refused("The picture transfer lost its place".into()));
                }
                0xFE if last.is_none() => {
                    return Err(Error::Refused("The keyboard refused the picture".into()));
                }
                _ => sleep(Duration::from_millis(2)),
            }
        }
        Err(Error::Refused("The picture transfer stalled".into()))
    }
}

fn is_reply(cmd: &Report, r: &Report) -> bool {
    // Only the 11 family is polled by several programs, and there the second byte names the command.
    r[0] == cmd[0] && (cmd[0] != 0x11 || r[1] == cmd[1])
}

fn reply_time(cmd: &Report) -> Duration {
    Duration::from_millis(match (cmd[0], cmd[1]) {
        (0x14, 0x00) => 950,
        (0x13, 0x55) => 1300,
        // Writing the dock's settings, not reading them.
        (0x11, 0x14) if cmd[3] == 1 => 2800,
        _ => 600,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replies_are_matched_by_command() {
        let mut reply = [0u8; 64];
        reply[..2].copy_from_slice(&[0x11, 0x14]);
        assert!(is_reply(&p::get_dock(), &reply));
        assert!(!is_reply(&p::get_device_info(), &reply));
        assert!(!is_reply(&p::get_clock(), &reply));
    }

    #[test]
    fn slow_commands_get_longer() {
        let l = p::Lighting::default();
        let [slot, effect] = p::show_lighting(1, &l);
        let save = p::save_lighting(l.effect);
        assert!(reply_time(&save) > reply_time(&slot) && reply_time(&slot) > reply_time(&effect));
        assert!(reply_time(&p::set_dock(&[0; 29])) > reply_time(&p::get_dock()));
    }
}
