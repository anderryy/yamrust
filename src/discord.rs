use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::sync::mpsc::{self, Sender};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::json;

pub const DEFAULT_DISCORD_APP_ID: &str = "1269826362399522849";

const OP_HANDSHAKE: u32 = 0;
const OP_FRAME: u32 = 1;
const OP_CLOSE: u32 = 2;

#[derive(Debug, Clone, PartialEq)]
pub struct DiscordPresence {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub cover_url: Option<String>,
    pub position_secs: f64,
    pub duration_secs: f64,
    pub is_playing: bool,
}

#[derive(Debug)]
enum DiscordCmd {
    Configure { enabled: bool, app_id: String },
    Update(Option<DiscordPresence>),
    Shutdown,
}

pub struct DiscordRpcClient {
    tx: Sender<DiscordCmd>,
}

impl DiscordRpcClient {
    pub fn spawn(initial_enabled: bool, initial_app_id: Option<&str>) -> Self {
        let (tx, rx) = mpsc::channel::<DiscordCmd>();
        let mut enabled = initial_enabled;
        let mut app_id = initial_app_id
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(DEFAULT_DISCORD_APP_ID)
            .to_string();

        let _ = std::thread::Builder::new()
            .name("yamrust-discord-rpc".into())
            .spawn(move || {
                let mut pipe: Option<File> = None;
                let mut last_connect_attempt: Option<Instant> = None;
                let mut latest: Option<DiscordPresence> = None;
                let mut nonce_seq: u64 = 1;

                while let Ok(cmd) = rx.recv() {
                    match cmd {
                        DiscordCmd::Shutdown => {
                            if let Some(mut f) = pipe.take() {
                                let _ = clear_activity(&mut f, &mut nonce_seq);
                                let _ = write_packet(&mut f, OP_CLOSE, &json!({}));
                            }
                            break;
                        }
                        DiscordCmd::Configure {
                            enabled: next_enabled,
                            app_id: next_app_id,
                        } => {
                            let app_changed = app_id != next_app_id;
                            enabled = next_enabled;
                            app_id = next_app_id;

                            if !enabled {
                                if let Some(mut f) = pipe.take() {
                                    let _ = clear_activity(&mut f, &mut nonce_seq);
                                    let _ = write_packet(&mut f, OP_CLOSE, &json!({}));
                                }
                                continue;
                            }

                            if app_changed {
                                pipe = None;
                            }
                            last_connect_attempt = None;
                            apply_presence(
                                &mut pipe,
                                &mut last_connect_attempt,
                                &app_id,
                                latest.as_ref(),
                                &mut nonce_seq,
                            );
                        }
                        DiscordCmd::Update(presence) => {
                            latest = presence;
                            if !enabled {
                                continue;
                            }
                            apply_presence(
                                &mut pipe,
                                &mut last_connect_attempt,
                                &app_id,
                                latest.as_ref(),
                                &mut nonce_seq,
                            );
                        }
                    }
                }
            });

        Self { tx }
    }

    pub fn set_enabled(&self, enabled: bool, app_id: Option<&str>) {
        let id = app_id
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(DEFAULT_DISCORD_APP_ID)
            .to_string();
        let _ = self.tx.send(DiscordCmd::Configure {
            enabled,
            app_id: id,
        });
    }

    pub fn set_presence(&self, presence: Option<DiscordPresence>) {
        let _ = self.tx.send(DiscordCmd::Update(presence));
    }
}

impl Drop for DiscordRpcClient {
    fn drop(&mut self) {
        let _ = self.tx.send(DiscordCmd::Shutdown);
    }
}

fn apply_presence(
    pipe: &mut Option<File>,
    last_attempt: &mut Option<Instant>,
    app_id: &str,
    presence: Option<&DiscordPresence>,
    nonce_seq: &mut u64,
) {
    if pipe.is_none() {
        let retry_ready = last_attempt
            .map(|t| t.elapsed() >= Duration::from_secs(12))
            .unwrap_or(true);
        if !retry_ready {
            return;
        }
        *last_attempt = Some(Instant::now());
        *pipe = connect_discord_pipe(app_id);
    }

    let Some(file) = pipe.as_mut() else {
        return;
    };

    let res = match presence {
        Some(p) if p.is_playing => send_playing_activity(file, p, nonce_seq),
        _ => clear_activity(file, nonce_seq),
    };

    if res.is_err() {
        *pipe = None;
    }
}

