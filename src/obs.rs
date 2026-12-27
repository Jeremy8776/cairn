//! Asking OBS Studio to do something, through the WebSocket server that is part of it.
//!
//! The port and password are read from OBS's own settings each time and are kept nowhere else.
//! The handshake and framing are ported from `everest-max-linux` (MIT, see THIRD-PARTY.md). It is
//! enough for short messages to a program on this PC, not a general WebSocket client.

use crate::picture::base64;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::path::PathBuf;
use std::time::Duration;
use windows::Win32::Security::Cryptography::{BCRYPT_SHA256_ALG_HANDLE, BCryptHash};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Request {
    Record,
    PauseRecord,
    Stream,
    Scene,
    NextScene,
    PreviousScene,
    MuteSource,
    Replay,
    SaveReplay,
    VirtualCamera,
    StudioMode,
    Transition,
    Profile,
    Collection,
}

pub const REQUESTS: [(Request, &str, bool); 14] = [
    (Request::Record, "Start or stop recording", false),
    (Request::PauseRecord, "Pause or carry on recording", false),
    (Request::Stream, "Start or stop streaming", false),
    (Request::Scene, "Show a scene", true),
    (Request::NextScene, "Next scene", false),
    (Request::PreviousScene, "Previous scene", false),
    (Request::MuteSource, "Mute or unmute a source", true),
    (Request::Replay, "Start or stop the replay buffer", false),
    (Request::SaveReplay, "Save the replay", false),
    (Request::VirtualCamera, "Virtual camera on or off", false),
    (Request::StudioMode, "Studio mode on or off", false),
    (Request::Transition, "Studio mode: go live with the preview", false),
    (Request::Profile, "Switch to a profile", true),
    (Request::Collection, "Switch to a scene collection", true),
];

impl Request {
    /// Whether it needs the name of a scene, source, profile or collection.
    pub fn needs_name(self) -> bool {
        REQUESTS.iter().any(|r| r.0 == self && r.2)
    }
}

pub fn ask(request: Request, name: &str) -> Result<(), String> {
    let mut obs = Obs::connect()?;
    let toggle = |obs: &mut Obs, what: &str| obs.request(what, json!({})).map(drop);
    match request {
        Request::Record => toggle(&mut obs, "ToggleRecord"),
        Request::PauseRecord => toggle(&mut obs, "ToggleRecordPause"),
        Request::Stream => toggle(&mut obs, "ToggleStream"),
        Request::Replay => toggle(&mut obs, "ToggleReplayBuffer"),
        Request::SaveReplay => toggle(&mut obs, "SaveReplayBuffer"),
        Request::VirtualCamera => toggle(&mut obs, "ToggleVirtualCam"),
        Request::Transition => toggle(&mut obs, "TriggerStudioModeTransition"),
        Request::Scene => obs.show(name),
        Request::NextScene => obs.step(1),
        Request::PreviousScene => obs.step(-1),
        Request::MuteSource => obs.request("ToggleInputMute", json!({ "inputName": name })).map(drop),
        Request::Profile => obs.request("SetCurrentProfile", json!({ "profileName": name })).map(drop),
        Request::Collection => {
            let data = json!({ "sceneCollectionName": name });
            obs.request("SetCurrentSceneCollection", data).map(drop)
        }
        Request::StudioMode => {
            let on = obs.request("GetStudioModeEnabled", json!({}))?["studioModeEnabled"] == true;
            obs.request("SetStudioModeEnabled", json!({ "studioModeEnabled": !on })).map(drop)
        }
    }
}

/// OBS lists scenes from the bottom up, so the next one in its window is the one before in the list.
fn scene_after(reply: &Value, step: isize) -> Option<String> {
    let names: Vec<&str> =
        reply["scenes"].as_array()?.iter().rev().filter_map(|s| s["sceneName"].as_str()).collect();
    let now = reply["currentProgramSceneName"].as_str()?;
    let at = names.iter().position(|n| *n == now)? as isize;
    Some(names[(at + step).rem_euclid(names.len() as isize) as usize].to_string())
}

struct Obs(TcpStream);

fn failed(e: impl std::fmt::Display) -> String {
    format!("OBS did not answer: {e}")
}

impl Obs {
    fn connect() -> Result<Obs, String> {
        const OFF: &str = "Switch on the WebSocket server in OBS first (Tools, WebSocket Server Settings).";
        let text = std::fs::read_to_string(settings_path()).map_err(|_| OFF)?;
        let settings: Value = serde_json::from_str(&text).map_err(|_| OFF)?;
        if settings["server_enabled"] != true {
            return Err(OFF.into());
        }
        let port = settings["server_port"].as_u64().and_then(|p| u16::try_from(p).ok()).unwrap_or(4455);
        let to = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
        let s = TcpStream::connect_timeout(&to, Duration::from_secs(2)).map_err(|_| "OBS is not running.")?;
        s.set_read_timeout(Some(Duration::from_secs(4))).map_err(failed)?;
        let mut obs = Obs(s);
        obs.open(port)?;
        obs.sign_in(settings["server_password"].as_str().unwrap_or_default())?;
        Ok(obs)
    }

    fn open(&mut self, port: u16) -> Result<(), String> {
        write!(
            self.0,
            "GET / HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\
             Sec-WebSocket-Key: Q2Fpcm4gYXNrcyBPQlMhIQ==\r\nSec-WebSocket-Version: 13\r\n\
             Sec-WebSocket-Protocol: obswebsocket.json\r\n\r\n"
        )
        .map_err(failed)?;
        let mut head = Vec::new();
        while !head.ends_with(b"\r\n\r\n") {
            let mut b = [0u8; 1];
            self.0.read_exact(&mut b).map_err(failed)?;
            head.push(b[0]);
            if head.len() > 8192 {
                return Err(failed("too long an answer"));
            }
        }
        if head.starts_with(b"HTTP/1.1 101") { Ok(()) } else { Err(failed("it refused the connection")) }
    }

