//! How another program, or a second copy of this one, tells the running Cairn something: one short
//! JSON note through a named pipe. Only programs of the same Windows user can write to it.
//!
//! `cairn.exe --status 40`, `busy`, `done`, `failed` or `off` is for scripts. `cairn.exe --claude` is
//! what Claude Code runs. Both end at once and say nothing, whether or not Cairn is running.

use super::{Busy, Shared, Source, claude};
use serde::{Deserialize, Serialize};
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::os::windows::io::{AsRawHandle, FromRawHandle};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{ERROR_PIPE_BUSY, HANDLE};
use windows::Win32::Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_INBOUND};
use windows::Win32::System::Pipes::*;
use windows::core::w;

const PIPE: &str = r"\\.\pipe\Cairn";
const LONGEST: u32 = 4096;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Note {
    /// In percent, or `None` when nobody knows.
    Busy(Option<f32>),
    Ended {
        good: bool,
    },
    Off,
    Claude {
        session: String,
        news: claude::News,
    },
}

/// Deals with a command line that is only a message for the running copy. False if it is not one.
pub fn command(args: &[String]) -> bool {
    let note = match args {
        [flag, what] if flag == "--status" => status(what),
        [flag] if flag == claude::FLAG => claude::note(std::io::stdin()),
        _ => return args.first().is_some_and(|a| a == "--status"),
    };
    if let Some(n) = note {
        send(&n);
    }
    true
}

fn status(what: &str) -> Option<Note> {
    Some(match what {
        "busy" => Note::Busy(None),
        "done" => Note::Ended { good: true },
        "failed" => Note::Ended { good: false },
        "off" => Note::Off,
        n => Note::Busy(Some(n.trim_end_matches('%').parse().ok().filter(|p| (0.0..=100.0).contains(p))?)),
    })
}

fn send(n: &Note) {
    let Ok(text) = serde_json::to_vec(n) else { return };
    for _ in 0..25 {
        match OpenOptions::new().write(true).open(PIPE) {
            Ok(mut pipe) => return drop(pipe.write_all(&text)),
            // Another note is being read.
            Err(e) if e.raw_os_error() == Some(ERROR_PIPE_BUSY.0 as i32) => {
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(_) => return,
        }
    }
}

pub(super) fn listen(to: Shared) {
    let pipe = unsafe {
        CreateNamedPipeW(
            w!(r"\\.\pipe\Cairn"),
            PIPE_ACCESS_INBOUND | FILE_FLAG_FIRST_PIPE_INSTANCE,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            1,
            0,
            LONGEST,
            0,
            None,
        )
    };
    if pipe.is_invalid() {
        return;
    }
    // SAFETY: the pipe was just made and belongs to nobody else.
    let pipe = unsafe { File::from_raw_handle(pipe.0) };
    let handle = HANDLE(pipe.as_raw_handle());
    loop {
        // An error can mean that someone connected a moment ago, so the reading decides.
        let _ = unsafe { ConnectNamedPipe(handle, None) };
        let mut text = Vec::new();
        let read = (&pipe).take(LONGEST.into()).read_to_end(&mut text);
        let _ = unsafe { DisconnectNamedPipe(handle) };
        if read.is_err() && text.is_empty() {
            std::thread::sleep(Duration::from_millis(50));
        }
        if let Ok(n) = serde_json::from_slice(&text) {
            take(&to, n);
        }
    }
}

fn take(to: &Shared, n: Note) {
    let (mut b, now) = (to.board(), Instant::now());
    b.told = matches!(n, Note::Busy(_)).then_some(now).or(b.told);
    match n {
        Note::Busy(percent) => {
            let busy = percent.map_or(Busy::Unknown, |p| Busy::Known((p / 100.0).clamp(0.0, 1.0)));
            b.show(Source::Told, Some(busy));
        }
        Note::Ended { good } => b.end(Source::Told, good, now),
        Note::Off => b.show(Source::Told, None),
        Note::Claude { session, news } => b.waiting.take(session, news, now),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_words_and_numbers() {
        assert_eq!(status("40"), Some(Note::Busy(Some(40.0))));
        assert_eq!(status("7.5%"), Some(Note::Busy(Some(7.5))));
        assert_eq!(status("done"), Some(Note::Ended { good: true }));
        for bad in ["", "101", "-1", "NaN", "finished"] {
            assert_eq!(status(bad), None, "{bad}");
        }
    }

    #[test]
    fn only_messages_are_taken_from_the_command_line() {
        let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert!(!command(&args(&[])));
        assert!(!command(&args(&["--tray"])));
        assert!(command(&args(&["--status"])), "a slip must not open the window");
    }

    #[test]
    fn notes_survive_the_trip() {
        let n = Note::Claude { session: "a".into(), news: claude::News::Finished };
        assert_eq!(serde_json::from_slice::<Note>(&serde_json::to_vec(&n).unwrap()).unwrap(), n);
    }
}