fn connect_discord_pipe(app_id: &str) -> Option<File> {
    for idx in 0..10 {
        let path = format!(r"\\.\pipe\discord-ipc-{idx}");
        let Ok(mut file) = OpenOptions::new().read(true).write(true).open(&path) else {
            continue;
        };
        let handshake = json!({
            "v": 1,
            "client_id": app_id
        });
        if write_packet(&mut file, OP_HANDSHAKE, &handshake).is_ok()
            && read_packet(&mut file).is_ok()
        {
            return Some(file);
        }
    }
    None
}

fn clear_activity(file: &mut File, nonce_seq: &mut u64) -> std::io::Result<()> {
    *nonce_seq += 1;
    let payload = json!({
        "cmd": "SET_ACTIVITY",
        "args": {
            "pid": std::process::id(),
            "activity": serde_json::Value::Null
        },
        "nonce": format!("yamrust-{}", *nonce_seq)
    });
    write_packet(file, OP_FRAME, &payload)?;
    let _ = read_packet(file)?;
    Ok(())
}

fn send_playing_activity(
    file: &mut File,
    p: &DiscordPresence,
    nonce_seq: &mut u64,
) -> std::io::Result<()> {
    *nonce_seq += 1;

    let now_unix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs_f64();
    let start_ts = (now_unix - p.position_secs.max(0.0)).round().max(0.0) as u64;
    let remaining = (p.duration_secs - p.position_secs).max(0.0);

    let details = clamp_rpc_str(&p.title, 128);
    let state = clamp_rpc_str(&p.artist, 128);
    let large_text = if p.album.trim().is_empty() {
        "YamRust".to_string()
    } else {
        clamp_rpc_str(&p.album, 128)
    };

    let mut assets = json!({
        "large_text": large_text
    });
    if let Some(url) = p.cover_url.as_deref().filter(|s| !s.trim().is_empty()) {
        if let Some(obj) = assets.as_object_mut() {
            obj.insert("large_image".to_string(), json!(url));
        }
    }

    let mut activity = json!({
        "type": 2,
        "details": details,
        "state": state,
        "assets": assets,
        "instance": false
    });

    if p.duration_secs > 1.0 && remaining > 0.0 {
        let end_ts = (now_unix + remaining).round().max(start_ts as f64) as u64;
        if let Some(obj) = activity.as_object_mut() {
            obj.insert(
                "timestamps".to_string(),
                json!({
                    "start": start_ts,
                    "end": end_ts
                }),
            );
        }
    } else if let Some(obj) = activity.as_object_mut() {
        obj.insert("timestamps".to_string(), json!({ "start": start_ts }));
    }

    let payload = json!({
        "cmd": "SET_ACTIVITY",
        "args": {
            "pid": std::process::id(),
            "activity": activity
        },
        "nonce": format!("yamrust-{}", *nonce_seq)
    });
    write_packet(file, OP_FRAME, &payload)?;
    let _ = read_packet(file)?;
    Ok(())
}

fn clamp_rpc_str(input: &str, max_chars: usize) -> String {
    let trimmed = input.trim();
    let mut out: String = trimmed.chars().take(max_chars).collect();
    if out.chars().count() < 2 {
        out.push_str("  ");
    }
    out
}

fn write_packet(file: &mut File, opcode: u32, payload: &serde_json::Value) -> std::io::Result<()> {
    let bytes = serde_json::to_vec(payload)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    let len = bytes.len() as u32;
    let mut buf = Vec::with_capacity(8 + bytes.len());
    buf.extend_from_slice(&opcode.to_le_bytes());
    buf.extend_from_slice(&len.to_le_bytes());
    buf.extend_from_slice(&bytes);
    file.write_all(&buf)?;
    file.flush()
}

fn read_packet(file: &mut File) -> std::io::Result<(u32, Vec<u8>)> {
    let mut header = [0u8; 8];
    file.read_exact(&mut header)?;
    let opcode = u32::from_le_bytes([header[0], header[1], header[2], header[3]]);
    let len = u32::from_le_bytes([header[4], header[5], header[6], header[7]]) as usize;
    if len > 1024 * 1024 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "discord ipc frame too large",
        ));
    }
    let mut body = vec![0u8; len];
    if len > 0 {
        file.read_exact(&mut body)?;
    }
    Ok((opcode, body))
}
