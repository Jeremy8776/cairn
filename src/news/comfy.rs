//! How far ComfyUI is, asked from its own server on this PC.
//!
//! ComfyUI sends the steps of a render only to the page that started it. So the bar counts finished
//! jobs of the queue, and guesses the running one from how long the same workflow took before.

use super::{Busy, Shared, Source};
use serde_json::Value;
use std::collections::BTreeSet;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::time::{Duration, Instant};

/// ComfyUI's own port, the ones its desktop app uses, and the next if that is taken.
const PORTS: [u16; 4] = [8188, 8000, 8001, 8189];
const WORKING: Duration = Duration::from_secs(1);
const QUIET: Duration = Duration::from_secs(3);
/// How long to leave another program alone that answers on one of the ports.
const STRANGER: Duration = Duration::from_secs(300);

pub(super) fn watch(to: Shared) {
    let mut port = None;
    let mut strangers = [None::<Instant>; PORTS.len()];
    let mut round = Round::default();
    loop {
        std::thread::sleep(if round.seen.is_empty() { QUIET } else { WORKING });
        if !to.board().wants(Source::Comfy) {
            round = Round::default();
            to.board().show(Source::Comfy, None);
            continue;
        }
        port = port.or_else(|| find(&mut strangers));
        let Some(p) = port else { continue };
        let Ok(active) = jobs(p, "status=in_progress,pending") else {
            // Closed or busy loading. The bar goes, and nobody knows how it ended.
            port = None;
            round = Round::default();
            to.board().show(Source::Comfy, None);
            continue;
        };
        if active.is_empty() && round.seen.is_empty() {
            continue;
        }
        let past = if round.needs_past(&active) { jobs(p, PAST).unwrap_or_default() } else { Vec::new() };
        let now = Instant::now();
        match round.next(&active, &past, now) {
            Next::Busy(b) => to.board().show(Source::Comfy, Some(b)),
            Next::Ended(Some(good)) => to.board().end(Source::Comfy, good, now),
            Next::Ended(None) => to.board().show(Source::Comfy, None),
        }
    }
}

const PAST: &str = "status=completed,failed,cancelled&limit=200";

fn find(strangers: &mut [Option<Instant>; PORTS.len()]) -> Option<u16> {
    for (port, stranger) in PORTS.into_iter().zip(strangers) {
        if stranger.is_some_and(|t| t.elapsed() < STRANGER) {
            continue;
        }
        match jobs(port, "status=in_progress&limit=1") {
            Ok(_) => return Some(port),
            Err(Trouble::Stranger) => *stranger = Some(Instant::now()),
            Err(Trouble::Nobody) => {}
        }
    }
    None
}

enum Trouble {
    Nobody,
    /// Something answered, but not ComfyUI.
    Stranger,
}

fn jobs(port: u16, query: &str) -> Result<Vec<Value>, Trouble> {
    let to = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let mut s = TcpStream::connect_timeout(&to, Duration::from_millis(250)).map_err(|_| Trouble::Nobody)?;
    let mut reply = Vec::new();
    let mut ask = || {
        s.set_read_timeout(Some(Duration::from_secs(5)))?;
        // The old version of the protocol, so that the answer comes in one piece and then ends.
        let text = format!("GET /api/jobs?{query} HTTP/1.0\r\nHost: 127.0.0.1:{port}\r\n\r\n");
        s.write_all(text.as_bytes())?;
        (&s).take(8 << 20).read_to_end(&mut reply)
    };
    // No whole answer can also be ComfyUI while it starts, so it is asked again soon.
    ask().map_err(|_: std::io::Error| Trouble::Nobody)?;
    read(&reply).ok_or(Trouble::Stranger)
}

fn read(reply: &[u8]) -> Option<Vec<Value>> {
    let body = reply.windows(4).position(|w| w == b"\r\n\r\n")? + 4;
    if !reply.starts_with(b"HTTP/1.") || reply.get(9..12) != Some(b"200") {
        return None;
    }
    match serde_json::from_slice::<Value>(&reply[body..]).ok()?["jobs"].take() {
        Value::Array(jobs) => Some(jobs),
        _ => None,
    }
}

/// Everything from the first job until the queue is empty again.
#[derive(Default)]
struct Round {
    seen: BTreeSet<String>,
    /// The running job, since when, and how long it should take.
    running: Option<(String, Instant, Option<Duration>)>,
}

#[derive(Debug, PartialEq)]
enum Next {
    Busy(Busy),
    /// `None` if everything was cancelled.
    Ended(Option<bool>),
}

