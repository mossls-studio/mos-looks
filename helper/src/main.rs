#![recursion_limit = "256"]

// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 MOSSLS

//! effectcraft-helper-mos-looks: EffectCraft external effect helper providing
//! `mos_looks` (`mos.looks`) with a Magic Bullet Looks-style modular tool chain studio.

mod blur;
mod chain;
mod editor_app;
mod editor_ipc;
mod engine;
mod lang;
mod m3_ui;
mod manifest;
mod wheels_ui;

use serde::{Deserialize, Serialize};
use serde_json::json;
use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Instant;

const MAGIC: &str = "@ec-helper ";
const PROTOCOL_VERSION: u32 = 1;
const HELPER_VERSION: &str = "5.1.0";

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
struct ImageRef {
    offset: u64,
    width: u32,
    height: u32,
    #[serde(default)]
    origin: [f64; 2],
    #[serde(default = "one")]
    scale: f64,
}

fn one() -> f64 {
    1.0
}

#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
#[allow(dead_code)]
enum Req {
    Hello {
        version: u32,
        frames: String,
    },
    Describe,
    Load {
        path: String,
    },
    Padding {
        effect: String,
        instance: u64,
        time: f64,
        scale: f64,
        layer_size: [f64; 2],
        flat: Vec<f64>,
        #[serde(default)]
        texts: Vec<String>,
    },
    Render {
        effect: String,
        instance: u64,
        time: f64,
        frame: ImageRef,
        layer_size: [f64; 2],
        flat: Vec<f64>,
        #[serde(default)]
        texts: Vec<String>,
        #[serde(default)]
        frame_rate: f64,
        #[serde(default)]
        frame_range: Option<(f64, f64)>,
    },
    Image {
        image: Option<ImageRef>,
    },
    Params {
        #[serde(default)]
        values: Option<(Vec<f64>, Vec<String>)>,
    },
    Destroy {
        instance: u64,
    },
    UiDraw {
        effect: String,
        param_id: String,
        time: f64,
        size: [f32; 2],
        state: String,
        flat: Vec<f64>,
        #[serde(default)]
        texts: Vec<String>,
        #[serde(default)]
        histogram: Option<Vec<u32>>,
    },
    UiPixels {
        effect: String,
        param_id: String,
        time: f64,
        width: u32,
        height: u32,
        state: String,
        flat: Vec<f64>,
        #[serde(default)]
        texts: Vec<String>,
        #[serde(default)]
        histogram: Option<Vec<u32>>,
    },
    UiEvent {
        effect: String,
        param_id: String,
        time: f64,
        state: String,
        event: serde_json::Value,
        flat: Vec<f64>,
        #[serde(default)]
        texts: Vec<String>,
    },
    OpenEditor {
        session_id: String,
        ipc_addr: String,
        auth_token: String,
        exchange_path: String,
        effect: String,
        param_id: String,
        time: f64,
        title: String,
        state: String,
        flat: Vec<f64>,
        #[serde(default)]
        texts: Vec<String>,
        #[serde(default)]
        input: Option<ImageRef>,
        layer_size: [f64; 2],
        comp_size: [f64; 2],
        fps: f64,
    },
    Ping,
    Shutdown,
}

struct Host {
    out: Arc<Mutex<std::io::Stdout>>,
    frames: Option<File>,
    px_buf: Vec<f32>,
    ui_rgba: Vec<u8>,
    preview: Option<wheels_ui::PreviewFrame>,
    thumb_cache: wheels_ui::ThumbCache,
}

