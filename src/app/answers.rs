//! What the window asks for, one function for each kind of thing.

use super::{App, Outcome, place_of};
use crate::backup::Backup;
use crate::catalogue::saver_for;
use crate::config::{KeyAction, Macro};
use crate::dash::looks::Looks;
use crate::news::claude;
use crate::protocol::{Dock, Effect, Place};
use crate::request::{Request, place};
use crate::worker::{self, Figures};
use crate::{dialogs, layout, picture, registry};
use serde_json::json;
use std::path::Path;

/// Mountain's own page. Cairn never downloads or installs firmware itself.
const FIRMWARE_PAGE: &str = "https://mountain.gg/support/";

impl App {
    pub(super) fn answer(&mut self, r: Request) -> Outcome {
        match r {
            Request::Ready => self.figures = Figures::default(),

            Request::Lighting { lighting } => return self.light(lighting),
            Request::Paint { paint } => {
                self.config.current_mut().paint = paint;
                return self.effect(Effect::Custom);
            }
            Request::Lights { on } => return self.lights(on),
            Request::Colors { colors } => {
                self.config.colors = colors;
                return self.save();
            }

            Request::Key { key, action } => return self.set_key(key, action),
            Request::ResetKeys => return self.reset_keys(),
            Request::Learn { key } => {
                self.learning = key.clone();
                self.worker.send(worker::Request::Learn(key));
            }
            Request::OpenPicture { screen } => return self.open_picture(screen),
            Request::Picture { screen, image } => {
                let place = place(screen, self.config.profile);
                if place == Place::Dial && self.flash.films() == Some(true) {
                    return Err("The figures of the Spinner are in the place of that picture.".into());
                }
                let image = picture::from_page(&image, place.size())?;
                if place == Place::Dial {
                    self.dial_picture_goes()?;
                }
                let copy = picture::file(&self.beside("pictures"), place);
                self.worker.send(worker::Request::Picture { place, image, copy });
            }
            Request::ChooseFile => self.tell_path(dialogs::choose_file(self.owner(), &dialogs::PROGRAM)),
            Request::ChooseFolder => self.tell_path(dialogs::choose_folder(self.owner())),

            Request::OpenMacro { name } => {
                let m = self.find_macro(&name)?;
                self.call("macro", m);
            }
            Request::SaveMacro { old, content } => return self.save_macro(old, content),
            Request::DeleteMacro { name } => return self.delete_macro(&name),
            Request::ExportMacro { name } => {
                let content = self.find_macro(&name)?.clone();
                return self.export(&name, &Backup::Macro { content });
            }

            Request::Dial { dial } => {
                self.config.dial = dial;
                self.worker.send(worker::Request::Dial(dial));
                return self.save();
            }
            // `catch_up` has answered these.
            Request::Draft { .. } => {}
            Request::Dashes { dashes } => {
                let dashes = Looks { films: self.config.dashes.films, ..dashes };
                dashes.check()?;
                self.config.dashes = dashes;
                self.show_dashes();
                return self.save();
            }
            Request::Shapes => return self.send_shapes(),
            Request::Face { face } => {
                self.worker.send(worker::Request::Face(face));
                // The screensaver's clock has a number for each face.
                if let Some(dock) = self.worker.status().dock {
                    let saver = saver_for(dock.saver, face);
                    if saver != dock.saver {
                        self.worker.send(worker::Request::Dock(Dock { saver, ..dock }));
                    }
                }
            }
            Request::Dock { dock } => {
                let saver = saver_for(dock.saver, self.worker.status().face);
                self.worker.send(worker::Request::Dock(Dock { saver, ..dock }));
            }
            Request::Timer { minutes } => self.worker.send(worker::Request::Timer(minutes)),

            Request::Profile { profile } => return self.switch_profile(profile),
            Request::Rename { name } => {
                self.config.current_mut().name = name;
                return self.save();
            }
            Request::ChooseProgram => {
                if let Some(path) = dialogs::choose_file(self.owner(), &dialogs::PROGRAM) {
                    self.config.current_mut().program = Some(path.display().to_string());
                    return self.save();
                }
            }
            Request::ForgetProgram => {
                self.config.current_mut().program = None;
                return self.save();
            }
            Request::CopyProfile { to } => return self.copy_profile(to),
            Request::ExportProfile => {
                let name = crate::ui::profile_name(&self.config, self.config.profile);
                return self.export(&name, &Backup::of_profile(&self.config));
            }

            Request::Habits { habits } => {
                self.config.habits = habits;
                self.worker.send(worker::Request::Habits(habits));
                return self.save();
            }
            Request::Game { game } => {
                self.config.game = game;
                self.worker.send(worker::Request::Game(game));
                return self.save();
            }
            Request::Indicators { on } => {
                self.config.indicators = on;
                self.worker.send(worker::Request::Indicators(on));
                return self.save();
            }
            Request::ExportSettings => {
                let settings = Box::new(self.config.clone());
                return self.export("Cairn settings", &Backup::Settings { settings });
            }
            Request::Import => return self.import(),
            Request::Claude { on } => return claude::listen(on),
            Request::Demo => self.worker.send(worker::Request::Demo),
            Request::Startup { on } => return registry::set_starts_with_windows(on),
            Request::Firmware => dialogs::open(Path::new(FIRMWARE_PAGE)),
            Request::Folder => dialogs::open(self.path.parent().unwrap_or(Path::new("."))),
        }
        Ok(())
    }

    pub(super) fn call(&self, function: &str, value: &impl serde::Serialize) {
        if let Some(w) = &self.window {
            w.call(function, value);
        }
    }

