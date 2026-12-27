//! Whether Claude Code is waiting for its user.
//!
//! Claude Code can run a program when something happens in a session (its "hooks"). Switched on, it
//! runs `cairn.exe --claude`, which passes on the session's number and what happened, and nothing
//! else: no prompts, answers or file names.

use super::pipe::Note;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub const FLAG: &str = "--claude";
/// What to listen to, and which kinds of it. A tool that has run means a question was answered.
const EVENTS: [(&str, Option<&str>); 5] = [
    ("Notification", Some("permission_prompt|elicitation_dialog|elicitation_url_dialog|agent_needs_input")),
    ("Stop", None),
    ("UserPromptSubmit", None),
    ("PostToolUse", None),
    ("SessionEnd", None),
];

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum News {
    /// It cannot go on without an answer.
    Asking,
    Finished,
    /// The user wrote something.
    Prompt,
    Working,
    Gone,
}

/// Reads what Claude Code says about an event.
pub fn note(from: impl Read) -> Option<Note> {
    // A tool's whole output can be in it.
    let v: Value = serde_json::from_reader(from.take(32 << 20)).ok()?;
    let news = match v["hook_event_name"].as_str()? {
        "Notification" => News::Asking,
        // With work still going on in the background it carries on by itself.
        "Stop" if v["background_tasks"].as_array().is_some_and(|t| !t.is_empty()) => News::Working,
        "Stop" => News::Finished,
        "UserPromptSubmit" => News::Prompt,
        "PostToolUse" => News::Working,
        "SessionEnd" => News::Gone,
        _ => return None,
    };
    Some(Note::Claude { session: v["session_id"].as_str()?.chars().take(100).collect(), news })
}

/// The sessions that wait. `true` for the ones that cannot go on.
#[derive(Default)]
pub struct Waiting(HashMap<String, (bool, Instant)>);

impl Waiting {
    pub fn take(&mut self, session: String, news: News, now: Instant) {
        match news {
            News::Asking => drop(self.0.insert(session, (true, now))),
            News::Finished => drop(self.0.insert(session, (false, now))),
            News::Working | News::Gone => drop(self.0.remove(&session)),
            News::Prompt => {
                // Whoever writes to one session has seen that the others are finished.
                self.0.retain(|s, (asking, _)| *asking && *s != session);
            }
        }
    }

    /// Whether one of them needs an answer, or `None` when nothing waits. It gives up after a while, so
    /// that a session nobody returns to does not call all day.
    pub fn asking(&mut self, now: Instant) -> Option<bool> {
        self.0.retain(|_, (asking, since)| {
            now.duration_since(*since) < Duration::from_secs(if *asking { 3600 } else { 600 })
        });
        (!self.0.is_empty()).then(|| self.0.values().any(|(asking, _)| *asking))
    }

    /// How bright the key is, or `None` when nothing waits.
    pub fn pulse(&mut self, now: Instant) -> Option<f32> {
        let asking = self.asking(now)?;
        let first = self.0.values().map(|(_, since)| *since).min()?;
        Some(glow(now.duration_since(first).as_secs_f32(), asking))
    }
}

/// Quick for a question, slow for a finished answer.
pub fn glow(seconds: f32, asking: bool) -> f32 {
    let turns = seconds / if asking { 0.9 } else { 3.0 };
    0.55 - 0.45 * (turns * std::f32::consts::TAU).cos()
}

// ---- Claude Code's settings -----------------------------------------------------------------------

fn settings_path() -> PathBuf {
    let home = || PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default()).join(".claude");
    std::env::var_os("CLAUDE_CONFIG_DIR").map_or_else(home, PathBuf::from).join("settings.json")
}

fn own_program() -> String {
    std::env::current_exe().unwrap_or_default().display().to_string()
}

pub fn installed() -> bool {
    settings_path().parent().is_some_and(Path::is_dir)
}

/// True only if Claude Code runs this copy of the program for every event.
pub fn listening() -> bool {
    let read = || serde_json::from_str::<Value>(&std::fs::read_to_string(settings_path()).ok()?).ok();
    read().is_some_and(|v| is_listening(&v, &own_program()))
}

/// Adds Cairn to Claude Code's settings or takes it out, and leaves everything else as it is.
pub fn listen(on: bool) -> Result<(), String> {
    change(&settings_path(), &own_program(), on)
}

fn change(path: &Path, program: &str, on: bool) -> Result<(), String> {
    let failed = |e: String| format!("Claude Code's settings were not changed. {}: {e}", path.display());
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(failed(e.to_string())),
    };
    let mut v: Value = if text.trim().is_empty() {
        json!({})
    } else {
        serde_json::from_str(&text).map_err(|e| failed(e.to_string()))?
    };
    rewrite(&mut v, on.then_some(program)).map_err(failed)?;
    let mut new = serde_json::to_string_pretty(&v).map_err(|e| failed(e.to_string()))? + "\n";
    if text.contains("\r\n") {
        new = new.replace('\n', "\r\n");
    }
    // The file as it was before the first change stays beside it.
    let kept = path.with_extension("before-cairn.json");
    if !text.is_empty() && !kept.exists() {
        std::fs::write(&kept, &text).map_err(|e| failed(e.to_string()))?;
    }
    let temp = path.with_extension("json.cairn-new");
    let written = std::fs::write(&temp, new).and_then(|()| std::fs::rename(&temp, path));
    written.map_err(|e| failed(e.to_string()))
}