fn main() {
    if std::env::args().any(|a| a == "--mos-editor") {
        if let Err(e) = editor_app::run_from_stdin() {
            eprintln!("mos_looks editor error: {e}");
            std::process::exit(1);
        }
        return;
    }
    log_line(&format!("start: pid {}", std::process::id()));
    let mut host = Host {
        out: Arc::new(Mutex::new(std::io::stdout())),
        frames: None,
        px_buf: Vec::new(),
        ui_rgba: Vec::new(),
        preview: None,
        thumb_cache: wheels_ui::ThumbCache::default(),
    };

    let stdin = std::io::stdin();
    let mut reader = BufReader::new(stdin);
    let mut line = String::new();

    loop {
        line.clear();
        match reader.read_line(&mut line) {
            Ok(0) => break,
            Ok(_) => {}
            Err(e) => {
                log_line(&format!("stdin read error: {e}"));
                break;
            }
        }
        let t = line.trim();
        if t.is_empty() {
            continue;
        }
        let req: Req = match serde_json::from_str(t) {
            Ok(r) => r,
            Err(e) => {
                log_line(&format!("bad request: {e} in {t}"));
                continue;
            }
        };

        match req {
            Req::Hello { version, frames } => {
                if version != PROTOCOL_VERSION {
                    host.send(json!({
                        "op": "error",
                        "message": format!("this helper speaks protocol {PROTOCOL_VERSION}, not {version}")
                    }));
                    break;
                }
                match OpenOptions::new().read(true).write(true).open(&frames) {
                    Ok(f) => {
                        host.frames = Some(f);
                        log_line(&format!("hello: frames={frames}"));
                        host.send(json!({
                            "op": "hello",
                            "version": PROTOCOL_VERSION,
                            "name": lang::effect_name(),
                            "helper_version": HELPER_VERSION,
                            "loads": []
                        }));
                    }
                    Err(e) => {
                        host.send(json!({
                            "op": "error",
                            "message": format!("can't open the frame exchange file: {e}")
                        }));
                        break;
                    }
                }
            }
            Req::Describe => {
                let mut m = manifest::manifest();
                lang::localize_manifest(&mut m);
                host.send(json!({
                    "op": "effects",
                    "effects": [{
                        "manifest": m,
                        "padding": false,
                        "custom_ui": true,
                        "external_editor": true
                    }],
                    "errors": []
                }));
            }
            Req::Load { path } => {
                log_line(&format!("load (ignored): {path}"));
                host.send(json!({
                    "op": "effects",
                    "effects": [],
                    "errors": ["this helper does not load files"]
                }));
            }
            Req::Padding { flat, scale, .. } => {
                let px = manifest::padding_from_flat(&flat, scale);
                host.send(json!({"op": "padding", "pixels": px}));
            }
            Req::Render {
                effect,
                time,
                frame,
                layer_size,
                flat,
                texts,
                ..
            } => {
                if effect != manifest::EFFECT_ID {
                    host.send(json!({
                        "op": "error",
                        "message": format!("unknown effect `{effect}`")
                    }));
                    continue;
                }
                match host.render_frame(&frame, time, layer_size, &flat, &texts) {
                    Ok(()) => host.send(json!({"op": "done"})),
                    Err(e) => {
                        log_line(&format!("render error: {e}"));
                        host.send(json!({"op": "error", "message": e}));
                    }
                }
            }
            Req::UiDraw { size, state, histogram, .. } => {
                let ops = wheels_ui::draw(size, &state, histogram.as_deref(), host.preview.as_ref());
                host.send(json!({"op": "ui_draw", "ops": ops}));
            }
            Req::UiPixels { width, height, state, .. } => {
                let has_px = wheels_ui::render_pixels_into(
                    width,
                    height,
                    &state,
                    host.preview.as_ref(),
                    &mut host.thumb_cache,
                    &mut host.ui_rgba,
                );
                let rgba = if has_px { Some(b64_encode(&host.ui_rgba)) } else { None };
                host.send(json!({"op": "ui_pixels", "rgba": rgba}));
            }
            Req::UiEvent { param_id, state, event, .. } => {
                let resp = wheels_ui::handle_event(&param_id, &state, &event, host.preview.as_ref());
                host.send(json!({"op": "ui_event", "response": resp}));
            }
            Req::OpenEditor {
                session_id,
                ipc_addr,
                auth_token,
                exchange_path,
                effect,
                param_id,
                time,
                title,
                state,
                flat,
                texts,
                input,
                layer_size,
                comp_size,
                fps,
            } => {
                if effect != manifest::EFFECT_ID {
                    host.send(json!({
                        "op": "error",
                        "message": format!("unknown effect `{effect}`")
                    }));
                    continue;
                }
                let payload = editor_ipc::OpenEditorPayload {
                    session_id: session_id.clone(),
                    ipc_addr,
                    auth_token,
                    exchange_path,
                    effect,
                    param_id,
                    time,
                    title,
                    state,
                    flat,
                    texts,
                    input: input.map(|r| editor_ipc::ImageRef {
                        offset: r.offset,
                        width: r.width,
                        height: r.height,
                        origin: r.origin,
                        scale: r.scale,
                    }),
                    layer_size,
                    comp_size,
                    fps,
                };
                match spawn_editor_process(&payload) {
                    Ok(()) => host.send(json!({
                        "op": "editor_opened",
                        "session_id": session_id
                    })),
                    Err(e) => {
                        log_line(&format!("open_editor error: {e}"));
                        host.send(json!({"op": "error", "message": e}));
                    }
                }
            }
            Req::Image { .. } | Req::Params { .. } | Req::Destroy { .. } => {}
            Req::Ping => host.send(json!({"op": "pong"})),
            Req::Shutdown => break,
        }
    }
}