    fn sign_in(&mut self, password: &str) -> Result<(), String> {
        let hello = self.receive()?;
        let mut data = json!({ "rpcVersion": 1, "eventSubscriptions": 0 });
        let auth = &hello["d"]["authentication"];
        if let (Some(salt), Some(challenge)) = (auth["salt"].as_str(), auth["challenge"].as_str()) {
            data["authentication"] = proof(password, salt, challenge)?.into();
        }
        self.send(&json!({ "op": 1, "d": data }))?;
        match self.receive()?["op"].as_u64() {
            Some(2) => Ok(()),
            _ => Err("OBS did not accept the password in its settings.".into()),
        }
    }

    fn show(&mut self, scene: &str) -> Result<(), String> {
        self.request("SetCurrentProgramScene", json!({ "sceneName": scene })).map(drop)
    }

    fn step(&mut self, by: isize) -> Result<(), String> {
        let list = self.request("GetSceneList", json!({}))?;
        let next = scene_after(&list, by).ok_or("OBS has no scenes.")?;
        self.show(&next)
    }

    fn request(&mut self, what: &str, data: Value) -> Result<Value, String> {
        self.send(&json!({ "op": 6, "d": { "requestType": what, "requestId": "1", "requestData": data } }))?;
        loop {
            let mut r = self.receive()?;
            if r["op"] != 7 {
                continue;
            }
            let status = &r["d"]["requestStatus"];
            if status["result"] == true {
                return Ok(r["d"]["responseData"].take());
            }
            let why = status["comment"].as_str().unwrap_or("it is not possible right now");
            return Err(format!("OBS did not do that: {why}"));
        }
    }

    fn send(&mut self, v: &Value) -> Result<(), String> {
        self.0.write_all(&text_frame(v.to_string().as_bytes())).map_err(failed)
    }

    fn receive(&mut self) -> Result<Value, String> {
        loop {
            let mut head = [0u8; 2];
            self.0.read_exact(&mut head).map_err(failed)?;
            let len = match head[1] & 0x7F {
                126 => {
                    let mut b = [0u8; 2];
                    self.0.read_exact(&mut b).map_err(failed)?;
                    u16::from_be_bytes(b).into()
                }
                127 => {
                    let mut b = [0u8; 8];
                    self.0.read_exact(&mut b).map_err(failed)?;
                    u64::from_be_bytes(b)
                }
                n => n.into(),
            };
            if len > 4 << 20 {
                return Err(failed("too long an answer"));
            }
            let mut body = vec![0u8; len as usize];
            self.0.read_exact(&mut body).map_err(failed)?;
            match head[0] & 0x0F {
                1 => return serde_json::from_slice(&body).map_err(failed),
                8 => return Err("OBS closed the connection. Its password may have changed.".into()),
                _ => {}
            }
        }
    }
}

/// One text message, masked as the standard asks of the side that connects.
fn text_frame(data: &[u8]) -> Vec<u8> {
    let mask = [0x5A, 0x17, 0xC3, 0x8E];
    let mut f = vec![0x81];
    match u16::try_from(data.len()) {
        Ok(n) if n < 126 => f.push(0x80 | n as u8),
        n => {
            // Requests are far shorter than 64 KB: the longest thing in one is a name.
            f.push(0x80 | 126);
            f.extend(n.unwrap_or(u16::MAX).to_be_bytes());
        }
    }
    f.extend(mask);
    f.extend(data.iter().enumerate().map(|(i, b)| b ^ mask[i % 4]));
    f
}

fn settings_path() -> PathBuf {
    PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default())
        .join(r"obs-studio\plugin_config\obs-websocket\config.json")
}

fn sha256(data: &str) -> Result<[u8; 32], String> {
    let mut out = [0u8; 32];
    let status = unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, data.as_bytes(), &mut out) };
    status.ok().map(|()| out).map_err(|e| e.message())
}

/// Shows OBS that the password is known without sending it.
fn proof(password: &str, salt: &str, challenge: &str) -> Result<String, String> {
    let secret = base64(&sha256(&format!("{password}{salt}"))?);
    Ok(base64(&sha256(&format!("{secret}{challenge}"))?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashing_matches_the_standard_example() {
        assert_eq!(base64(&sha256("abc").unwrap()), "ungWv48Bz+pBQUDeXa4iI7ADYaOWF3qctBD/YfIAFa0=");
    }

    #[test]
    fn frames_are_masked_and_long_ones_carry_two_length_bytes() {
        let short = text_frame(b"hi");
        assert_eq!(&short, &[0x81, 0x82, 0x5A, 0x17, 0xC3, 0x8E, b'h' ^ 0x5A, b'i' ^ 0x17]);
        let long = text_frame(&[0; 300]);
        assert_eq!((&long[..4], long.len()), (&[0x81, 0xFE, 1, 44][..], 308));
    }

    #[test]
    fn scenes_step_in_the_order_of_the_obs_window_and_go_round() {
        let list = json!({ "currentProgramSceneName": "A",
            "scenes": [{ "sceneName": "C" }, { "sceneName": "B" }, { "sceneName": "A" }] });
        assert_eq!(scene_after(&list, 1).unwrap(), "B");
        assert_eq!(scene_after(&list, -1).unwrap(), "C");
        assert_eq!(scene_after(&json!({}), 1), None);
    }

    #[test]
    fn names_are_asked_for_only_where_they_matter() {
        assert!(Request::Scene.needs_name() && !Request::Record.needs_name());
    }
}
