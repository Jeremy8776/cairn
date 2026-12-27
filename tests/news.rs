//! The status lights from end to end, with the real program sending and a stand-in for ComfyUI.
//! Quit Cairn first, because it would take the messages:
//!
//!     cargo test --test news -- --ignored

use cairn::config::Habits;
use cairn::live::{Bar, Signals};
use cairn::news::News;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

fn cairn(args: &[&str], input: &str) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_cairn")).args(args).stdin(Stdio::piped()).spawn().unwrap();
    c.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
    assert!(c.wait().unwrap().success());
}

fn until(news: &News, what: &str, is: impl Fn(&Signals) -> bool) {
    let start = Instant::now();
    let mut s = Signals::default();
    while start.elapsed() < Duration::from_secs(12) {
        news.signal(&mut s);
        if is(&s) {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("{what}: {s:?}");
}

#[test]
#[ignore = "Cairn must not be running"]
fn messages_and_renders_reach_the_lights() {
    let news = News::start(Habits { show_builds: false, ..Habits::default() });
    std::thread::sleep(Duration::from_millis(200));
    cairn(&["--status", "40"], "");
    until(&news, "a number", |s| s.bar == Some(Bar::Filled(0.4)));
    cairn(&["--status", "done"], "");
    until(&news, "the end", |s| matches!(s.bar, Some(Bar::Ended { good: true, .. })));
    cairn(&["--claude"], r#"{"session_id":"a","hook_event_name":"Stop","background_tasks":[]}"#);
    until(&news, "Claude waits", |s| s.claude.is_some());
    cairn(&["--claude"], r#"{"session_id":"a","hook_event_name":"UserPromptSubmit","prompt":"x"}"#);
    until(&news, "Claude works", |s| s.claude.is_none());

    let server = TcpListener::bind("127.0.0.1:8188").expect("ComfyUI is running");
    let start = Instant::now();
    std::thread::spawn(move || {
        for mut s in server.incoming().flatten() {
            let mut b = [0; 1024];
            let n = s.read(&mut b).unwrap_or(0);
            let past = String::from_utf8_lossy(&b[..n]).contains("completed");
            let over = start.elapsed() > Duration::from_secs(7);
            let jobs = match (past, over) {
                (false, false) => r#"{"id":"a","status":"in_progress"}"#,
                (true, true) => r#"{"id":"a","status":"failed"}"#,
                _ => "",
            };
            let _ =
                write!(s, "HTTP/1.0 200 OK\r\nContent-Type: application/json\r\n\r\n{{\"jobs\":[{jobs}]}}");
        }
    });
    until(&news, "a render", |s| s.bar == Some(Bar::Moving));
    until(&news, "a failed render", |s| matches!(s.bar, Some(Bar::Ended { good: false, .. })));
}