fn id(job: &Value) -> &str {
    job["id"].as_str().unwrap_or_default()
}

fn running(active: &[Value]) -> Option<&Value> {
    active.iter().find(|j| j["status"] == "in_progress")
}

impl Round {
    /// Finished jobs matter when another job starts and at the end.
    fn needs_past(&self, active: &[Value]) -> bool {
        let before = self.running.as_ref().map(|r| r.0.as_str());
        active.is_empty() || running(active).is_some_and(|j| Some(id(j)) != before)
    }

    fn next(&mut self, active: &[Value], past: &[Value], now: Instant) -> Next {
        if active.is_empty() {
            let ours: Vec<&Value> = past.iter().filter(|j| self.seen.contains(id(j))).collect();
            let any = |status: &str| ours.iter().any(|j| j["status"] == status);
            let good = if any("failed") { Some(false) } else { any("completed").then_some(true) };
            *self = Round::default();
            return Next::Ended(good);
        }
        self.seen.extend(active.iter().map(|j| id(j).to_string()));
        let all = self.seen.len() as f32;
        let done = (all - active.len() as f32) / all;
        let Some(job) = running(active) else { return Next::Busy(Busy::Known(done)) };
        if self.running.as_ref().is_none_or(|r| r.0 != id(job)) {
            self.running = Some((id(job).into(), now, expected(job, past)));
        }
        Next::Busy(match self.running.as_ref().and_then(|r| Some((r.1, r.2?))) {
            Some((since, expected)) => Busy::Guess { done, share: 1.0 / all, since, expected },
            None if all > 1.0 => Busy::Known(done),
            None => Busy::Unknown,
        })
    }
}

/// How long the newest finished job of the same workflow took. Jobs come newest first. Jobs that
/// name no workflow, which come from scripts, are taken to be alike.
fn expected(job: &Value, past: &[Value]) -> Option<Duration> {
    past.iter().filter(|p| p["status"] == "completed" && p["workflow_id"] == job["workflow_id"]).find_map(
        |p| {
            let took = p["execution_end_time"].as_u64()?.checked_sub(p["execution_start_time"].as_u64()?)?;
            // Less than that and everything came from ComfyUI's cache.
            (took > 500).then(|| Duration::from_millis(took))
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn job(id: &str, status: &str) -> Value {
        json!({ "id": id, "status": status, "workflow_id": "w",
            "execution_start_time": 1000, "execution_end_time": 21000 })
    }

    #[test]
    fn a_queue_fills_the_bar_and_ends_well() {
        let now = Instant::now();
        let mut r = Round::default();
        let active = [job("b", "pending"), job("a", "in_progress")];
        assert!(r.needs_past(&active));
        let expected = Duration::from_secs(20);
        let first = r.next(&active, &[job("z", "failed"), job("y", "completed")], now);
        assert_eq!(first, Next::Busy(Busy::Guess { done: 0.0, share: 0.5, since: now, expected }));
        assert!(!r.needs_past(&active));
        let later = r.next(&[job("b", "in_progress")], &[job("a", "completed")], now);
        assert_eq!(later, Next::Busy(Busy::Guess { done: 0.5, share: 0.5, since: now, expected }));
        let past = [job("b", "completed"), job("a", "completed"), job("z", "failed")];
        assert_eq!(r.next(&[], &past, now), Next::Ended(Some(true)), "an older failure does not count");
        assert!(r.seen.is_empty());
    }

    #[test]
    fn failures_and_cancelled_jobs_end_differently() {
        let end = |status: &str| {
            let mut r = Round::default();
            assert_eq!(r.next(&[job("a", "in_progress")], &[], Instant::now()), Next::Busy(Busy::Unknown));
            r.next(&[], &[job("a", status)], Instant::now())
        };
        assert_eq!(end("failed"), Next::Ended(Some(false)));
        assert_eq!(end("cancelled"), Next::Ended(None));
    }

    #[test]
    fn only_comfyui_is_taken_for_comfyui() {
        assert_eq!(read(b"HTTP/1.0 200 OK\r\nA: b\r\n\r\n{\"jobs\":[]}"), Some(vec![]));
        assert_eq!(read(b"HTTP/1.0 200 OK\r\n\r\n<html>"), None);
        assert_eq!(read(b"HTTP/1.0 404 Not Found\r\n\r\n{\"jobs\":[]}"), None);
        assert_eq!(read(b""), None);
    }
}