impl Host {
    fn send(&self, v: serde_json::Value) {
        if let Ok(mut out) = self.out.lock() {
            let _ = writeln!(out, "{MAGIC}{v}");
            let _ = out.flush();
        }
    }

    fn render_frame(
        &mut self,
        frame: &ImageRef,
        time: f64,
        layer_size: [f64; 2],
        flat: &[f64],
        texts: &[String],
    ) -> Result<(), String> {
        let started = Instant::now();
        let w = frame.width as usize;
        let h = frame.height as usize;
        self.read_image_into_buf(frame)?;
        wheels_ui::capture_preview(&self.px_buf, w, h, &mut self.preview);

        let state_str = texts.first().map(String::as_str).unwrap_or("");
        if flat.len() >= manifest::FLAT_LEN {
            // Legacy full-flat test compatibility
            let mut params = manifest::parse_params(flat, &[], frame.origin, layer_size, frame.scale);
            params.time = time;
            engine::render(&mut self.px_buf, w, h, &params)?;
        } else {
            let st = wheels_ui::parse_state(state_str);
            let sc = if frame.scale.is_finite() && frame.scale > 0.0 { frame.scale as f32 } else { 1.0 };
            let lw = if layer_size[0].is_finite() && layer_size[0] > 0.0 { layer_size[0] as f32 } else { w as f32 / sc };
            let lh = if layer_size[1].is_finite() && layer_size[1] > 0.0 { layer_size[1] as f32 } else { h as f32 / sc };
            let cx = frame.origin[0] as f32 + lw * sc * 0.5;
            let cy = frame.origin[1] as f32 + lh * sc * 0.5;
            chain::render_chain(
                &mut self.px_buf,
                w,
                h,
                &st.tools,
                (st.strength / 100.0).clamp(0.0, 1.0),
                time,
                sc,
                [lw, lh],
                [cx, cy],
            )?;
        }
        self.write_image_from_buf(frame)?;
        log_line(&format!("render {w}x{h} done in {} ms", started.elapsed().as_millis()));
        Ok(())
    }

