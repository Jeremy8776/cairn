//! Switching, copying and sending whole profiles.
//!
//! The keyboard only takes keys for the profile in use. So a profile that was copied or restored is
//! marked in the settings, and sent the next time it is in use.

use super::{App, Outcome, look};
use crate::config::KeyAction;
use crate::layout;
use crate::protocol::{NORMAL, NOTHING, Place};
use crate::worker::{self, KeyJob};
use crate::{dialogs, picture, ui};

impl App {
    pub(super) fn switch_profile(&mut self, profile: u8) -> Outcome {
        self.stop_learning();
        self.config.profile = profile;
        self.worker.send(worker::Request::Profile { profile, look: look(&self.config) });
        self.watch();
        self.status = None;
        self.save()
    }

    /// What the keyboard has to be told so that a key does this, or `None` if nothing.
    pub(super) fn key_job(&self, code: &str, action: &KeyAction) -> Result<Option<(u8, KeyJob)>, String> {
        let number = |code: &str| layout::id(code).ok_or_else(|| format!("There is no key called {code}."));
        let job = match action {
            KeyAction::Unknown => return Ok(None),
            KeyAction::Normal => KeyJob::Function(NORMAL),
            KeyAction::Function(f) => KeyJob::Function(*f),
            KeyAction::Key(other) => KeyJob::Function(number(other)?.into()),
            KeyAction::Shortcut { code, modifiers } => {
                KeyJob::Shortcut { press: number(code)?, modifiers: *modifiers }
            }
            KeyAction::Macro(name) => {
                let m = self.find_macro(name)?;
                KeyJob::Macro { playback: m.playback, steps: m.steps.clone() }
            }
            // Silent for the PC, while Cairn notices the press and does the rest.
            KeyAction::Pc(_) => KeyJob::Function(NOTHING),
        };
        Ok(Some((number(code)?, job)))
    }

    /// Sends the profile in use if the keyboard does not have it yet.
    pub(super) fn send_unsent(&mut self) -> Outcome {
        let at = self.config.profile as usize - 1;
        if !std::mem::take(&mut self.config.unsent[at]) {
            return Ok(());
        }
        let p = self.config.current();
        // A key whose macro has gone is left as it is rather than holding up the others.
        let jobs: Vec<_> = p.keys.iter().filter_map(|(code, a)| self.key_job(code, a).ok()?).collect();
        if p.lighting.is_some() {
            self.worker.send(worker::Request::Look(look(&self.config)));
        }
        if !jobs.is_empty() {
            self.worker.send(worker::Request::Keys(jobs));
        }
        self.watch();
        self.save()
    }

    pub(super) fn copy_profile(&mut self, to: u8) -> Outcome {
        let from = self.config.profile;
        if to == from {
            return Ok(());
        }
        let (here, there) = (ui::profile_name(&self.config, from), ui::profile_name(&self.config, to));
        let text = format!(
            "Copy {here} over {there}?\n\n{there} loses its lighting and keys. The pictures are sent now, and \
             the rest when you switch to it."
        );
        if !dialogs::confirm(self.owner(), &text) {
            return Ok(());
        }
        let mut copy = self.config.current().clone();
        // One program cannot belong to two profiles, and the copy keeps its own name.
        copy.program = self.config.profiles[to as usize - 1].program.clone();
        copy.name = self.config.profiles[to as usize - 1].name.clone();
        self.config.replace(to, copy);
        let folder = self.beside("pictures");
        for key in 0..4 {
            let place = Place::Key { profile: to, key };
            let old = picture::file(&folder, Place::Key { profile: from, key });
            if let Ok(image) = picture::load(&old, place.size()) {
                let copy = picture::file(&folder, place);
                self.worker.send(worker::Request::Picture { place, image, copy });
            }
        }
        self.save()
    }
}
