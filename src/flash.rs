//! What is in the dial's flash, as far as it is known. The dial cannot be asked, so it is kept in a file beside
//! the settings, and not in them: a restored backup must not change it.
//!
//! `firmware/install.py` writes down which version of our program it installed. Without that, or without the
//! figures, nothing may be offered that needs them: an older version draws nothing there.

use crate::dash::film;
use serde::{Deserialize, Serialize};
use std::path::Path;

pub const FILE: &str = "dial.json";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Flash {
    /// The version of our own program, or 0 for Mountain's or an unknown one.
    pub program: u8,
    /// The sum of the figures in the place of the dial's own picture, once all of them are there.
    pub shapes: Option<u32>,
}

impl Flash {
    /// A missing or damaged file counts as nothing known.
    pub fn load(path: &Path) -> Flash {
        std::fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    pub fn save(self, path: &Path) -> Result<(), String> {
        let text = serde_json::to_string(&self).map_err(|e| e.to_string())?;
        std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// Whether the figures that belong to this Cairn are there, or `None` if the dial's program cannot draw them.
    pub fn films(self) -> Option<bool> {
        (self.program >= film::PROGRAM).then(|| self.shapes == Some(film::sum()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn figures_need_the_right_program_and_the_right_store() {
        let of = |program, shapes| Flash { program, shapes }.films();
        assert_eq!((of(0, None), of(4, Some(film::sum()))), (None, None));
        assert_eq!((of(5, None), of(5, Some(film::sum() ^ 1))), (Some(false), Some(false)));
        assert_eq!(of(5, Some(film::sum())), Some(true));
    }

    #[test]
    fn what_the_installer_writes_is_read_and_a_damaged_file_is_nothing() {
        let path = std::env::temp_dir().join(format!("cairn-dial-{}.json", std::process::id()));
        assert_eq!(Flash::load(&path), Flash::default());
        std::fs::write(&path, r#"{"program": 5}"#).unwrap();
        assert_eq!(Flash::load(&path), Flash { program: 5, shapes: None });
        let all = Flash { program: 5, shapes: Some(7) };
        all.save(&path).unwrap();
        assert_eq!(Flash::load(&path), all);
        std::fs::write(&path, "{").unwrap();
        assert_eq!(Flash::load(&path), Flash::default());
        std::fs::remove_file(path).unwrap();
    }
}