    fn read_image_into_buf(&mut self, r: &ImageRef) -> Result<(), String> {
        let n = (r.width as usize)
            .checked_mul(r.height as usize)
            .and_then(|p| p.checked_mul(4))
            .ok_or_else(|| "frame dimensions overflow".to_owned())?;
        self.px_buf.resize(n, 0.0);
        let file = self.frames.as_mut().ok_or("no frame exchange file")?;
        file.seek(SeekFrom::Start(r.offset)).map_err(|e| e.to_string())?;
        #[cfg(target_endian = "little")]
        {
            let byte_slice = unsafe {
                std::slice::from_raw_parts_mut(self.px_buf.as_mut_ptr() as *mut u8, n * 4)
            };
            file.read_exact(byte_slice).map_err(|e| e.to_string())?;
        }
        #[cfg(not(target_endian = "little"))]
        {
            let mut tmp = vec![0u8; n * 4];
            file.read_exact(&mut tmp).map_err(|e| e.to_string())?;
            for (dst, chunk) in self.px_buf.iter_mut().zip(tmp.chunks_exact(4)) {
                *dst = f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
            }
        }
        Ok(())
    }

    fn write_image_from_buf(&mut self, r: &ImageRef) -> Result<(), String> {
        let n = (r.width as usize)
            .checked_mul(r.height as usize)
            .and_then(|p| p.checked_mul(4))
            .ok_or_else(|| "frame dimensions overflow".to_owned())?;
        let file = self.frames.as_mut().ok_or("no frame exchange file")?;
        file.seek(SeekFrom::Start(r.offset)).map_err(|e| e.to_string())?;
        #[cfg(target_endian = "little")]
        {
            let byte_slice = unsafe {
                std::slice::from_raw_parts(self.px_buf.as_ptr() as *const u8, n * 4)
            };
            file.write_all(byte_slice).map_err(|e| e.to_string())?;
        }
        #[cfg(not(target_endian = "little"))]
        {
            let mut tmp = vec![0u8; n * 4];
            for (dst, &v) in tmp.chunks_exact_mut(4).zip(self.px_buf[..n].iter()) {
                dst.copy_from_slice(&v.to_le_bytes());
            }
            file.write_all(&tmp).map_err(|e| e.to_string())?;
        }
        Ok(())
    }
}

fn spawn_editor_process(payload: &editor_ipc::OpenEditorPayload) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| format!("current_exe: {e}"))?;
    let mut line = serde_json::to_string(payload).map_err(|e| format!("serialize payload: {e}"))?;
    line.push('\n');
    let mut child = Command::new(exe)
        .arg("--mos-editor")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::inherit())
        .spawn()
        .map_err(|e| format!("spawn editor: {e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(line.as_bytes())
            .and_then(|_| stdin.flush())
            .map_err(|e| format!("write editor payload: {e}"))?;
    }
    let _ = std::thread::Builder::new()
        .name("mos-editor-reap".into())
        .spawn(move || {
            let _ = child.wait();
        });
    Ok(())
}

fn b64_encode(input: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = Vec::with_capacity(input.len().div_ceil(3) * 4);
    let mut chunks = input.chunks_exact(3);
    for c in &mut chunks {
        let n = ((c[0] as u32) << 16) | ((c[1] as u32) << 8) | (c[2] as u32);
        out.push(T[((n >> 18) & 63) as usize]);
        out.push(T[((n >> 12) & 63) as usize]);
        out.push(T[((n >> 6) & 63) as usize]);
        out.push(T[(n & 63) as usize]);
    }
    let rem = chunks.remainder();
    if rem.len() == 1 {
        let n = (rem[0] as u32) << 16;
        out.push(T[((n >> 18) & 63) as usize]);
        out.push(T[((n >> 12) & 63) as usize]);
        out.push(b'=');
        out.push(b'=');
    } else if rem.len() == 2 {
        let n = ((rem[0] as u32) << 16) | ((rem[1] as u32) << 8);
        out.push(T[((n >> 18) & 63) as usize]);
        out.push(T[((n >> 12) & 63) as usize]);
        out.push(T[((n >> 6) & 63) as usize]);
        out.push(b'=');
    }
    unsafe { String::from_utf8_unchecked(out) }
}

fn log_line(msg: &str) {
    if !debug_on() {
        return;
    }
    let path = std::env::temp_dir().join("effectcraft-mos-looks.log");
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "{msg}");
    }
}

fn debug_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::temp_dir().join("mos_looks_dump").exists())
}
