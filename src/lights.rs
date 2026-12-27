//! What the key lights show at the moment: the stored effect, or frames drawn by Cairn.
//!
//! Only [`Lights::store`] writes something that lasts. Frames are shown and never saved, so the
//! keyboard goes back to its stored effect when it is plugged in again.

use crate::device::{Keyboard, Result};
use crate::layout::KEYS;
use crate::live::{self, Paint, Readings, Signals};
use crate::protocol::{self as p, Effect, Frame, Lighting, Report};
use std::time::{Duration, Instant};
use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;

/// Time between frames. Other projects measured that the keyboard keeps up with about twice this.
const FRAME: Duration = Duration::from_millis(50);
/// How much of its glow a key loses with each frame after it was pressed.
const FADE: f32 = 0.08;

/// The lighting of a profile. `lighting` is `None` until the user has chosen one.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Look {
    pub lighting: Option<Lighting>,
    pub paint: Paint,
}

pub struct Lights {
    look: Look,
    profile: u8,
    start: Instant,
    next: Instant,
    /// The packets of the last frame while frames are shown, to send only what changes.
    sent: Option<Vec<Report>>,
    /// Where the keyboard keeps the effect it shows, noted before a signal covers one that was never
    /// chosen here.
    place: Option<u8>,
    /// Off because nobody is there, or because the user switched them off.
    off: bool,
    /// How much each key still glows from being pressed.
    glow: [f32; p::KEY_LIGHTS],
}

impl Lights {
    pub fn new(profile: u8, look: Look) -> Lights {
        let now = Instant::now();
        Lights {
            look,
            profile,
            start: now,
            next: now,
            sent: None,
            place: None,
            off: false,
            glow: [0.0; p::KEY_LIGHTS],
        }
    }

    pub fn off(&self) -> bool {
        self.off
    }

    pub fn set_off(&mut self, kb: &mut Keyboard, off: bool) -> Result<()> {
        if self.off == off {
            return Ok(());
        }
        kb.command(&p::set_lights(!off))?;
        self.off = off;
        // Start afresh, in case the keyboard dropped the last frame.
        if !off && self.sent.is_some() { self.show(kb) } else { Ok(()) }
    }

    fn is_live(&self) -> bool {
        self.look.lighting.as_ref().is_some_and(|l| l.effect.live())
    }

    /// Takes in what the keyboard already shows. Writes nothing.
    pub fn adopt(&mut self, profile: u8, look: Look) {
        (self.profile, self.look, self.sent, self.place) = (profile, look, None, None);
    }

    /// Switches the keyboard to a profile.
    pub fn switch(&mut self, kb: &mut Keyboard, profile: u8, look: Look) -> Result<()> {
        self.adopt(profile, look);
        self.show(kb)
    }

    /// Shows a look and keeps it in the keyboard, unless it is one that Cairn draws.
    pub fn store(&mut self, kb: &mut Keyboard, look: Look) -> Result<()> {
        self.adopt(self.profile, look);
        self.show(kb)?;
        match &self.look.lighting {
            Some(l) if !l.effect.live() => kb.command(&p::save_lighting(l.effect)).map(drop),
            _ => Ok(()),
        }
    }

    /// Shows the look as it is, without anything over it.
    pub fn show(&mut self, kb: &mut Keyboard) -> Result<()> {
        let paint = &self.look.paint;
        let shown = match &self.look.lighting {
            // What a profile that was never set from here shows is only known once a signal has
            // covered it. Otherwise this picks the first place, which holds a steady colour.
            None => kb.command(&p::select_place(self.profile, self.place.unwrap_or(0))).map(drop),
            Some(l) if l.effect.live() => Ok(()),
            Some(l) if l.effect == Effect::Custom => {
                open(kb, self.profile)?;
                kb.commands(&p::frame_packets(&paint.frame(l.brightness)))?;
                kb.commands(&p::key_effect_packets(l, &paint.key_effects()))
            }
            Some(l) => kb.commands(&p::show_lighting(self.profile, l)),
        };
        // After a failure the frame stays known, so that `draw` tries this again.
        shown.inspect(|()| (self.sent, self.place) = (None, None))
    }

    /// Draws the next frame when it is time and there is something to draw.
    pub fn draw(&mut self, kb: &mut Keyboard, signals: &Signals, now: &Readings) -> Result<()> {
        if self.off {
            return Ok(());
        }
        // Signals over an effect that is not known go on dark keys.
        let dark = Lighting { effect: Effect::Off, ..Lighting::default() };
        let l = self.look.lighting.as_ref().unwrap_or(&dark);
        if !l.effect.live() && !signals.any() {
            // Signals have just gone, so the stored effect has to come back.
            return if self.sent.is_some() { self.show(kb) } else { Ok(()) };
        }
        let t = Instant::now();
        if t < self.next {
            return Ok(());
        }
        self.next = t + FRAME;
        let at = self.start.elapsed().as_secs_f32();
        let mut frame: Frame = live::render(l, &self.look.paint, at, now);
        if l.effect == Effect::Reactive {
            fade(&mut self.glow);
            live::react(&mut frame, l, &self.glow);
        }
        signals.draw(&mut frame, at);
        let packets = p::frame_packets(&frame);
        match &self.sent {
            Some(sent) => {
                for (new, _) in packets.iter().zip(sent).filter(|(new, old)| new != old) {
                    kb.command(new)?;
                }
            }
            None => {
                // Once is enough: after a failed try the keyboard may already show the frame.
                if self.look.lighting.is_none() && self.place.is_none() {
                    self.place = Some(kb.profile()?.1);
                }
                open(kb, self.profile)?;
                kb.commands(&packets)?;
                // Every key steady, whatever single-key effects are stored.
                kb.commands(&p::key_effect_packets(l, &[None; p::KEY_LIGHTS]))?;
            }
        }
        self.sent = Some(packets);
        Ok(())
    }

    /// How long the worker may wait for key presses before the next frame is due.
    pub fn patience(&self) -> Duration {
        let streaming = !self.off && (self.sent.is_some() || self.is_live());
        if streaming { self.next.saturating_duration_since(Instant::now()) } else { FRAME * 5 }
    }
}

/// Looks at which keys are down right now. Nothing about them is kept but the fading light.
fn fade(glow: &mut [f32; p::KEY_LIGHTS]) {
    for k in KEYS.iter().filter(|k| k.vk != 0) {
        let g = &mut glow[k.light as usize];
        let down = unsafe { GetAsyncKeyState(k.vk.into()) } < 0;
        *g = if down { 1.0 } else { (*g - FADE).max(0.0) };
    }
}

fn open(kb: &mut Keyboard, profile: u8) -> Result<()> {
    kb.commands(&[p::select_slot(profile, Effect::Custom), p::open_frames()])
}