fn is_own(hook: &Value) -> bool {
    hook["args"] == json!([FLAG])
}

fn is_listening(v: &Value, program: &str) -> bool {
    EVENTS.iter().all(|(event, _)| {
        let groups = v["hooks"][event].as_array();
        let mut hooks = groups.into_iter().flatten().filter_map(|g| g["hooks"].as_array()).flatten();
        hooks.any(|h| is_own(h) && h["command"] == program)
    })
}

/// Takes Cairn's own hooks out, and puts them in for `program` if there is one.
fn rewrite(v: &mut Value, program: Option<&str>) -> Result<(), String> {
    const ODD: &str = "It is not laid out as expected.";
    let all = v.as_object_mut().ok_or(ODD)?;
    let hooks = all.entry("hooks").or_insert_with(|| json!({})).as_object_mut().ok_or(ODD)?;
    for (event, matcher) in EVENTS {
        let groups = hooks.entry(event).or_insert_with(|| json!([])).as_array_mut().ok_or(ODD)?;
        groups.retain_mut(|g| {
            let Some(list) = g["hooks"].as_array_mut() else { return true };
            let before = list.len();
            list.retain(|h| !is_own(h));
            // A group goes only if it held nothing but Cairn.
            list.len() == before || !list.is_empty()
        });
        if let Some(p) = program {
            // Run without a shell, and without Claude Code waiting for it.
            let hook =
                json!({ "type": "command", "command": p, "args": [FLAG], "async": true, "timeout": 5 });
            let mut group = json!({ "hooks": [hook] });
            if let Some(m) = matcher {
                group["matcher"] = m.into();
            }
            groups.push(group);
        }
        if groups.is_empty() {
            hooks.shift_remove(event);
        }
    }
    if hooks.is_empty() {
        all.shift_remove("hooks");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn news(text: &str) -> Option<News> {
        match note(text.as_bytes())? {
            Note::Claude { news, .. } => Some(news),
            _ => None,
        }
    }

    #[test]
    fn events_are_understood_and_carry_nothing_private() {
        let stop = r#"{"session_id":"s","hook_event_name":"Stop","last_assistant_message":"secret"}"#;
        let n = note(stop.as_bytes()).unwrap();
        assert!(!serde_json::to_string(&n).unwrap().contains("secret"));
        assert_eq!(news(stop), Some(News::Finished));
        let busy = r#"{"session_id":"s","hook_event_name":"Stop","background_tasks":[{"type":"shell"}]}"#;
        assert_eq!(news(busy), Some(News::Working));
        assert_eq!(news(r#"{"session_id":"s","hook_event_name":"PreCompact"}"#), None);
        assert_eq!(news("not json"), None);
    }

    #[test]
    fn sessions_wait_until_they_are_answered_or_forgotten() {
        let now = Instant::now();
        let mut w = Waiting::default();
        w.take("a".into(), News::Finished, now);
        w.take("b".into(), News::Asking, now);
        w.take("c".into(), News::Prompt, now);
        assert_eq!(w.0.len(), 1, "a was seen, b still asks");
        assert!(w.pulse(now + Duration::from_secs(900)).is_some());
        w.take("b".into(), News::Working, now);
        assert_eq!(w.pulse(now), None);
        assert_eq!(w.asking(now), None);
        w.take("a".into(), News::Finished, now);
        assert_eq!(w.asking(now), Some(false));
        w.take("b".into(), News::Asking, now);
        assert_eq!(w.asking(now), Some(true));
        w.take("b".into(), News::Working, now);
        assert_eq!(w.pulse(now + Duration::from_secs(601)), None);
    }

    #[test]
    fn hooks_go_in_and_come_out_without_a_trace() {
        let text = r#"{"zebra":1,"hooks":{"UserPromptSubmit":[{"hooks":[{"type":"command","command":"x"}]}]},"alpha":2}"#;
        let old: Value = serde_json::from_str(text).unwrap();
        let mut v = old.clone();
        rewrite(&mut v, Some("cairn.exe")).unwrap();
        rewrite(&mut v, Some("new.exe")).unwrap();
        assert!(is_listening(&v, "new.exe") && !is_listening(&v, "cairn.exe"));
        assert_eq!(v["hooks"]["UserPromptSubmit"].as_array().unwrap().len(), 2, "never twice");
        rewrite(&mut v, None).unwrap();
        assert_eq!(v.to_string(), text, "in the same order too");
        let mut empty = json!({});
        rewrite(&mut empty, Some("a")).unwrap();
        rewrite(&mut empty, None).unwrap();
        assert_eq!(empty, json!({}));
        assert!(rewrite(&mut json!({ "hooks": [] }), Some("a")).is_err());
    }

    #[test]
    fn the_file_is_kept_once_and_a_broken_one_is_left_alone() {
        let dir = std::env::temp_dir().join(format!("cairn-claude-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.json");
        std::fs::write(&path, "{\r\n  \"a\": 1\r\n}\r\n").unwrap();
        change(&path, "cairn.exe", true).unwrap();
        change(&path, "cairn.exe", false).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{\r\n  \"a\": 1\r\n}\r\n");
        assert!(dir.join("settings.before-cairn.json").exists());
        std::fs::write(&path, "{ // note\n}").unwrap();
        assert!(change(&path, "cairn.exe", true).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{ // note\n}");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
