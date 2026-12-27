//! Whether cargo or ninja is building, seen from the list of running programs. How far they are
//! cannot be seen, but the exit code says how it went.

use super::{Busy, Shared, Source};
use crate::programs::{self, Program};
use std::collections::HashMap;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::Threading::{GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};

const TOOLS: [&str; 2] = ["cargo.exe", "ninja.exe"];
/// Editors that build all the time without being asked.
const EDITORS: [&str; 1] = ["rust-analyzer.exe"];
const COMPILERS: [&str; 4] = ["rustc.exe", "clippy-driver.exe", "rustdoc.exe", "link.exe"];
const LOOK: Duration = Duration::from_secs(2);
/// Without a compiler for this long, cargo is running the program or its tests.
const PAUSE: Duration = Duration::from_secs(10);
/// Anything shorter is over before anyone looks away.
const SHORTEST: Duration = Duration::from_secs(10);
/// After `cargo run`, closing the program much later says nothing about the build.
const LATEST: Duration = Duration::from_secs(300);
const STOPPED_BY_HAND: u32 = 0xC000_013A;

pub(super) fn watch(to: Shared) {
    let mut builds = Builds::default();
    loop {
        std::thread::sleep(LOOK);
        if !to.board().wants(Source::Build) {
            builds = Builds::default();
            to.board().show(Source::Build, None);
            continue;
        }
        let now = Instant::now();
        let ended = builds.next(&programs::list(), now, Handle::open);
        let mut b = to.board();
        b.show(Source::Build, builds.busy(now).then_some(Busy::Unknown));
        if let Some(good) = ended {
            b.end(Source::Build, good, now);
        }
    }
}

/// Keeps a program's exit code readable after it has ended.
struct Handle(HANDLE);

impl Handle {
    fn open(pid: u32) -> Option<Handle> {
        unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok().map(Handle)
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

trait ExitCode {
    fn code(&self) -> Option<u32>;
}

impl ExitCode for Handle {
    fn code(&self) -> Option<u32> {
        let mut code = 0;
        unsafe { GetExitCodeProcess(self.0, &mut code) }.ok().map(|()| code)
    }
}

struct Build<H> {
    since: Instant,
    compiled: Option<Instant>,
    handle: Option<H>,
}

struct Builds<H>(HashMap<u32, Build<H>>);

impl<H> Default for Builds<H> {
    fn default() -> Self {
        Builds(HashMap::new())
    }
}

impl<H: ExitCode> Builds<H> {
    fn busy(&self, now: Instant) -> bool {
        self.0.values().any(|b| b.compiled.is_some_and(|c| now.duration_since(c) < PAUSE))
    }

    /// Takes in the running programs. Returns how a build went if one has just ended.
    fn next(&mut self, all: &[Program], now: Instant, open: impl Fn(u32) -> Option<H>) -> Option<bool> {
        let by_id: HashMap<u32, &Program> = all.iter().map(|p| (p.id, p)).collect();
        let is = |p: &Program, names: &[&str]| names.iter().any(|n| n.eq_ignore_ascii_case(&p.name));
        let mut ended = None;
        self.0.retain(|id, b| {
            if by_id.get(id).is_some_and(|p| is(p, &TOOLS)) {
                return true;
            }
            let long = now.duration_since(b.since) >= SHORTEST;
            let fresh = b.compiled.is_some_and(|c| now.duration_since(c) < LATEST);
            match b.handle.as_ref().and_then(H::code) {
                Some(code) if long && fresh && code != STOPPED_BY_HAND => ended = Some(code == 0),
                _ => {}
            }
            false
        });
        for p in all.iter().filter(|p| is(p, &TOOLS)) {
            // cargo starts cargo, so only the outermost one counts.
            let parent = by_id.get(&p.parent);
            if !parent.is_some_and(|q| is(q, &TOOLS) || is(q, &EDITORS)) {
                self.0.entry(p.id).or_insert_with(|| Build {
                    since: now,
                    compiled: None,
                    handle: open(p.id),
                });
            }
        }
        for (id, b) in &mut self.0 {
            if by_id.get(id).is_some_and(|p| p.name.eq_ignore_ascii_case("ninja.exe")) {
                b.compiled = Some(now);
            }
        }
        for p in all.iter().filter(|p| is(p, &COMPILERS)) {
            let mut at = p.parent;
            for _ in 0..8 {
                if let Some(b) = self.0.get_mut(&at) {
                    b.compiled = Some(now);
                    break;
                }
                let Some(up) = by_id.get(&at) else { break };
                at = up.parent;
            }
        }
        ended
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    impl ExitCode for u32 {
        fn code(&self) -> Option<u32> {
            Some(*self)
        }
    }

    fn program(id: u32, parent: u32, name: &str) -> Program {
        Program { id, parent, name: name.into() }
    }

    /// Runs one build of `seconds` that ends with `code`.
    fn build(seconds: u64, code: u32) -> Option<bool> {
        let start = Instant::now();
        let at = |s| start + Duration::from_secs(s);
        let mut b = Builds::default();
        let all = [
            program(1, 0, "bash.exe"),
            program(2, 1, "cargo.exe"),
            program(3, 2, "cargo.exe"),
            program(4, 3, "rustc.exe"),
        ];
        assert_eq!(b.next(&all, at(0), |_| Some(code)), None);
        assert_eq!((b.0.len(), b.busy(at(1)), b.busy(at(20))), (1, true, false));
        b.next(&all[..1], at(seconds), |_| None)
    }

    #[test]
    fn a_build_ends_as_its_exit_code_says() {
        assert_eq!(build(30, 0), Some(true));
        assert_eq!(build(30, 101), Some(false));
        assert_eq!(build(30, STOPPED_BY_HAND), None);
        assert_eq!(build(3, 0), None, "too short to matter");
        assert_eq!(build(3000, 0), None, "a program that was closed much later");
    }

    #[test]
    fn editors_do_not_count() {
        let mut b = Builds::<u32>::default();
        let all =
            [program(1, 0, "rust-analyzer.exe"), program(2, 1, "cargo.exe"), program(3, 2, "rustc.exe")];
        b.next(&all, Instant::now(), |_| None);
        assert!(b.0.is_empty() && !b.busy(Instant::now()));
    }
}
