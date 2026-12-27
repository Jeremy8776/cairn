//! The figures of the spinning dash and the dial's own picture, which share one place in the dial.

use super::{App, Outcome};
use crate::dash::film;
use crate::flash::{self, Flash};
use crate::worker;

impl App {
    /// Sends the figures. Until all of them are there, no dash with one is on the dial.
    pub(super) fn send_shapes(&mut self) -> Outcome {
        if self.flash.films().is_none() {
            return Err("The dial's program cannot draw the figures yet.".into());
        }
        self.dial_picture_goes()?;
        self.worker.send(worker::Request::Shapes);
        Ok(())
    }

    /// Something else is about to take the place of whatever is there now.
    pub(super) fn dial_picture_goes(&mut self) -> Outcome {
        self.keep_flash(Flash { shapes: None, ..self.flash })
    }

    /// The dial has all of the figures, so their dash can go on it.
    pub(super) fn shapes_there(&mut self) -> Outcome {
        self.config.dashes.spin();
        self.keep_flash(Flash { shapes: Some(film::sum()), ..self.flash })?;
        self.save()
    }

    fn keep_flash(&mut self, flash: Flash) -> Outcome {
        if flash != self.flash {
            flash.save(&self.beside(flash::FILE))?;
            self.flash = flash;
        }
        self.show_dashes();
        Ok(())
    }

    /// Has the worker show the dashes as they are now in the settings.
    pub(super) fn show_dashes(&mut self) {
        self.config.dashes.films = self.flash.films() == Some(true);
        self.worker.send(worker::Request::Dashes(self.config.dashes.to_show()));
    }
}
