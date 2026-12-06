//! The player's Discord status while the title runs ("Playing sixmoon",
//! the version and mode, the time played and a button to the sixmoon
//! server), asked for by srmoon on 2026-12-05 so friends see the project.
//!
//! It is Discord's local IPC: the Discord app on this PC listens on the
//! named pipe `\\.\pipe\discord-ipc-N` (N 0 to 9), and a client sends a
//! handshake with the application's id, then `SET_ACTIVITY` for its own
//! process. Each message is an op code and a length, both little-endian
//! `u32`, then that many bytes of JSON. No account, token or network call
//! of ours: Discord shows what its own app is told, and drops it when the
//! pipe closes, so the status goes away with the game. The application
//! (its name and the `logo` picture) lives in Discord's developer portal.
//!
//! Without Discord running nothing happens: the thread looks for the pipe
//! again every 20 seconds, so a Discord opened after the game still gets
//! it, and one that closes and opens again too. `SIXMOON_DISCORD=0` (the
//! launcher's "Discord status") leaves Discord alone. The thread only
//! sleeps or waits on the pipe, so it costs the game nothing.

use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The sixmoon application in Discord's developer portal (public, not a secret).
const APPLICATION: &str = "1578968398925398190";
const INVITE: &str = "https://discord.gg/bxB7v6ghkU";
const RETRY: Duration = Duration::from_secs(20);
/// A reply bigger than this is not Discord's: drop the pipe.
const MAX_REPLY: u32 = 1 << 20;

const HANDSHAKE: u32 = 0;
const FRAME: u32 = 1;

/// Starts the status thread, unless `SIXMOON_DISCORD=0`.
pub fn start() {
    if std::env::var("SIXMOON_DISCORD").is_ok_and(|v| v.trim() == "0") {
        println!("discord        status off (SIXMOON_DISCORD=0)");
        return;
    }
    let mode = std::env::var("SIXMOON_PRESET").unwrap_or_default();
    let started = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let activity = activity(std::process::id(), env!("CARGO_PKG_VERSION"), mode_name(&mode), started);
    let spawned = std::thread::Builder::new().name("sixmoon-discord".into()).spawn(move || {
        loop {
            if let Some(pipe) = open() {
                // Err: Discord closed, or answered with something else; look again.
                let _ = serve(pipe, &activity);
            }
            std::thread::sleep(RETRY);
        }
    });
    if spawned.is_err() {
        println!("discord        no thread for the status");
    }
}

/// The first pipe of Discord's that opens.
fn open() -> Option<File> {
    (0..10).find_map(|n| OpenOptions::new().read(true).write(true).open(format!(r"\\.\pipe\discord-ipc-{n}")).ok())
}

/// Handshake, status, then wait on the pipe until Discord goes away.
fn serve(mut pipe: File, activity: &str) -> std::io::Result<()> {
    let hello = format!(r#"{{"v":1,"client_id":"{APPLICATION}"}}"#);
    pipe.write_all(&frame(HANDSHAKE, &hello))?;
    read_frame(&mut pipe)?;
    pipe.write_all(&frame(FRAME, activity))?;
    loop {
        read_frame(&mut pipe)?;
    }
}

fn read_frame(pipe: &mut File) -> std::io::Result<(u32, Vec<u8>)> {
    let mut head = [0u8; 8];
    pipe.read_exact(&mut head)?;
    let op = u32::from_le_bytes([head[0], head[1], head[2], head[3]]);
    let len = u32::from_le_bytes([head[4], head[5], head[6], head[7]]);
    if len > MAX_REPLY {
        return Err(std::io::Error::other("reply too big"));
    }
    let mut body = vec![0u8; len as usize];
    pipe.read_exact(&mut body)?;
    Ok((op, body))
}

fn frame(op: u32, json: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(8 + json.len());
    out.extend_from_slice(&op.to_le_bytes());
    out.extend_from_slice(&(json.len() as u32).to_le_bytes());
    out.extend_from_slice(json.as_bytes());
    out
}

/// The launcher's mode (`SIXMOON_PRESET`) as the status shows it.
fn mode_name(preset: &str) -> &'static str {
    match preset {
        "quality" => "Quality mode",
        "balanced" => "Balanced mode",
        "performance" => "Performance mode",
        "max" => "Max performance mode",
        "portwatch" => "Portwatch test",
        _ => "Custom settings",
    }
}

/// The `SET_ACTIVITY` command for process `pid`, started at `started` (Unix seconds).
fn activity(pid: u32, version: &str, mode: &str, started: u64) -> String {
    format!(
        concat!(
            r#"{{"cmd":"SET_ACTIVITY","nonce":"1","args":{{"pid":{},"activity":{{"#,
            r#""details":"sixmoon {}","state":"{}","timestamps":{{"start":{}}},"#,
            r#""assets":{{"large_image":"logo","large_text":"sixmoon {}"}},"#,
            r#""buttons":[{{"label":"Join the sixmoon Discord","url":"{}"}}]}}}}}}"#,
        ),
        pid,
        escape(version),
        escape(mode),
        started,
        escape(version),
        INVITE,
    )
}

fn escape(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).collect::<String>().replace('\\', "\\\\").replace('"', "\\\"")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_is_op_length_then_json() {
        let f = frame(1, "{}");
        assert_eq!(f, [1, 0, 0, 0, 2, 0, 0, 0, b'{', b'}']);
    }

    #[test]
    fn the_status_names_the_version_mode_and_server() {
        let a = activity(42, "1.3.4", mode_name("balanced"), 1_700_000_000);
        assert!(a.contains(r#""pid":42"#));
        assert!(a.contains(r#""details":"sixmoon 1.3.4""#));
        assert!(a.contains(r#""state":"Balanced mode""#));
        assert!(a.contains(r#""start":1700000000"#));
        assert!(a.contains(INVITE));
        // Braces balance, so Discord gets one JSON object.
        let open = a.matches('{').count();
        assert_eq!(open, a.matches('}').count());
        assert!(a.starts_with('{') && a.ends_with('}'));
    }

    #[test]
    fn an_unknown_mode_is_custom() {
        assert_eq!(mode_name(""), "Custom settings");
        assert_eq!(mode_name("whatever"), "Custom settings");
    }

    #[test]
    fn quotes_cannot_break_the_json() {
        assert_eq!(escape(r#"a"b\c"#), r#"a\"b\\c"#);
    }
}