    fn tell_path(&self, path: Option<std::path::PathBuf>) {
        if let Some(p) = path {
            self.call("chosen", &p.display().to_string());
        }
    }

    // ---- Keys --------------------------------------------------------------------------------

    fn set_key(&mut self, code: String, action: KeyAction) -> Outcome {
        self.stop_learning();
        let Some(job) = self.key_job(&code, &action)? else { return Ok(()) };
        self.worker.send(worker::Request::Keys(vec![job]));
        let must_learn = matches!(action, KeyAction::Pc(_)) && place_of(&self.config, &code).is_none();
        let keys = &mut self.config.current_mut().keys;
        // What an unlisted display key does is not known, so for those even "normal" is worth keeping.
        if action == KeyAction::Normal && layout::screen(&code).is_none() {
            keys.remove(&code);
        } else {
            keys.insert(code.clone(), action);
        }
        self.watch();
        if must_learn {
            self.learning = Some(code.clone());
            self.worker.send(worker::Request::Learn(Some(code)));
        }
        self.save()
    }

    fn reset_keys(&mut self) -> Outcome {
        let changed = self.config.current().keys.clone();
        let text = format!("Put all {} changed keys of this profile back to normal?", changed.len());
        if changed.is_empty() || !dialogs::confirm(self.owner(), &text) {
            return Ok(());
        }
        self.stop_learning();
        let normal = changed
            .keys()
            .filter_map(|code| self.key_job(code, &KeyAction::Normal).transpose())
            .collect::<Result<_, _>>()?;
        self.worker.send(worker::Request::Keys(normal));
        self.config.current_mut().keys = changed
            .into_keys()
            .filter(|c| layout::screen(c).is_some())
            .map(|c| (c, KeyAction::Normal))
            .collect();
        self.watch();
        self.save()
    }

    fn open_picture(&mut self, screen: u8) -> Outcome {
        let Some(path) = dialogs::choose_file(self.owner(), &dialogs::PICTURE) else { return Ok(()) };
        let image = picture::load(&path, place(screen, 1).size())?;
        self.call("picture", &json!({ "screen": screen, "image": picture::to_page(&image)? }));
        Ok(())
    }

    // ---- Macros ------------------------------------------------------------------------------

    pub(super) fn find_macro(&self, name: &str) -> Result<&Macro, String> {
        let found = self.config.macros.iter().find(|m| m.name == name);
        found.ok_or_else(|| format!("There is no macro called {name}."))
    }

    fn save_macro(&mut self, old: Option<String>, content: Macro) -> Outcome {
        let name = content.name.clone();
        let at = old.and_then(|old| self.config.macros.iter().position(|m| m.name == old));
        if self.config.macros.iter().enumerate().any(|(n, m)| m.name == name && Some(n) != at) {
            return Err(format!("There is a macro called {name} already. Give this one another name."));
        }
        match at {
            Some(n) => {
                let before = std::mem::replace(&mut self.config.macros[n], content);
                self.macro_changed(&before.name, &name)?;
            }
            None => self.config.macros.push(content),
        }
        self.save()
    }

    /// Follows a new name, and has the keyboard get the new version on every key that plays it.
    fn macro_changed(&mut self, before: &str, now: &str) -> Outcome {
        let (before, now) = (KeyAction::Macro(before.into()), KeyAction::Macro(now.into()));
        let mut here = Vec::new();
        for (n, p) in self.config.profiles.iter_mut().enumerate() {
            for (code, a) in p.keys.iter_mut().filter(|k| *k.1 == before) {
                *a = now.clone();
                if n + 1 == self.config.profile as usize {
                    here.push(code.clone());
                } else {
                    self.config.unsent[n] = true;
                }
            }
        }
        let jobs = here.iter().filter_map(|code| self.key_job(code, &now).transpose());
        let jobs: Vec<_> = jobs.collect::<Result<_, _>>()?;
        if !jobs.is_empty() {
            self.worker.send(worker::Request::Keys(jobs));
        }
        Ok(())
    }

    fn delete_macro(&mut self, name: &str) -> Outcome {
        if let Some(place) = self.config.uses_macro(name) {
            return Err(format!("{name} is on {place}. Give that key something else first."));
        }
        if !dialogs::confirm(self.owner(), &format!("Delete the macro {name}?")) {
            return Ok(());
        }
        self.config.macros.retain(|m| m.name != name);
        self.save()
    }

    // ---- Files -------------------------------------------------------------------------------

    fn export(&self, name: &str, what: &Backup) -> Outcome {
        let name: String = name.chars().filter(|c| !r#"\/:*?"<>|"#.contains(*c)).collect();
        match dialogs::save_file(self.owner(), &dialogs::BACKUP, &name) {
            Some(path) => what.save(&path),
            None => Ok(()),
        }
    }

    fn import(&mut self) -> Outcome {
        let Some(path) = dialogs::choose_file(self.owner(), &dialogs::BACKUP) else { return Ok(()) };
        let file = Backup::load(&path)?;
        if !dialogs::confirm(self.owner(), &file.describe(&self.config)) {
            return Ok(());
        }
        let everything = matches!(file, Backup::Settings { .. });
        file.apply(&mut self.config)?;
        // The file does not know what this dial can do.
        self.show_dashes();
        if everything {
            let c = &self.config;
            self.worker.send(worker::Request::Dial(c.dial));
            self.worker.send(worker::Request::Habits(c.habits));
            self.worker.send(worker::Request::Game(c.game));
            self.worker.send(worker::Request::Indicators(c.indicators));
            return self.switch_profile(c.profile);
        }
        // The keys themselves follow as soon as the keyboard is free.
        self.watch();
        self.save()
    }
}
