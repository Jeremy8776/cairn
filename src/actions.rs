//! What the PC does when a key is pressed. The keyboard cannot do these by itself, so they need
//! Cairn running.
//!
//! [`Hands`] carries them out on a thread of its own, in order, so that a slow one never holds up
//! the keyboard. Acts that belong to Cairn itself are handed back to the app.

use crate::{audio, dialogs, input, obs};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::mpsc::{Sender, channel};
use std::time::Duration;
use windows::Win32::System::Shutdown::LockWorkStation;

/// One thing to do. A key can have several, which run one after the other.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Act {
    /// A program, file, folder or web address, opened the way Windows would.
    Open(String),
    /// Text, typed as if by hand.
    Type(String),
    /// A key by name, with modifiers as in `protocol::keys`.
    Press {
        code: String,
        modifiers: u8,
    },
    Do(Task),
    Profile(u8),
    /// Starts a timer of this many minutes, or stops the one that runs.
    Timer(u16),
    /// Milliseconds before the next act.
    Wait(u16),
    Obs {
        request: obs::Request,
        name: String,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Task {
    Lock,
    TaskManager,
    Explorer,
    Hibernate,
    Screenshot,
    Microphone,
    NextSpeaker,
    PlayPause,
    NextTrack,
    PreviousTrack,
    Mute,
    VolumeUp,
    VolumeDown,
    // Cairn's own.
    Lights,
    Brighter,
    Dimmer,
    NextEffect,
    OpenCairn,
}

/// Names for the window, in the order it lists them.
pub const TASKS: [(Task, &str); 18] = [
    (Task::Lock, "Lock the PC"),
    (Task::Hibernate, "Hibernate"),
    (Task::TaskManager, "Open Task Manager"),
    (Task::Explorer, "Open File Explorer"),
    (Task::Screenshot, "Take a screenshot"),
    (Task::Microphone, "Microphone on or off"),
    (Task::NextSpeaker, "Switch to the next speaker"),
    (Task::PlayPause, "Play or pause"),
    (Task::NextTrack, "Next track"),
    (Task::PreviousTrack, "Previous track"),
    (Task::Mute, "Mute"),
    (Task::VolumeUp, "Volume up"),
    (Task::VolumeDown, "Volume down"),
    (Task::Lights, "Key lights on or off"),
    (Task::Brighter, "Key lights brighter"),
    (Task::Dimmer, "Key lights dimmer"),
    (Task::NextEffect, "Next lighting effect"),
    (Task::OpenCairn, "Open Cairn"),
];

/// The most one key can do in a row, and the longest text or address.
const MOST_ACTS: usize = 20;
const LONGEST_TEXT: usize = 2000;

impl Act {
    /// Whether this makes sense. Everything from the window or a file passes through here.
    pub fn valid(&self) -> bool {
        let text = |t: &str| !t.trim().is_empty() && t.len() <= LONGEST_TEXT && !t.contains('\0');
        match self {
            Act::Open(t) => text(t),
            Act::Type(t) => text(t),
            Act::Press { code, .. } => crate::layout::find(code).is_some_and(|k| k.vk != 0),
            Act::Profile(p) => (1..=5).contains(p),
            Act::Timer(minutes) => (1..=600).contains(minutes),
            Act::Wait(ms) => *ms <= 60_000,
            Act::Obs { request, name } => !request.needs_name() || text(name),
            Act::Do(_) => true,
        }
    }

    pub fn all_valid(acts: &[Act]) -> bool {
        acts.len() <= MOST_ACTS && acts.iter().all(Act::valid)
    }

    /// Acts that the app has to do, because they change its settings or the keyboard.
    fn is_for_app(&self) -> bool {
        matches!(
            self,
            Act::Profile(_)
                | Act::Timer(_)
                | Act::Do(Task::Lights | Task::Brighter | Task::Dimmer | Task::NextEffect | Task::OpenCairn)
        )
    }
}

/// What comes back from the thread.
#[derive(Clone, Debug, PartialEq)]
pub enum Handed {
    Act(Act),
    Problem(String),
}

/// The thread that carries out acts.
pub struct Hands(Sender<Vec<Act>>);

impl Hands {
    pub fn start(back: impl Fn(Handed) + Send + 'static) -> Hands {
        let (tx, rx) = channel::<Vec<Act>>();
        std::thread::spawn(move || {
            for acts in rx {
                for act in acts {
                    if act.is_for_app() {
                        back(Handed::Act(act));
                    } else if let Err(e) = carry_out(&act) {
                        back(Handed::Problem(e));
                        break;
                    }
                }
            }
        });
        Hands(tx)
    }

    pub fn run(&self, acts: Vec<Act>) {
        // The thread only ends with the program.
        let _ = self.0.send(acts);
    }
}

fn carry_out(act: &Act) -> Result<(), String> {
    match act {
        Act::Open(target) => dialogs::launch(Path::new(target)),
        Act::Type(text) => input::type_text(text),
        Act::Press { code, modifiers } => input::press(code, *modifiers),
        Act::Wait(ms) => {
            std::thread::sleep(Duration::from_millis((*ms).into()));
            Ok(())
        }
        Act::Obs { request, name } => obs::ask(*request, name),
        Act::Do(task) => carry_out_task(*task),
        Act::Profile(_) | Act::Timer(_) => Ok(()),
    }
}

fn carry_out_task(task: Task) -> Result<(), String> {
    match task {
        Task::Lock => unsafe { LockWorkStation() }.map_err(|e| e.message()),
        Task::TaskManager => dialogs::launch(Path::new("taskmgr.exe")),
        Task::Explorer => dialogs::launch(Path::new("explorer.exe")),
        Task::Hibernate => dialogs::launch_with(Path::new("shutdown.exe"), "/h"),
        Task::Screenshot => input::press("KeyS", crate::protocol::WIN | crate::protocol::SHIFT),
        Task::Microphone => audio::toggle_microphone(),
        Task::NextSpeaker => audio::next_speaker(),
        Task::PlayPause => input::tap(input::PLAY_PAUSE),
        Task::NextTrack => input::tap(input::NEXT_TRACK),
        Task::PreviousTrack => input::tap(input::PREVIOUS_TRACK),
        Task::Mute => input::tap(input::MUTE),
        Task::VolumeUp => input::tap(input::VOLUME_UP),
        Task::VolumeDown => input::tap(input::VOLUME_DOWN),
        Task::Lights | Task::Brighter | Task::Dimmer | Task::NextEffect | Task::OpenCairn => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn acts_keep_their_shape_in_the_settings_file() {
        let acts = vec![
            Act::Open("https://example.com".into()),
            Act::Press { code: "KeyS".into(), modifiers: 1 },
            Act::Do(Task::NextSpeaker),
            Act::Obs { request: obs::Request::Record, name: String::new() },
        ];
        let text = serde_json::to_string(&acts).unwrap();
        assert!(text.contains(r#"{"do":"next-speaker"}"#), "{text}");
        assert_eq!(serde_json::from_str::<Vec<Act>>(&text).unwrap(), acts);
    }

    #[test]
    fn nonsense_is_not_valid() {
        for bad in [
            Act::Open("  ".into()),
            Act::Type("a\0b".into()),
            Act::Type("x".repeat(LONGEST_TEXT + 1)),
            Act::Press { code: "Fn".into(), modifiers: 0 },
            Act::Profile(6),
            Act::Timer(0),
            Act::Obs { request: obs::Request::Scene, name: String::new() },
        ] {
            assert!(!bad.valid(), "{bad:?}");
        }
        assert!(Act::all_valid(&[Act::Wait(10), Act::Do(Task::Lock)]));
        assert!(!Act::all_valid(&vec![Act::Wait(1); MOST_ACTS + 1]));
    }

    #[test]
    fn acts_run_in_order_and_cairns_own_come_back() {
        let (tx, rx) = channel();
        let hands = Hands::start(move |h| drop(tx.send(h)));
        hands.run(vec![Act::Wait(20), Act::Timer(5), Act::Do(Task::Lights)]);
        assert_eq!(rx.recv().unwrap(), Handed::Act(Act::Timer(5)));
        assert_eq!(rx.recv().unwrap(), Handed::Act(Act::Do(Task::Lights)));
    }

    #[test]
    fn every_task_has_a_name() {
        let mut names: Vec<_> = TASKS.iter().map(|t| t.1).collect();
        names.dedup();
        assert_eq!(names.len(), TASKS.len());
    }
}
