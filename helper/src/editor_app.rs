// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 MOSSLS

//! Standalone native GPU External Editor window for `mos_looks` v5.1.0 (`--mos-editor`).
//!
//! Features:
//! - Minimal MOSSLS logo-only top bar with vector icon buttons & tooltips
//! - Collapsible + smoothly animated & resizable side drawers, scopes, and bottom toolchain
//! - Borderless folder-style preset browser with persistent thumbnail cache & live hover preview
//! - 3-in-1 GPU-textured scopes: Luma Waveform, RGB Parade, Circular Rec.709 Vectorscope
//! - Symbolic live-reactive visual glyphs for all 14 tools in both Tools Library & Toolchain
//! - Drag-to-reorder toolchain cards (zero arrows) with crisp vector Eye/Delete icons
//! - Free X+Y Fritsch-Carlson monotone cubic spline FilmCurve with exact engine parity

use crate::chain::{self, ToolInstance, ToolKind, PRESET_GROUP_NAMES, TOOL_STAGE_NAMES};
use crate::editor_ipc::{
    read_exchange_frame, ClientEvent, EditorSessionClient, EditorToHost, HostToEditor, LoadedFrame,
    OpenEditorPayload, UiParamUpdate,
};
use crate::engine::{self, LookPreset, Params};
use crate::m3_ui::{
    self, BtnKind, M3Icon, MOSSLS, SpringSpec, cover_uv, draw_m3_clean_polygon_loader,
    draw_m3_icon, draw_mossls_logo_badge, font_medium, m3_button, m3_compact_slider,
    m3_expressive_slider, m3_resize_handle_h, m3_resize_handle_v, m3_sliding_tabs,
    m3_transition_alpha_slide, m3_vector_icon_button, segmented_card_corners, spring,
};
use crate::wheels_ui::{self, StudioState};
use egui::{
    Align, Align2, Color32, ColorImage, CornerRadius, FontFamily, FontId, Frame, Id, Margin, Pos2,
    Rect, RichText, ScrollArea, Sense, Shape, Stroke, StrokeKind, TextureHandle, TextureOptions,
    Vec2, pos2, vec2,
};
use std::collections::HashMap;
use std::f32::consts::{PI, TAU};
use std::io::BufRead;
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant};

const RING_SPAN: f32 = 2.356_194_5;
const PREVIEW_THROTTLE: Duration = Duration::from_millis(90);

pub fn run_from_stdin() -> Result<(), String> {
    let mut line = String::new();
    std::io::stdin()
        .lock()
        .read_line(&mut line)
        .map_err(|e| format!("read editor payload: {e}"))?;
    let payload: OpenEditorPayload =
        serde_json::from_str(line.trim()).map_err(|e| format!("parse editor payload: {e}"))?;

    let title = if payload.title.trim().is_empty() {
        "mos_looks — MOSSLS Looks".to_string()
    } else {
        payload.title.clone()
    };

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(title)
            .with_inner_size([1360.0, 820.0])
            .with_min_inner_size([920.0, 560.0]),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };

    eframe::run_native(
        "mos_looks_studio",
        options,
        Box::new(move |cc| {
            m3_ui::install_m3_typography(&cc.egui_ctx);
            m3_ui::install_m3_theme(&cc.egui_ctx);
            let app = LooksEditorApp::new(payload, cc.egui_ctx.clone())?;
            Ok(Box::new(app))
        }),
    )
    .map_err(|e| format!("eframe failed: {e}"))
}

// --- Background Workers (frame decode, main render+scopes, preset folder thumbs) ---

struct FrameLoadJob {
    exchange_path: String,
    image_ref: crate::editor_ipc::ImageRef,
    layer_size: [f64; 2],
    time: f64,
    gen: u64,
}

struct FrameLoadOutput {
    frame: Arc<LoadedFrame>,
    orig_image: ColorImage,
    time: f64,
}

struct FrameLoader {
    slot: Arc<(Mutex<(Option<FrameLoadJob>, bool)>, Condvar)>,
    rx: Receiver<FrameLoadOutput>,
}

impl FrameLoader {
    fn start(ctx: egui::Context) -> Self {
        let slot = Arc::new((Mutex::new((None::<FrameLoadJob>, false)), Condvar::new()));
        let (tx, rx) = mpsc::channel();
        let bg = Arc::clone(&slot);
        let _ = thread::Builder::new().name("looks-frame-ld".into()).spawn(move || loop {
            let job = {
                let (lock, cv) = &*bg;
                let mut g = lock.lock().unwrap_or_else(|e| e.into_inner());
                while g.0.is_none() && !g.1 {
                    g = cv.wait(g).unwrap_or_else(|e| e.into_inner());
                }
                if g.1 { return; }
                g.0.take()
            };
            let Some(job) = job else { continue };
            if let Ok(rgba) = read_exchange_frame(&job.exchange_path, &job.image_ref) {
                let frame = Arc::new(LoadedFrame {
                    width: job.image_ref.width as usize,
                    height: job.image_ref.height as usize,
                    origin: job.image_ref.origin,
                    scale: job.image_ref.scale,
                    layer_size: job.layer_size,
                    rgba,
                    gen: job.gen,
                    is_synthetic: false,
                });
                let (w, h, buf) = downsample_rgba_f32(&frame, 1600);
                let orig_image = f32_premul_to_color_image(&buf, w, h);
                if tx.send(FrameLoadOutput { frame, orig_image, time: job.time }).is_err() {
                    return;
                }
                ctx.request_repaint();
            }
        });
        Self { slot, rx }
    }
    fn submit(&self, job: FrameLoadJob) {
        let (lock, cv) = &*self.slot;
        let mut g = lock.lock().unwrap_or_else(|e| e.into_inner());
        if !g.1 { g.0 = Some(job); cv.notify_one(); }
    }
}

impl Drop for FrameLoader {
    fn drop(&mut self) {
        let (lock, cv) = &*self.slot;
        let mut g = lock.lock().unwrap_or_else(|e| e.into_inner());
        g.0 = None; g.1 = true; cv.notify_all();
    }
}

struct RenderJob {
    frame: Arc<LoadedFrame>,
    tools: Vec<ToolInstance>,
    strength: f32,
    time: f64,
    max_edge: usize,
    compute_scopes: bool,
    gen: u64,
}

struct RenderOutput {
    gen: u64,
    frame_gen: u64,
    image: ColorImage,
    scope_image: Option<ColorImage>,
}

struct RenderWorker {
    slot: Arc<(Mutex<(Option<RenderJob>, bool)>, Condvar)>,
    rx: Receiver<RenderOutput>,
}

impl RenderWorker {
    fn start(ctx: egui::Context) -> Self {
        let slot = Arc::new((Mutex::new((None::<RenderJob>, false)), Condvar::new()));
        let (tx, rx) = mpsc::channel();
        let bg = Arc::clone(&slot);
        let _ = thread::Builder::new().name("looks-render-wk".into()).spawn(move || loop {
            let job = {
                let (lock, cv) = &*bg;
                let mut g = lock.lock().unwrap_or_else(|e| e.into_inner());
                while g.0.is_none() && !g.1 {
                    g = cv.wait(g).unwrap_or_else(|e| e.into_inner());
                }
                if g.1 { return; }
                g.0.take()
            };
            let Some(job) = job else { continue };
            let out = run_render_job(&job);
            if tx.send(out).is_err() { return; }
            ctx.request_repaint();
        });
        Self { slot, rx }
    }
    fn submit(&self, job: RenderJob) {
        let (lock, cv) = &*self.slot;
        let mut g = lock.lock().unwrap_or_else(|e| e.into_inner());
        if !g.1 { g.0 = Some(job); cv.notify_one(); }
    }
}

impl Drop for RenderWorker {
    fn drop(&mut self) {
        let (lock, cv) = &*self.slot;
        let mut g = lock.lock().unwrap_or_else(|e| e.into_inner());
        g.0 = None; g.1 = true; cv.notify_all();
    }
}

struct ThumbJob {
    frame: Arc<LoadedFrame>,
    group: u8,
}

struct ThumbOutput {
    frame_gen: u64,
    items: Vec<(LookPreset, ColorImage)>,
}

struct ThumbWorker {
    slot: Arc<(Mutex<(Vec<ThumbJob>, bool)>, Condvar)>,
    rx: Receiver<ThumbOutput>,
}

impl ThumbWorker {
    fn start(ctx: egui::Context) -> Self {
        let slot = Arc::new((Mutex::new((Vec::<ThumbJob>::new(), false)), Condvar::new()));
        let (tx, rx) = mpsc::channel();
        let bg = Arc::clone(&slot);
        let _ = thread::Builder::new().name("looks-thumb-wk".into()).spawn(move || loop {
            let job = {
                let (lock, cv) = &*bg;
                let mut g = lock.lock().unwrap_or_else(|e| e.into_inner());
                while g.0.is_empty() && !g.1 {
                    g = cv.wait(g).unwrap_or_else(|e| e.into_inner());
                }
                if g.1 { return; }
                g.0.remove(0)
            };
            let (tw, th, base) = downsample_rgba_f32(&job.frame, 208);
            let sc = (tw as f32 / 960.0).max(0.2);
            let ls = [tw as f32 / sc, th as f32 / sc];
            let center = [tw as f32 * 0.5, th as f32 * 0.5];
            let mut items = Vec::new();
            for &preset in chain::group_presets(job.group) {
                let mut buf = base.clone();
                let params = Params {
                    preset,
                    strength: 1.0,
                    mix: 1.0,
                    time: 0.0,
                    scale: sc,
                    origin: [0.0, 0.0],
                    layer_size: ls,
                    lens_center_px: center,
                    look: preset.config(),
                };
                let _ = engine::render(&mut buf, tw, th, &params);
                items.push((preset, f32_premul_to_color_image(&buf, tw, th)));
            }
            if tx.send(ThumbOutput { frame_gen: job.frame.gen, items }).is_err() {
                return;
            }
            ctx.request_repaint();
        });
        Self { slot, rx }
    }
    fn submit(&self, job: ThumbJob) {
        let (lock, cv) = &*self.slot;
        let mut g = lock.lock().unwrap_or_else(|e| e.into_inner());
        if !g.1 {
            if !g.0.iter().any(|j| j.group == job.group && j.frame.gen == job.frame.gen) {
                g.0.push(job);
            }
            cv.notify_one();
        }
    }
    fn clear_queue(&self) {
        let (lock, _) = &*self.slot;
        let mut g = lock.lock().unwrap_or_else(|e| e.into_inner());
        g.0.clear();
    }
}

impl Drop for ThumbWorker {
    fn drop(&mut self) {
        let (lock, cv) = &*self.slot;
        let mut g = lock.lock().unwrap_or_else(|e| e.into_inner());
        g.0.clear(); g.1 = true; cv.notify_all();
    }
}

// --- Image Processing & 3-Scope Texture (Luma Waveform + RGB Parade + Circular Vectorscope) ---

fn downsample_rgba_f32(src: &LoadedFrame, max_edge: usize) -> (usize, usize, Vec<f32>) {
    let cur = src.width.max(src.height);
    if cur <= max_edge || cur == 0 {
        return (src.width, src.height, src.rgba.clone());
    }
    let sc = max_edge as f32 / cur as f32;
    let dw = ((src.width as f32 * sc).round() as usize).max(16);
    let dh = ((src.height as f32 * sc).round() as usize).max(12);
    let mut out = vec![0.0_f32; dw * dh * 4];
    for y in 0..dh {
        let sy = (y * src.height / dh).min(src.height - 1);
        for x in 0..dw {
            let sx = (x * src.width / dw).min(src.width - 1);
            let si = (sy * src.width + sx) * 4;
            let di = (y * dw + x) * 4;
            out[di..di + 4].copy_from_slice(&src.rgba[si..si + 4]);
        }
    }
    (dw, dh, out)
}

fn f32_premul_to_color_image(px: &[f32], w: usize, h: usize) -> ColorImage {
    let mut u8_rgba = vec![0u8; w * h * 4];
    for y in 0..h {
        let checker_y = (y / 8) & 1;
        for x in 0..w {
            let i = (y * w + x) * 4;
            let a = px[i + 3].clamp(0.0, 1.0);
            let bg = if ((x / 8) & 1) ^ checker_y == 0 { 0.06 } else { 0.10 };
            let r = (px[i].clamp(0.0, 1.0) + bg * (1.0 - a)).clamp(0.0, 1.0);
            let g = (px[i + 1].clamp(0.0, 1.0) + bg * (1.0 - a)).clamp(0.0, 1.0);
            let b = (px[i + 2].clamp(0.0, 1.0) + bg * (1.0 - a)).clamp(0.0, 1.0);
            u8_rgba[i] = (r * 255.0).round() as u8;
            u8_rgba[i + 1] = (g * 255.0).round() as u8;
            u8_rgba[i + 2] = (b * 255.0).round() as u8;
            u8_rgba[i + 3] = 255;
        }
    }
    ColorImage::from_rgba_unmultiplied([w, h], &u8_rgba)
}

/// Renders 3 scopes into a single `540 × 120` GPU texture:
/// - Left (`0..172`): Luma Waveform
/// - Middle (`184..356`): RGB Parade
/// - Right (`368..540`, centered square circle): Circular Rec.709 YCbCr Vectorscope
fn build_scope_image(px: &[f32], w: usize, h: usize) -> ColorImage {
    let sw = 540usize;
    let sh = 120usize;
    let comp_w = 172usize;
    let p_x0 = 184usize;
    let v_x0 = 368usize;
    let seg_w = comp_w / 3;

    let mut luma = vec![0u16; comp_w * sh];
    let mut pr = vec![0u16; seg_w * sh];
    let mut pg = vec![0u16; seg_w * sh];
    let mut pb = vec![0u16; seg_w * sh];

    let v_side = 112usize;
    let v_cx = (v_x0 + comp_w / 2) as f32;
    let v_cy = (sh / 2) as f32;
    let v_rad = (v_side as f32) * 0.47;
    let mut v_r = vec![0u16; comp_w * sh];
    let mut v_g = vec![0u16; comp_w * sh];
    let mut v_b = vec![0u16; comp_w * sh];

    let step_y = (h / 120).max(1);
    for c in 0..comp_w {
        let sx = (c * w / comp_w).min(w.saturating_sub(1));
        let pc = (c * seg_w / comp_w).min(seg_w - 1);
        for y in (0..h).step_by(step_y) {
            let i = (y * w + sx) * 4;
            let r = px[i].clamp(0.0, 1.0);
            let g = px[i + 1].clamp(0.0, 1.0);
            let b = px[i + 2].clamp(0.0, 1.0);
            let l = (0.2126 * r + 0.7152 * g + 0.0722 * b).clamp(0.0, 1.0);
            let ly = ((1.0 - l) * (sh - 1) as f32).round() as usize;
            let ry = ((1.0 - r) * (sh - 1) as f32).round() as usize;
            let gy = ((1.0 - g) * (sh - 1) as f32).round() as usize;
            let by = ((1.0 - b) * (sh - 1) as f32).round() as usize;
            luma[ly * comp_w + c] = luma[ly * comp_w + c].saturating_add(1);
            pr[ry * seg_w + pc] = pr[ry * seg_w + pc].saturating_add(1);
            pg[gy * seg_w + pc] = pg[gy * seg_w + pc].saturating_add(1);
            pb[by * seg_w + pc] = pb[by * seg_w + pc].saturating_add(1);

            // Rec.709 YCbCr chroma for vectorscope
            let cb = -0.114_572 * r - 0.385_428 * g + 0.5 * b;
            let cr = 0.5 * r - 0.454_153 * g - 0.045_847 * b;
            let vx = (v_cx + cb * v_rad * 1.92).round() as isize;
            let vy = (v_cy - cr * v_rad * 1.92).round() as isize;
            if vx >= v_x0 as isize && vx < (v_x0 + comp_w) as isize && vy >= 0 && vy < sh as isize {
                let lx = (vx - v_x0 as isize) as usize;
                let ui = vy as usize * comp_w + lx;
                v_r[ui] = v_r[ui].saturating_add((r * 4.0) as u16 + 1);
                v_g[ui] = v_g[ui].saturating_add((g * 4.0) as u16 + 1);
                v_b[ui] = v_b[ui].saturating_add((b * 4.0) as u16 + 1);
            }
        }
    }

    let max_l = luma.iter().copied().max().unwrap_or(1).max(1) as f32;
    let max_p = pr.iter().chain(pg.iter()).chain(pb.iter()).copied().max().unwrap_or(1).max(1) as f32;
    let max_v = v_r.iter().chain(v_g.iter()).chain(v_b.iter()).copied().max().unwrap_or(1).max(1) as f32;

    let mut rgba = vec![0u8; sw * sh * 4];
    for y in 0..sh {
        let grid_h = y == 0 || y == sh / 4 || y == sh / 2 || y == sh * 3 / 4 || y == sh - 1;
        for x in 0..sw {
            let o = (y * sw + x) * 4;
            let (mut r, mut g, mut b) = if x < comp_w {
                let (mut br, mut bg, mut bb) = if grid_h { (26.0, 32.0, 42.0) } else { (12.0, 15.0, 20.0) };
                let v = (luma[y * comp_w + x] as f32 / max_l * 2.9).sqrt().clamp(0.0, 1.0);
                br += v * 150.0;
                bg += v * 235.0;
                bb += v * 228.0;
                (br, bg, bb)
            } else if x >= p_x0 && x < p_x0 + seg_w * 3 {
                let (mut br, mut bg, mut bb) = if grid_h { (26.0, 32.0, 42.0) } else { (12.0, 15.0, 20.0) };
                let lx = x - p_x0;
                let ch = lx / seg_w;
                let cx = lx % seg_w;
                let val = match ch {
                    0 => pr[y * seg_w + cx],
                    1 => pg[y * seg_w + cx],
                    _ => pb[y * seg_w + cx],
                };
                let v = (val as f32 / max_p * 2.7).sqrt().clamp(0.0, 1.0);
                match ch {
                    0 => { br += v * 245.0; bg += v * 92.0; bb += v * 102.0; }
                    1 => { br += v * 110.0; bg += v * 242.0; bb += v * 165.0; }
                    _ => { br += v * 91.0; bg += v * 155.0; bb += v * 255.0; }
                }
                (br, bg, bb)
            } else if x >= v_x0 && x < v_x0 + comp_w {
                let lx = x - v_x0;
                let dx = x as f32 - v_cx;
                let dy = y as f32 - v_cy;
                let dist = dx.hypot(dy);
                let (mut br, mut bg, mut bb) = (12.0, 15.0, 20.0);
                if (dist - v_rad).abs() < 0.9 || (dist - v_rad * 0.75).abs() < 0.6 || (dist - v_rad * 0.50).abs() < 0.6 {
                    br = 34.0; bg = 42.0; bb = 56.0;
                } else if dist <= v_rad && (dx.abs() < 0.6 || dy.abs() < 0.6) {
                    br = 28.0; bg = 35.0; bb = 46.0;
                }
                let ui = y * comp_w + lx;
                let vr = (v_r[ui] as f32 / max_v * 3.8).sqrt().clamp(0.0, 1.0);
                let vg = (v_g[ui] as f32 / max_v * 3.8).sqrt().clamp(0.0, 1.0);
                let vb = (v_b[ui] as f32 / max_v * 3.8).sqrt().clamp(0.0, 1.0);
                br += vr * 235.0;
                bg += vg * 235.0;
                bb += vb * 235.0;
                (br, bg, bb)
            } else {
                (14.0, 17.0, 22.0)
            };
            r = r.clamp(0.0, 255.0);
            g = g.clamp(0.0, 255.0);
            b = b.clamp(0.0, 255.0);
            rgba[o] = r as u8;
            rgba[o + 1] = g as u8;
            rgba[o + 2] = b as u8;
            rgba[o + 3] = 255;
        }
    }
    ColorImage::from_rgba_unmultiplied([sw, sh], &rgba)
}

fn run_render_job(job: &RenderJob) -> RenderOutput {
    let (w, h, mut buf) = downsample_rgba_f32(&job.frame, job.max_edge);
    let sc = if job.frame.is_synthetic {
        (w as f32 / 960.0).max(0.25)
    } else {
        let ratio = w as f32 / job.frame.width.max(1) as f32;
        (job.frame.scale as f32 * ratio).max(0.05)
    };
    let ls = [w as f32 / sc, h as f32 / sc];
    let center = [w as f32 * 0.5, h as f32 * 0.5];
    let _ = chain::render_chain(
        &mut buf,
        w,
        h,
        &job.tools,
        (job.strength / 100.0).clamp(0.0, 1.0),
        job.time,
        sc,
        ls,
        center,
    );
    let scope_image = if job.compute_scopes {
        Some(build_scope_image(&buf, w, h))
    } else {
        None
    };
    let image = f32_premul_to_color_image(&buf, w, h);
    RenderOutput {
        gen: job.gen,
        frame_gen: job.frame.gen,
        image,
        scope_image,
    }
}

// --- Wheel Disk & Math ---

fn build_wheel_disk_image(dim: usize) -> ColorImage {
    let mut px = vec![0u8; dim * dim * 4];
    let half = dim as f32 * 0.5;
    let max_r = half - 1.5;
    for y in 0..dim {
        for x in 0..dim {
            let dx = (x as f32 + 0.5 - half) / max_r;
            let dy = (y as f32 + 0.5 - half) / max_r;
            let d = dx.hypot(dy);
            let i = (y * dim + x) * 4;
            if d > 1.02 { continue; }
            let edge_aa = ((1.01 - d) / 0.03).clamp(0.0, 1.0);
            let hue = dy.atan2(dx).rem_euclid(TAU) / TAU;
            let sat = d.clamp(0.0, 1.0).powf(0.88);
            let pure = m3_ui::hsv_to_rgb(hue, sat, 1.0);
            let lum = 0.2126 * pure[0] + 0.7152 * pure[1] + 0.0722 * pure[2];
            let target = (0.50 / lum.max(0.22)).clamp(0.62, 1.06);
            let val = 0.34 + 0.66 * target;
            px[i] = (pure[0] * val * 255.0).clamp(0.0, 255.0) as u8;
            px[i + 1] = (pure[1] * val * 255.0).clamp(0.0, 255.0) as u8;
            px[i + 2] = (pure[2] * val * 255.0).clamp(0.0, 255.0) as u8;
            px[i + 3] = (edge_aa * 255.0) as u8;
        }
    }
    ColorImage::from_rgba_unmultiplied([dim, dim], &px)
}

fn rgb_to_wheel_xy(rgb: [f32; 3]) -> (f32, f32, f32) {
    let luma = (rgb[0] + rgb[1] + rgb[2]) / 3.0;
    let dr = rgb[0] - luma;
    let dg = rgb[1] - luma;
    let db = rgb[2] - luma;
    let x = dr - 0.5 * dg - 0.5 * db;
    let y = -0.866_025_4 * dg + 0.866_025_4 * db;
    let dx = (x * 2.0).clamp(-1.0, 1.0);
    let dy = (y * 2.0).clamp(-1.0, 1.0);
    let mag = dx.hypot(dy);
    let (cx, cy) = if mag > 1.0 { (dx / mag, dy / mag) } else { (dx, dy) };
    (cx, cy, luma.clamp(0.0, 1.0))
}

fn wheel_xy_to_rgb(dx: f32, dy: f32, luma: f32) -> [f32; 3] {
    let mag = dx.hypot(dy);
    let (cx, cy) = if mag > 1.0 { (dx / mag, dy / mag) } else { (dx, dy) };
    let r = luma + cx * 0.333_333_3;
    let g = luma - cx * 0.166_666_7 - cy * 0.288_675_1;
    let b = luma - cx * 0.166_666_7 + cy * 0.288_675_1;
    [r.clamp(0.0, 1.0), g.clamp(0.0, 1.0), b.clamp(0.0, 1.0)]
}

fn luma_to_ring_ang(luma: f32) -> f32 {
    -PI * 0.5 + ((luma - 0.5) * 2.0).clamp(-1.0, 1.0) * RING_SPAN
}

fn pos_to_luma(x: f32, y: f32, cx: f32, cy: f32) -> f32 {
    let mut rel = (y - cy).atan2(x - cx) + PI * 0.5;
    while rel > PI { rel -= TAU; }
    while rel < -PI { rel += TAU; }
    ((rel / RING_SPAN).clamp(-1.0, 1.0) * 0.45 + 0.5).clamp(0.05, 0.95)
}

fn hue_color(deg: f32, sat: f32, val: f32) -> Color32 {
    let rgb = chain::hue_to_rgb(deg, sat, val);
    Color32::from_rgb((rgb[0] * 255.0) as u8, (rgb[1] * 255.0) as u8, (rgb[2] * 255.0) as u8)
}

// --- Symbolic Live-Reactive Visual Glyphs for ALL 14 Tools ---

fn draw_tool_visual_glyph(
    painter: &egui::Painter,
    rect: Rect,
    kind: ToolKind,
    tool_opt: Option<&ToolInstance>,
    enabled: bool,
) {
    let alpha = if enabled { 1.0 } else { 0.42 };
    let c = rect.center();
    let w = rect.width();
    let h = rect.height();
    let r = w.min(h) * 0.36;
    let tint = |col: Color32| col.linear_multiply(alpha);

    // Subtle tonal rounded stage behind each glyph
    painter.rect_filled(rect, CornerRadius::same(8), MOSSLS.surface_container_lowest);

    match kind {
        ToolKind::Exposure => {
            // Aperture sun rays + brightness arc
            let col = tint(Color32::from_rgb(248, 224, 130));
            painter.circle_stroke(c, r * 0.46, Stroke::new(1.6, col));
            painter.circle_filled(c, r * 0.16, col);
            for i in 0..8 {
                let a = i as f32 * (TAU / 8.0);
                let p0 = pos2(c.x + a.cos() * r * 0.62, c.y + a.sin() * r * 0.62);
                let p1 = pos2(c.x + a.cos() * r * 0.92, c.y + a.sin() * r * 0.92);
                painter.line_segment([p0, p1], Stroke::new(1.5, col));
            }
            let ev = tool_opt.map(|t| t.val(0)).unwrap_or(0.5);
            let arc_end = -PI * 0.5 + (ev / 3.0).clamp(-1.0, 1.0) * PI * 0.85;
            let arc_pts: Vec<Pos2> = (0..=12)
                .map(|i| {
                    let a = -PI * 0.5 + (arc_end + PI * 0.5) * (i as f32 / 12.0);
                    pos2(c.x + a.cos() * r * 1.12, c.y + a.sin() * r * 1.12)
                })
                .collect();
            if arc_pts.len() >= 2 {
                painter.add(Shape::line(arc_pts, Stroke::new(1.8, tint(MOSSLS.primary))));
            }
        }
        ToolKind::WhiteBalance => {
            // Blue-to-amber Kelvin gradient bar + tint dot
            let bar = Rect::from_center_size(c, vec2(w * 0.72, (h * 0.24).clamp(7.0, 12.0)));
            let segs = 12;
            let mut mesh = egui::Mesh::default();
            for i in 0..=segs {
                let t = i as f32 / segs as f32;
                let col = tint(m3_ui::lerp_color(Color32::from_rgb(70, 152, 248), Color32::from_rgb(248, 162, 68), t));
                let x = bar.min.x + t * bar.width();
                mesh.colored_vertex(pos2(x, bar.min.y), col);
                mesh.colored_vertex(pos2(x, bar.max.y), col);
                if i > 0 {
                    let b = (i as u32 - 1) * 2;
                    mesh.add_triangle(b, b + 1, b + 2);
                    mesh.add_triangle(b + 1, b + 3, b + 2);
                }
            }
            painter.add(Shape::mesh(mesh));
            let temp = tool_opt.map(|t| (t.val(0) / 100.0 * 0.5 + 0.5).clamp(0.0, 1.0)).unwrap_or(0.62);
            let tint_v = tool_opt.map(|t| (t.val(1) / 100.0).clamp(-1.0, 1.0)).unwrap_or(0.0);
            let dot = pos2(bar.min.x + temp * bar.width(), bar.center().y - tint_v * (h * 0.16));
            painter.circle_filled(dot, 4.0, tint(MOSSLS.on_surface));
            painter.circle_stroke(dot, 4.0, Stroke::new(1.2, tint(MOSSLS.surface_container_lowest)));
        }
        ToolKind::Colorista3Way => {
            // 3-wheel pyramid with mini hue rings + live Lift/Gamma/Gain pucks
            let wr = (h * 0.20).clamp(6.0, 10.5);
            let centers = [
                pos2(c.x - wr * 1.15, c.y + wr * 0.65), // Lift
                pos2(c.x, c.y - wr * 0.72),             // Gamma
                pos2(c.x + wr * 1.15, c.y + wr * 0.65), // Gain
            ];
            let defaults = [[0.42, 0.50, 0.58], [0.52, 0.50, 0.48], [0.62, 0.52, 0.42]];
            for (i, &wc) in centers.iter().enumerate() {
                painter.circle_filled(wc, wr, tint(MOSSLS.surface_container_high));
                for s in 0..12 {
                    let a0 = s as f32 * (TAU / 12.0);
                    let a1 = (s + 1) as f32 * (TAU / 12.0);
                    let hcol = tint(hue_color(s as f32 * 30.0, 0.78, 0.90));
                    painter.line_segment(
                        [pos2(wc.x + a0.cos() * wr, wc.y + a0.sin() * wr), pos2(wc.x + a1.cos() * wr, wc.y + a1.sin() * wr)],
                        Stroke::new(1.6, hcol),
                    );
                }
                let rgb = if let Some(t) = tool_opt {
                    let b = i * 3;
                    [t.val(b), t.val(b + 1), t.val(b + 2)]
                } else {
                    defaults[i]
                };
                let (wx, wy, _) = rgb_to_wheel_xy(rgb);
                let pk = pos2(wc.x + wx * wr * 0.78, wc.y + wy * wr * 0.78);
                painter.circle_filled(pk, 2.2, tint(Color32::from_rgb((rgb[0] * 255.0) as u8, (rgb[1] * 255.0) as u8, (rgb[2] * 255.0) as u8)));
                painter.circle_stroke(pk, 2.2, Stroke::new(0.8, tint(MOSSLS.on_surface)));
            }
        }
        ToolKind::Mojo => {
            // Cinematic split teal/amber contrast bars
            let bw = w * 0.64;
            let bh = h * 0.52;
            let left = Rect::from_min_max(pos2(c.x - bw * 0.5, c.y - bh * 0.5), pos2(c.x - 1.5, c.y + bh * 0.5));
            let right = Rect::from_min_max(pos2(c.x + 1.5, c.y - bh * 0.5), pos2(c.x + bw * 0.5, c.y + bh * 0.5));
            painter.rect_filled(left, CornerRadius { nw: 5, ne: 1, sw: 5, se: 1 }, tint(Color32::from_rgb(30, 148, 170)));
            painter.rect_filled(right, CornerRadius { nw: 1, ne: 5, sw: 1, se: 5 }, tint(Color32::from_rgb(238, 148, 66)));
            painter.line_segment([pos2(left.min.x + 4.0, c.y + bh * 0.18), pos2(left.max.x - 3.0, c.y - bh * 0.18)], Stroke::new(1.5, tint(Color32::from_rgba_unmultiplied(255, 255, 255, 110))));
            painter.line_segment([pos2(right.min.x + 3.0, c.y - bh * 0.18), pos2(right.max.x - 4.0, c.y + bh * 0.18)], Stroke::new(1.5, tint(Color32::from_rgba_unmultiplied(255, 255, 255, 110))));
        }
        ToolKind::SplitTone => {
            // Diagonal split two-tone swatch showing live shadow & highlight hues
            let sh_col = tint(hue_color(tool_opt.map(|t| t.val(2)).unwrap_or(198.0), 0.78, 0.72));
            let hi_col = tint(hue_color(tool_opt.map(|t| t.val(3)).unwrap_or(32.0), 0.80, 0.96));
            let b = rect.shrink2(vec2(w * 0.18, h * 0.18));
            painter.add(Shape::convex_polygon(vec![b.left_top(), b.right_top(), b.left_bottom()], sh_col, Stroke::NONE));
            painter.add(Shape::convex_polygon(vec![b.right_top(), b.right_bottom(), b.left_bottom()], hi_col, Stroke::NONE));
            painter.line_segment([b.right_top(), b.left_bottom()], Stroke::new(1.2, tint(MOSSLS.surface_container_lowest)));
        }
        ToolKind::PopClarity => {
            // Sharp faceted contrast diamond + micro-edge waveform
            let d = vec![
                pos2(c.x, c.y - r * 0.85),
                pos2(c.x + r * 0.85, c.y),
                pos2(c.x, c.y + r * 0.85),
                pos2(c.x - r * 0.85, c.y),
            ];
            let col = tint(Color32::from_rgb(138, 198, 255));
            painter.add(Shape::convex_polygon(d.clone(), col.linear_multiply(0.18), Stroke::NONE));
            painter.add(Shape::closed_line(d, Stroke::new(1.5, col)));
            let wave = vec![
                pos2(c.x - r * 0.52, c.y + r * 0.12),
                pos2(c.x - r * 0.18, c.y - r * 0.34),
                pos2(c.x + r * 0.16, c.y + r * 0.30),
                pos2(c.x + r * 0.50, c.y - r * 0.16),
            ];
            painter.add(Shape::line(wave, Stroke::new(1.5, tint(MOSSLS.on_surface))));
        }
        ToolKind::Diffusion => {
            // Soft layered bloom glow halos
            let col = tint(Color32::from_rgb(248, 232, 198));
            painter.circle_filled(c, r * 0.96, col.linear_multiply(0.12));
            painter.circle_filled(c, r * 0.68, col.linear_multiply(0.24));
            painter.circle_filled(c, r * 0.42, col.linear_multiply(0.50));
            painter.circle_filled(c, r * 0.22, tint(Color32::WHITE));
        }
        ToolKind::Vignette => {
            // Frame with darkened corner vignette gradient (reflects live amount!)
            let f = rect.shrink2(vec2(w * 0.14, h * 0.16));
            let amt = tool_opt.map(|t| (t.val(0) / 100.0).clamp(0.0, 1.0)).unwrap_or(0.72);
            painter.rect_filled(f, CornerRadius::same(4), tint(MOSSLS.surface_container_highest));
            painter.circle_filled(f.center(), f.height() * (0.48 - amt * 0.12), tint(Color32::from_rgba_unmultiplied(220, 228, 240, 175)));
            painter.rect_stroke(f, CornerRadius::same(4), Stroke::new(2.0 + amt * 2.5, tint(Color32::from_rgba_unmultiplied(8, 10, 14, 220))), StrokeKind::Inside);
        }
        ToolKind::ChromaticAberration => {
            // Offset R/G/B prismatic rings
            let rr = r * 0.54;
            let off = r * 0.34;
            painter.circle_stroke(pos2(c.x - off, c.y + off * 0.3), rr, Stroke::new(1.5, tint(Color32::from_rgb(255, 86, 98))));
            painter.circle_stroke(pos2(c.x, c.y - off * 0.4), rr, Stroke::new(1.5, tint(Color32::from_rgb(96, 238, 148))));
            painter.circle_stroke(pos2(c.x + off, c.y + off * 0.3), rr, Stroke::new(1.5, tint(Color32::from_rgb(86, 152, 255))));
        }
        ToolKind::AnamorphicFlare => {
            // Bright horizontal cyan/blue streak with hot center
            let col = tint(hue_color(tool_opt.map(|t| t.val(1)).unwrap_or(204.0), 0.72, 1.0));
            painter.rect_filled(Rect::from_center_size(c, vec2(w * 0.80, h * 0.18)), CornerRadius::same(6), col.linear_multiply(0.28));
            painter.rect_filled(Rect::from_center_size(c, vec2(w * 0.74, 3.0)), CornerRadius::same(2), col);
            painter.circle_filled(c, r * 0.38, col.linear_multiply(0.45));
            painter.circle_filled(c, r * 0.18, tint(Color32::WHITE));
        }
        ToolKind::Haze => {
            // Layered mist horizon waves
            let col = tint(Color32::from_rgb(198, 212, 228));
            for i in 0..3 {
                let y_base = c.y + (i as f32 - 1.0) * (h * 0.18);
                let wave: Vec<Pos2> = (0..=14)
                    .map(|k| {
                        let t = k as f32 / 14.0;
                        let x = rect.min.x + w * (0.14 + 0.72 * t);
                        let y = y_base + ((t * TAU) + i as f32 * 1.4).sin() * 2.6;
                        pos2(x, y)
                    })
                    .collect();
                let a = 0.38 + i as f32 * 0.24;
                painter.add(Shape::line(wave, Stroke::new(2.0, col.linear_multiply(a))));
            }
        }
        ToolKind::FilmCurve => {
            // LIVE mini spline curve plot inside subtle grid reflecting real curve_pts!
            let plot = rect.shrink2(vec2(w * 0.12, h * 0.16));
            let gs = Stroke::new(0.7, tint(MOSSLS.outline_variant.linear_multiply(0.65)));
            painter.line_segment([pos2(plot.center().x, plot.min.y), pos2(plot.center().x, plot.max.y)], gs);
            painter.line_segment([pos2(plot.min.x, plot.center().y), pos2(plot.max.x, plot.center().y)], gs);
            painter.line_segment([plot.left_bottom(), plot.right_top()], Stroke::new(0.7, tint(MOSSLS.on_surface_variant.linear_multiply(0.32))));
            let pts_norm = tool_opt
                .map(chain::effective_curve_pts)
                .unwrap_or_else(|| vec![[0.0, 0.0], [0.25, 0.16], [0.75, 0.84], [1.0, 1.0]]);
            let curve: Vec<Pos2> = (0..=18)
                .map(|i| {
                    let x = i as f32 / 18.0;
                    let y = chain::eval_monotone_spline(&pts_norm, x);
                    pos2(plot.min.x + x * plot.width(), plot.max.y - y * plot.height())
                })
                .collect();
            painter.add(Shape::line(curve, Stroke::new(1.8, tint(MOSSLS.primary))));
        }
        ToolKind::Halation => {
            // White specular disc with glowing warm red-orange outer halo
            let glow = tint(Color32::from_rgb(255, 88, 42));
            painter.circle_filled(c, r * 0.92, glow.linear_multiply(0.22));
            painter.circle_filled(c, r * 0.66, glow.linear_multiply(0.55));
            painter.circle_filled(c, r * 0.38, tint(Color32::from_rgb(255, 245, 230)));
        }
        ToolKind::FilmGrain => {
            // Organic stippled film grain dots inside a film frame motif
            let frame = rect.shrink2(vec2(w * 0.14, h * 0.16));
            painter.rect_stroke(frame, CornerRadius::same(3), Stroke::new(1.1, tint(MOSSLS.on_surface_variant.linear_multiply(0.5))), StrokeKind::Inside);
            let col = tint(MOSSLS.on_surface);
            for i in 0..22u32 {
                let fx = ((i.wrapping_mul(2654435761) >> 8) & 0xFF) as f32 / 255.0;
                let fy = ((i.wrapping_mul(2246822519) >> 8) & 0xFF) as f32 / 255.0;
                let sz = if i % 3 == 0 { 1.4 } else { 0.9 };
                let pt = pos2(frame.min.x + 4.0 + fx * (frame.width() - 8.0), frame.min.y + 4.0 + fy * (frame.height() - 8.0));
                painter.circle_filled(pt, sz, col.linear_multiply(0.35 + (i % 4) as f32 * 0.15));
            }
        }
    }
}

// --- Main Studio Application ---

struct LooksEditorApp {
    client: EditorSessionClient,
    param_id: String,
    exchange_path: String,
    time: f64,
    st: StudioState,
    frame: Arc<LoadedFrame>,
    frame_gen_seq: u64,
    started_at: Instant,

    // Resizable panel dimensions
    left_w: f32,
    right_w: f32,
    chain_h: f32,
    scope_h: f32,

    // Folder-style preset browser + live hover preview
    open_folders: [bool; 5],
    hovered_preset: Option<LookPreset>,
    last_rendered_hover: Option<LookPreset>,

    // Textures (persistent thumb cache so opened folders never lose thumbnails)
    orig_tex: Option<TextureHandle>,
    orig_tex_gen: u64,
    graded_tex: Option<TextureHandle>,
    graded_tex_gen: u64,
    scope_tex: Option<TextureHandle>,
    wheel_disk_tex: Option<TextureHandle>,
    thumb_cache: HashMap<LookPreset, TextureHandle>,
    thumb_cache_gen: u64,

    // Async Workers
    frame_ld: FrameLoader,
    render_wk: RenderWorker,
    thumb_wk: ThumbWorker,

    render_gen: u64,
    last_submitted_gen: u64,
    render_dirty: bool,
    last_drag_state: bool,
    last_vp_edge: usize,
    dragging_this_frame: bool,
    dragging_chain: Option<usize>,
    active_wheel_drag: Option<(usize, bool)>,
    active_curve_drag: Option<usize>,

    modified: bool,
    pending_preview: bool,
    last_preview_sent: Instant,
    exit_sent: bool,
    last_status: String,
}

impl LooksEditorApp {
    fn new(payload: OpenEditorPayload, ctx: egui::Context) -> Result<Self, String> {
        let wake_ctx = ctx.clone();
        let wake = Arc::new(move || wake_ctx.request_repaint());
        let client = EditorSessionClient::connect(
            &payload.ipc_addr,
            &payload.session_id,
            &payload.auth_token,
            wake,
        )?;

        let mut st = wheels_ui::parse_state(&payload.state);
        st.drag = None;

        let frame_ld = FrameLoader::start(ctx.clone());
        let render_wk = RenderWorker::start(ctx.clone());
        let thumb_wk = ThumbWorker::start(ctx);

        let mut frame_gen_seq = 1u64;
        let frame = Self::fallback_frame(frame_gen_seq);
        if let Some(img) = payload.input {
            frame_gen_seq += 1;
            frame_ld.submit(FrameLoadJob {
                exchange_path: payload.exchange_path.clone(),
                image_ref: img,
                layer_size: payload.layer_size,
                time: payload.time,
                gen: frame_gen_seq,
            });
        } else {
            let _ = client.send(EditorToHost::RequestFrame {
                time: Some(payload.time),
                max_dim: Some(1440),
            });
        }

        let open_folders = [true, false, false, false, false];
        let app = Self {
            client,
            param_id: payload.param_id,
            exchange_path: payload.exchange_path,
            time: payload.time,
            st,
            frame,
            frame_gen_seq,
            started_at: Instant::now(),
            left_w: 272.0,
            right_w: 336.0,
            chain_h: 102.0,
            scope_h: 132.0,
            open_folders,
            hovered_preset: None,
            last_rendered_hover: None,
            orig_tex: None,
            orig_tex_gen: 0,
            graded_tex: None,
            graded_tex_gen: 0,
            scope_tex: None,
            wheel_disk_tex: None,
            thumb_cache: HashMap::new(),
            thumb_cache_gen: 0,
            frame_ld,
            render_wk,
            thumb_wk,
            render_gen: 1,
            last_submitted_gen: 0,
            render_dirty: true,
            last_drag_state: false,
            last_vp_edge: 1200,
            dragging_this_frame: false,
            dragging_chain: None,
            active_wheel_drag: None,
            active_curve_drag: None,
            modified: false,
            pending_preview: false,
            last_preview_sent: Instant::now() - PREVIEW_THROTTLE,
            exit_sent: false,
            last_status: String::new(),
        };
        app.request_open_folder_thumbs();
        Ok(app)
    }

    fn fallback_frame(gen: u64) -> Arc<LoadedFrame> {
        let syn = wheels_ui::synthetic_cinema_frame();
        Arc::new(LoadedFrame {
            width: syn.w,
            height: syn.h,
            origin: [0.0, 0.0],
            scale: 1.0,
            layer_size: [syn.w as f64, syn.h as f64],
            rgba: syn.rgba,
            gen,
            is_synthetic: true,
        })
    }

    fn request_open_folder_thumbs(&self) {
        for (gi, &is_open) in self.open_folders.iter().enumerate() {
            if is_open {
                let any_missing = chain::group_presets(gi as u8)
                    .iter()
                    .any(|p| !self.thumb_cache.contains_key(p));
                if any_missing || self.thumb_cache_gen != self.frame.gen {
                    self.thumb_wk.submit(ThumbJob {
                        frame: Arc::clone(&self.frame),
                        group: gi as u8,
                    });
                }
            }
        }
    }

    fn state_update(&self) -> Vec<UiParamUpdate> {
        let mut copy = self.st.clone();
        copy.drag = None;
        let json = serde_json::to_string(&copy).unwrap_or_else(|_| "{}".into());
        vec![UiParamUpdate {
            id: self.param_id.clone(),
            value: serde_json::Value::String(json),
        }]
    }

    fn mark_dirty(&mut self, immediate_sync: bool) {
        self.render_dirty = true;
        self.modified = true;
        self.pending_preview = true;
        if immediate_sync {
            self.send_preview_now();
        }
    }

    fn send_preview_now(&mut self) {
        if self.exit_sent || !self.pending_preview { return; }
        self.pending_preview = false;
        self.last_preview_sent = Instant::now();
        self.client.send(EditorToHost::PreviewParams {
            set_params: self.state_update(),
            merge_key: Some("live".into()),
        });
    }

    fn do_commit(&mut self, ctx: &egui::Context) {
        if self.exit_sent { return; }
        self.exit_sent = true;
        self.client.send(EditorToHost::Commit { set_params: self.state_update() });
        self.client.send(EditorToHost::Closed {});
        self.client.flush_on_exit();
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    fn do_cancel(&mut self, ctx: &egui::Context) {
        if self.exit_sent { return; }
        self.exit_sent = true;
        self.client.send(EditorToHost::Cancel {});
        self.client.flush_on_exit();
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    fn poll_ipc(&mut self, ctx: &egui::Context) {
        while let Some(ev) = self.client.try_recv() {
            match ev {
                ClientEvent::Message(HostToEditor::FrameReady { time, image, layer_size, .. }) => {
                    self.frame_gen_seq = self.frame_gen_seq.wrapping_add(1).max(1);
                    self.frame_ld.submit(FrameLoadJob {
                        exchange_path: self.exchange_path.clone(),
                        image_ref: image,
                        layer_size,
                        time,
                        gen: self.frame_gen_seq,
                    });
                }
                ClientEvent::Message(HostToEditor::FrameError { message }) => {
                    self.last_status = message;
                }
                ClientEvent::Message(HostToEditor::ParamsChanged { time, state, .. }) => {
                    let mut parsed = wheels_ui::parse_state(&state);
                    parsed.drag = None;
                    parsed.left_open = self.st.left_open;
                    parsed.right_tools_open = self.st.right_tools_open;
                    parsed.scopes = self.st.scopes;
                    parsed.wipe_on = self.st.wipe_on;
                    parsed.wipe_x = self.st.wipe_x;
                    self.st = parsed;
                    self.render_dirty = true;
                    if (time - self.time).abs() > 1e-4 {
                        self.time = time;
                        self.client.send(EditorToHost::RequestFrame {
                            time: Some(time),
                            max_dim: Some(1440),
                        });
                    }
                    ctx.request_repaint();
                }
                ClientEvent::Message(HostToEditor::Focus {}) => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                ClientEvent::Message(HostToEditor::Close {}) | ClientEvent::Disconnected(_) => {
                    if !self.exit_sent {
                        self.exit_sent = true;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
            }
        }
    }

    fn poll_workers(&mut self, ctx: &egui::Context) {
        while let Ok(loaded) = self.frame_ld.rx.try_recv() {
            if loaded.frame.gen >= self.frame.gen {
                self.frame = loaded.frame;
                self.time = loaded.time;
                if let Some(t) = &mut self.orig_tex {
                    t.set(loaded.orig_image, TextureOptions::LINEAR);
                } else {
                    self.orig_tex = Some(ctx.load_texture("looks-orig", loaded.orig_image, TextureOptions::LINEAR));
                }
                self.orig_tex_gen = self.frame.gen;
                self.last_status.clear();
                self.render_dirty = true;
                self.thumb_wk.clear_queue();
                self.thumb_cache_gen = self.frame.gen;
                self.request_open_folder_thumbs();
            }
        }
        while let Ok(out) = self.render_wk.rx.try_recv() {
            if out.gen >= self.graded_tex_gen {
                self.graded_tex_gen = out.gen;
                if let Some(tex) = &mut self.graded_tex {
                    tex.set(out.image, TextureOptions::LINEAR);
                } else {
                    self.graded_tex = Some(ctx.load_texture("looks-graded", out.image, TextureOptions::LINEAR));
                }
                if out.frame_gen == self.frame.gen {
                    if let Some(si) = out.scope_image {
                        if let Some(st) = &mut self.scope_tex {
                            st.set(si, TextureOptions::LINEAR);
                        } else {
                            self.scope_tex = Some(ctx.load_texture("looks-scopes", si, TextureOptions::LINEAR));
                        }
                    }
                }
            }
        }
        while let Ok(out) = self.thumb_wk.rx.try_recv() {
            if out.frame_gen == self.frame.gen {
                self.thumb_cache_gen = out.frame_gen;
                for (preset, img) in out.items {
                    if let Some(tex) = self.thumb_cache.get_mut(&preset) {
                        tex.set(img, TextureOptions::LINEAR);
                    } else {
                        let h = ctx.load_texture(format!("lk-th-{}", preset as u8), img, TextureOptions::LINEAR);
                        self.thumb_cache.insert(preset, h);
                    }
                }
            }
        }
    }

    fn ensure_orig_tex_fallback(&mut self, ctx: &egui::Context) {
        if self.orig_tex.is_none() {
            let (w, h, buf) = downsample_rgba_f32(&self.frame, 640);
            let img = f32_premul_to_color_image(&buf, w, h);
            self.orig_tex = Some(ctx.load_texture("looks-orig", img, TextureOptions::LINEAR));
            self.orig_tex_gen = self.frame.gen;
        }
    }

    fn ensure_wheel_disk_tex(&mut self, ctx: &egui::Context) -> egui::TextureId {
        let tex = self.wheel_disk_tex.get_or_insert_with(|| {
            ctx.load_texture("looks-wheel-disk", build_wheel_disk_image(256), TextureOptions::LINEAR)
        });
        tex.id()
    }

    fn draw_top_bar(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            // Minimal brand identity: ONLY the MOSSLS logo badge on far left!
            let (logo_r, _) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::hover());
            draw_mossls_logo_badge(ui.painter(), logo_r);
            ui.add_space(6.0);

            if m3_vector_icon_button(ui, "top_scopes", M3Icon::Scopes, self.st.scopes, MOSSLS.primary, vec2(30.0, 28.0), "示波器 (波形 / RGB 分量 / 矢量)").clicked() {
                self.st.scopes = !self.st.scopes;
                self.render_dirty = true;
            }
            if m3_vector_icon_button(ui, "top_wipe", M3Icon::Wipe, self.st.wipe_on, MOSSLS.primary, vec2(30.0, 28.0), "卷帘对比 (原片 / 效果)").clicked() {
                self.st.wipe_on = !self.st.wipe_on;
            }
            if m3_vector_icon_button(ui, "top_refresh", M3Icon::Refresh, false, MOSSLS.on_surface, vec2(30.0, 28.0), "刷新当前帧画面").clicked() {
                self.client.send(EditorToHost::RequestFrame {
                    time: Some(self.time),
                    max_dim: Some(1440),
                });
            }

            if ui.available_width() > 520.0 {
                let tag = if self.frame.is_synthetic {
                    format!("示例 {}×{}", self.frame.width, self.frame.height)
                } else {
                    format!("{}×{} · {:.2}s", self.frame.width, self.frame.height, self.time)
                };
                ui.add_space(4.0);
                ui.label(RichText::new(tag).font(FontId::new(11.0, FontFamily::Monospace)).color(MOSSLS.on_surface_variant));
            }

            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if m3_button(ui, "top_done", "完成", BtnKind::Filled, 32.0).clicked() {
                    self.do_commit(ctx);
                }
                if m3_button(ui, "top_cancel", "取消", BtnKind::Tonal, 32.0).clicked() {
                    self.do_cancel(ctx);
                }
                if m3_vector_icon_button(ui, "top_clear", M3Icon::Clear, false, MOSSLS.error, vec2(30.0, 28.0), "清空全部工具").clicked() {
                    self.st.tools.clear();
                    self.st.selected = None;
                    self.st.preset_name = "自定义".into();
                    self.mark_dirty(true);
                }
                if ui.available_width() > 160.0 {
                    ui.label(
                        RichText::new(format!("{:.0}%", self.st.strength))
                            .font(FontId::new(11.0, FontFamily::Monospace))
                            .color(MOSSLS.primary),
                    );
                    let (ns, ch, drg, rel) = m3_compact_slider(ui, Id::unique("looks_master_str"), self.st.strength, 0.0, 100.0, 96.0);
                    if ch {
                        self.st.strength = ns;
                        self.mark_dirty(false);
                    }
                    if drg { self.dragging_this_frame = true; }
                    if rel { self.send_preview_now(); }
                    ui.label(RichText::new("强度").font(FontId::new(11.0, FontFamily::Proportional)).color(MOSSLS.on_surface_variant));
                }
            });
        });
    }

    fn draw_looks_rail(&mut self, ui: &mut egui::Ui) {
        let avail = ui.available_rect_before_wrap();
        let (rect, resp) = ui.allocate_exact_size(vec2(26.0, avail.height().max(120.0)), Sense::click());
        let p = ui.painter();
        let bg = if resp.hovered() { MOSSLS.surface_container_high } else { MOSSLS.surface_container };
        p.rect_filled(rect, CornerRadius::same(10), bg);
        let chars = ["L", "O", "O", "K", "S"];
        let fg = if self.st.left_open { MOSSLS.primary } else { MOSSLS.on_surface_variant };
        let start_y = rect.center().y - (chars.len() as f32 * 14.0 + 12.0) * 0.5;
        for (i, ch) in chars.iter().enumerate() {
            p.text(
                pos2(rect.center().x, start_y + i as f32 * 14.0),
                Align2::CENTER_CENTER,
                *ch,
                FontId::new(11.0, font_medium()),
                fg,
            );
        }
        draw_m3_icon(
            p,
            pos2(rect.center().x, start_y + chars.len() as f32 * 14.0 + 4.0),
            12.0,
            if self.st.left_open { M3Icon::ChevronLeft } else { M3Icon::ChevronRight },
            fg,
        );
        if resp.clicked() {
            self.st.left_open = !self.st.left_open;
        }
    }

    fn draw_looks_drawer(&mut self, ui: &mut egui::Ui) {
        let elapsed = self.started_at.elapsed().as_secs_f32();
        let mut new_hover: Option<LookPreset> = None;

        ScrollArea::vertical()
            .id_salt("lk_preset_folders_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                for (gi, &gname) in PRESET_GROUP_NAMES.iter().enumerate() {
                    let is_open = self.open_folders[gi];
                    let presets = chain::group_presets(gi as u8);

                    // Folder header row (borderless tonal hover)
                    let hw = ui.available_width().max(120.0);
                    let (hrect, hresp) = ui.allocate_exact_size(vec2(hw, 30.0), Sense::click());
                    let hp = ui.painter();
                    if hresp.hovered() {
                        hp.rect_filled(hrect, CornerRadius::same(8), MOSSLS.surface_container);
                    }
                    let chev_col = if is_open { MOSSLS.primary } else { MOSSLS.on_surface_variant };
                    draw_m3_icon(
                        hp,
                        pos2(hrect.min.x + 12.0, hrect.center().y),
                        10.0,
                        if is_open { M3Icon::ChevronDown } else { M3Icon::ChevronRight },
                        chev_col,
                    );
                    draw_m3_icon(
                        hp,
                        pos2(hrect.min.x + 28.0, hrect.center().y),
                        13.0,
                        if is_open { M3Icon::FolderOpen } else { M3Icon::Folder },
                        chev_col,
                    );
                    hp.text(
                        pos2(hrect.min.x + 42.0, hrect.center().y - 0.5),
                        Align2::LEFT_CENTER,
                        gname,
                        FontId::new(12.0, font_medium()),
                        if is_open { MOSSLS.on_surface } else { MOSSLS.on_surface_variant },
                    );
                    hp.text(
                        pos2(hrect.max.x - 10.0, hrect.center().y),
                        Align2::RIGHT_CENTER,
                        format!("{}", presets.len()),
                        FontId::new(10.0, FontFamily::Monospace),
                        MOSSLS.on_surface_variant.linear_multiply(0.75),
                    );
                    if hresp.clicked() {
                        self.open_folders[gi] = !self.open_folders[gi];
                        if self.open_folders[gi] {
                            self.thumb_wk.submit(ThumbJob {
                                frame: Arc::clone(&self.frame),
                                group: gi as u8,
                            });
                        }
                    }

                    // Smooth spring folder open/close transition
                    let ft = spring(
                        ui.ctx(),
                        Id::unique(("lk_folder_t", gi)),
                        if self.open_folders[gi] { 1.0 } else { 0.0 },
                        SpringSpec::EMPHASIZED_DECELERATE,
                    )
                    .clamp(0.0, 1.0);

                    if ft > 0.02 {
                        let cols = if self.left_w >= 340.0 { 3usize } else { 2usize };
                        let gap = 8.0;
                        let avail_w = (ui.available_width() - 4.0).max(120.0);
                        let card_w = ((avail_w - gap * (cols as f32 - 1.0)) / cols as f32).max(52.0);
                        let thumb_h = (card_w * 9.0 / 16.0).clamp(40.0, 88.0);
                        let caption_h = 18.0;
                        let row_h = thumb_h + caption_h + 6.0;
                        let rows = presets.len().div_ceil(cols);
                        let full_h = rows as f32 * row_h;

                        let (grect, _) = ui.allocate_exact_size(vec2(avail_w, full_h * ft), Sense::hover());
                        let gp = ui.painter().with_clip_rect(grect.intersect(ui.clip_rect()));

                        for (idx, &preset) in presets.iter().enumerate() {
                            let r_i = idx / cols;
                            let c_i = idx % cols;
                            let x0 = grect.min.x + c_i as f32 * (card_w + gap);
                            let y0 = grect.min.y + r_i as f32 * row_h;
                            let th_rect = Rect::from_min_size(pos2(x0, y0 + 2.0), vec2(card_w, thumb_h));
                            let item_rect = Rect::from_min_size(pos2(x0, y0 + 2.0), vec2(card_w, thumb_h + caption_h));
                            let resp = ui.interact(item_rect, Id::unique(("lk_pr_item", gi, idx)), Sense::click());
                            let is_sel = self.st.preset_name == preset.label_zh();
                            let is_hov = resp.hovered();
                            if is_hov {
                                new_hover = Some(preset);
                            }

                            let press = spring(
                                ui.ctx(),
                                resp.id.with("press"),
                                if resp.is_pointer_button_down_on() { 1.0 } else { 0.0 },
                                SpringSpec::EXPRESSIVE_FAST_SPATIAL,
                            )
                            .clamp(0.0, 1.04);
                            let draw_th = Rect::from_center_size(th_rect.center(), th_rect.size() * (1.0 - 0.03 * press));
                            let cr = CornerRadius::same(10);

                            // Borderless rounded thumbnail (ZERO dark scrim, ZERO outer card box!)
                            gp.rect_filled(draw_th, cr, MOSSLS.surface_container);
                            if let Some(tex) = self.thumb_cache.get(&preset) {
                                let uv = cover_uv(tex.size()[0], tex.size()[1], draw_th);
                                let tint = Color32::WHITE.linear_multiply(ft);
                                gp.image(tex.id(), draw_th, uv, tint);
                            } else {
                                draw_m3_clean_polygon_loader(ui.ctx(), &gp, Id::unique(("lk-pld", preset as u8)), draw_th.center(), 9.0, elapsed, MOSSLS.primary.linear_multiply(ft));
                            }
                            if is_sel || is_hov {
                                gp.rect_stroke(draw_th, cr, Stroke::new(2.0, MOSSLS.primary.linear_multiply(if is_sel { ft } else { ft * 0.72 })), StrokeKind::Outside);
                            }

                            // Clean preset name OUTSIDE / BELOW the thumbnail frame
                            gp.text(
                                pos2(draw_th.min.x + 2.0, draw_th.max.y + 10.0),
                                Align2::LEFT_CENTER,
                                preset.label_zh(),
                                FontId::new(11.0, FontFamily::Proportional),
                                (if is_sel || is_hov { MOSSLS.primary } else { MOSSLS.on_surface }).linear_multiply(ft),
                            );

                            if resp.clicked() {
                                let mut uid = self.st.next_uid;
                                self.st.tools = chain::preset_to_tool_chain(preset, &mut uid);
                                self.st.next_uid = uid;
                                self.st.preset_name = preset.label_zh().to_string();
                                self.st.selected = if self.st.tools.is_empty() { None } else { Some(0) };
                                self.st.right_tools_open = false;
                                self.hovered_preset = None;
                                self.last_rendered_hover = None;
                                self.mark_dirty(true);
                            }
                        }
                    }
                }
            });

        self.hovered_preset = new_hover;
    }

    fn draw_bottom_chain(&mut self, ui: &mut egui::Ui) {
        let mut action: Option<ChainAction> = None;
        let card_h = (self.chain_h - 22.0).clamp(54.0, 126.0);
        let card_w = (card_h * 1.24).clamp(76.0, 118.0);
        let glyph_h = (card_h - 28.0).clamp(30.0, 80.0);

        ScrollArea::horizontal()
            .id_salt("lk_chain_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;

                    Frame::NONE
                        .fill(MOSSLS.surface_container)
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin::symmetric(9, 5))
                        .show(ui, |ui| {
                            ui.label(RichText::new("IN").font(FontId::new(11.0, font_medium())).color(MOSSLS.on_surface_variant));
                        });
                    let (ar, _) = ui.allocate_exact_size(vec2(10.0, 14.0), Sense::hover());
                    draw_m3_icon(
                        ui.painter(),
                        ar.center(),
                        9.0,
                        M3Icon::ChevronRight,
                        MOSSLS.on_surface_variant.linear_multiply(0.65),
                    );

                    let total = self.st.tools.len();
                    let mut card_centers: Vec<f32> = Vec::with_capacity(total);
                    let pointer_x = ui.input(|i| i.pointer.interact_pos().map(|p| p.x));

                    for (idx, tool) in self.st.tools.iter().enumerate() {
                        let selected = self.st.selected == Some(idx) && !self.st.right_tools_open;
                        let is_dragging = self.dragging_chain == Some(idx);
                        let (rect, resp) = ui.allocate_exact_size(vec2(card_w, card_h), Sense::click_and_drag());
                        card_centers.push(rect.center().x);

                        if resp.drag_started() {
                            self.dragging_chain = Some(idx);
                            self.st.selected = Some(idx);
                            self.st.right_tools_open = false;
                        }
                        if is_dragging {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                        }

                        let lift = if is_dragging { -4.0 } else { 0.0 };
                        let press = spring(
                            ui.ctx(),
                            resp.id.with("press"),
                            if resp.is_pointer_button_down_on() { 1.0 } else { 0.0 },
                            SpringSpec::EXPRESSIVE_FAST_SPATIAL,
                        )
                        .clamp(0.0, 1.04);
                        let draw = Rect::from_center_size(
                            rect.center() + vec2(0.0, lift),
                            rect.size() * (if is_dragging { 1.04 } else { 1.0 - 0.025 * press }),
                        );
                        let p = ui.painter();
                        let cr = CornerRadius::same(12);
                        let bg = if is_dragging || selected {
                            MOSSLS.surface_container_high
                        } else {
                            MOSSLS.surface_container
                        };
                        p.rect_filled(draw, cr, bg);

                        // Symbolic live-reactive visual glyph (zero colored top accent bar!)
                        let glyph_rect = Rect::from_min_max(
                            pos2(draw.min.x + 6.0, draw.min.y + 6.0),
                            pos2(draw.max.x - 6.0, draw.min.y + 6.0 + glyph_h),
                        );
                        draw_tool_visual_glyph(p, glyph_rect, tool.kind, Some(tool), tool.enabled);

                        // Compact vector Eye & Delete icons on hover/selected
                        let eye_r = Rect::from_center_size(pos2(glyph_rect.min.x + 10.0, glyph_rect.min.y + 10.0), vec2(18.0, 18.0));
                        let del_r = Rect::from_center_size(pos2(glyph_rect.max.x - 10.0, glyph_rect.min.y + 10.0), vec2(18.0, 18.0));
                        let show_ctrl = resp.hovered() || selected || !tool.enabled;
                        if show_ctrl {
                            p.circle_filled(eye_r.center(), 8.0, Color32::from_rgba_unmultiplied(14, 17, 22, 200));
                            draw_m3_icon(
                                p,
                                eye_r.center(),
                                10.5,
                                if tool.enabled { M3Icon::EyeOpen } else { M3Icon::EyeClosed },
                                if tool.enabled { MOSSLS.tertiary } else { MOSSLS.on_surface_variant },
                            );
                        }
                        if resp.hovered() || selected {
                            p.circle_filled(del_r.center(), 8.0, Color32::from_rgba_unmultiplied(14, 17, 22, 200));
                            draw_m3_icon(p, del_r.center(), 9.0, M3Icon::Delete, MOSSLS.error);
                        }

                        // Name cleanly below glyph
                        p.text(
                            pos2(draw.center().x, draw.max.y - 12.0),
                            Align2::CENTER_CENTER,
                            tool.kind.short_label(),
                            FontId::new(11.0, font_medium()),
                            if tool.enabled { MOSSLS.on_surface } else { MOSSLS.on_surface_variant },
                        );

                        if selected || is_dragging {
                            p.rect_stroke(draw, cr, Stroke::new(2.0, MOSSLS.primary), StrokeKind::Inside);
                        } else if resp.hovered() {
                            p.rect_filled(draw, cr, MOSSLS.on_surface.linear_multiply(0.05));
                        }

                        if resp.clicked() {
                            if let Some(pos) = resp.interact_pointer_pos() {
                                if show_ctrl && eye_r.contains(pos) {
                                    action = Some(ChainAction::Toggle(idx));
                                } else if (resp.hovered() || selected) && del_r.contains(pos) {
                                    action = Some(ChainAction::Delete(idx));
                                } else {
                                    action = Some(ChainAction::Select(idx));
                                }
                            }
                        }

                        let (ar, _) = ui.allocate_exact_size(vec2(10.0, 14.0), Sense::hover());
                        draw_m3_icon(
                            ui.painter(),
                            ar.center(),
                            9.0,
                            M3Icon::ChevronRight,
                            MOSSLS.on_surface_variant.linear_multiply(0.55),
                        );
                    }

                    // Live drag-to-reorder when crossing neighbor centers
                    if let Some(drag_i) = self.dragging_chain {
                        if ui.input(|i| i.pointer.any_down()) {
                            if let Some(px) = pointer_x {
                                if drag_i > 0 && px < card_centers[drag_i - 1] {
                                    action = Some(ChainAction::Move(drag_i, drag_i - 1));
                                    self.dragging_chain = Some(drag_i - 1);
                                } else if drag_i + 1 < card_centers.len() && px > card_centers[drag_i + 1] {
                                    action = Some(ChainAction::Move(drag_i, drag_i + 1));
                                    self.dragging_chain = Some(drag_i + 1);
                                }
                            }
                        } else {
                            self.dragging_chain = None;
                        }
                    }

                    // + 添加工具 card
                    let (add_r, add_resp) = ui.allocate_exact_size(vec2(66.0, card_h), Sense::click());
                    let p = ui.painter();
                    let bg = if add_resp.hovered() { MOSSLS.primary_container } else { MOSSLS.surface_container };
                    p.rect_filled(add_r, CornerRadius::same(12), bg);
                    draw_m3_icon(p, add_r.center() + vec2(0.0, -7.0), 16.0, M3Icon::Plus, MOSSLS.primary);
                    p.text(add_r.center() + vec2(0.0, 12.0), Align2::CENTER_CENTER, "添加", FontId::new(11.0, font_medium()), MOSSLS.primary);
                    if add_resp.clicked() {
                        self.st.right_tools_open = true;
                    }

                    let (ar, _) = ui.allocate_exact_size(vec2(10.0, 14.0), Sense::hover());
                    draw_m3_icon(
                        ui.painter(),
                        ar.center(),
                        9.0,
                        M3Icon::ChevronRight,
                        MOSSLS.on_surface_variant.linear_multiply(0.65),
                    );
                    Frame::NONE
                        .fill(MOSSLS.surface_container)
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin::symmetric(9, 5))
                        .show(ui, |ui| {
                            ui.label(RichText::new("OUT").font(FontId::new(11.0, font_medium())).color(MOSSLS.tertiary));
                        });
                });
            });

        if let Some(act) = action {
            match act {
                ChainAction::Select(i) => {
                    self.st.selected = Some(i);
                    self.st.right_tools_open = false;
                }
                ChainAction::Toggle(i) => {
                    if let Some(t) = self.st.tools.get_mut(i) {
                        t.enabled = !t.enabled;
                        self.mark_dirty(true);
                    }
                }
                ChainAction::Delete(i) => {
                    if i < self.st.tools.len() {
                        self.st.tools.remove(i);
                        self.st.selected = if self.st.tools.is_empty() {
                            None
                        } else {
                            Some(i.min(self.st.tools.len() - 1))
                        };
                        self.mark_dirty(true);
                    }
                }
                ChainAction::Move(from, to) => {
                    if from < self.st.tools.len() && to < self.st.tools.len() {
                        self.st.tools.swap(from, to);
                        self.st.selected = Some(to);
                        self.mark_dirty(true);
                    }
                }
            }
        }
    }

    fn draw_right_panel(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let mode_idx = if self.st.right_tools_open || self.st.selected.is_none() { 1 } else { 0 };
        if let Some(sw) = m3_sliding_tabs(ui, Id::unique("lk_right_mode"), &["工具属性", "工具库"], mode_idx, MOSSLS.primary, 32.0) {
            if sw == 1 {
                self.st.right_tools_open = true;
            } else if self.st.selected.is_some() {
                self.st.right_tools_open = false;
            }
        }
        ui.add_space(10.0);

        let dir = if mode_idx == 1 { 1.0 } else { -1.0 };
        let (alpha, x_off) = m3_transition_alpha_slide(ctx, Id::unique("lk_right_trans"), mode_idx as u64, dir);
        ui.set_opacity(alpha);
        let content_rect = ui.available_rect_before_wrap();
        ui.scope_builder(egui::UiBuilder::new().max_rect(content_rect.translate(vec2(x_off, 0.0))), |ui| {
            if self.st.right_tools_open || self.st.selected.is_none() {
                self.draw_tools_library(ui);
            } else {
                self.draw_tool_inspector(ui, ctx);
            }
        });
    }

    fn draw_tools_library(&mut self, ui: &mut egui::Ui) {
        if let Some(new_s) = m3_sliding_tabs(ui, Id::unique("lk_stage_tabs"), &TOOL_STAGE_NAMES, self.st.tool_group as usize, MOSSLS.primary, 30.0) {
            self.st.tool_group = new_s as u8;
        }
        ui.add_space(10.0);

        let (alpha, x_off) = m3_transition_alpha_slide(ui.ctx(), Id::unique("lk_stage_trans"), self.st.tool_group as u64, 1.0);
        ui.set_opacity(alpha);
        let list_rect = ui.available_rect_before_wrap();
        ui.scope_builder(egui::UiBuilder::new().max_rect(list_rect.translate(vec2(x_off, 0.0))), |ui| {
            ScrollArea::vertical()
                .id_salt("lk_tool_lib_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 3.0;
                    let kinds = ToolKind::tools_in_stage(self.st.tool_group);
                    for (idx, &kind) in kinds.iter().enumerate() {
                        let w = (ui.available_width() - 2.0).max(180.0);
                        let (rect, resp) = ui.allocate_exact_size(vec2(w, 64.0), Sense::click());
                        let press = spring(
                            ui.ctx(),
                            resp.id.with("press"),
                            if resp.is_pointer_button_down_on() { 1.0 } else { 0.0 },
                            SpringSpec::EXPRESSIVE_FAST_SPATIAL,
                        )
                        .clamp(0.0, 1.04);
                        let draw = Rect::from_center_size(rect.center(), rect.size() * (1.0 - 0.025 * press));
                        let p = ui.painter().with_clip_rect(ui.clip_rect());
                        let cr = segmented_card_corners(idx, kinds.len());
                        let bg = if resp.hovered() {
                            m3_ui::M3Scheme::state_layer(MOSSLS.surface_container, MOSSLS.on_surface, 0.06)
                        } else {
                            MOSSLS.surface_container
                        };
                        p.rect_filled(draw, cr, bg);

                        // Symbolic visual diagram (zero colored left accent bar!)
                        let glyph_rect = Rect::from_min_size(pos2(draw.min.x + 8.0, draw.min.y + 8.0), vec2(74.0, 48.0));
                        draw_tool_visual_glyph(&p, glyph_rect, kind, None, true);

                        p.text(
                            pos2(glyph_rect.max.x + 12.0, draw.min.y + 22.0),
                            Align2::LEFT_CENTER,
                            kind.label_zh(),
                            FontId::new(13.0, font_medium()),
                            MOSSLS.on_surface,
                        );
                        p.text(
                            pos2(glyph_rect.max.x + 12.0, draw.min.y + 42.0),
                            Align2::LEFT_CENTER,
                            kind.subtitle_zh(),
                            FontId::new(11.0, FontFamily::Proportional),
                            MOSSLS.on_surface_variant,
                        );

                        let add_c = pos2(draw.max.x - 18.0, draw.center().y);
                        p.circle_filled(add_c, 11.0, if resp.hovered() { MOSSLS.primary } else { MOSSLS.surface_container_high });
                        draw_m3_icon(&p, add_c, 10.5, M3Icon::Plus, if resp.hovered() { MOSSLS.on_primary } else { MOSSLS.primary });

                        if resp.clicked() {
                            let uid = self.st.next_uid;
                            self.st.next_uid = self.st.next_uid.saturating_add(1);
                            self.st.tools.push(ToolInstance::new(uid, kind));
                            self.st.selected = Some(self.st.tools.len() - 1);
                            self.st.right_tools_open = false;
                            self.mark_dirty(true);
                        }
                    }
                });
        });
    }

    fn draw_tool_inspector(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let Some(sel_idx) = self.st.selected else { return };
        if sel_idx >= self.st.tools.len() { return; }
        let kind = self.st.tools[sel_idx].kind;
        let enabled = self.st.tools[sel_idx].enabled;

        let mut delete_sel = false;
        let mut reset_sel = false;
        let mut toggle_sel = false;
        let mut changed_slider = false;
        let mut flushed = false;

        // Clean Inspector Header (NO colored dot next to title, crisp vector icons!)
        Frame::NONE
            .fill(MOSSLS.surface_container)
            .corner_radius(CornerRadius::same(14))
            .inner_margin(Margin::symmetric(12, 10))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(kind.label_zh()).font(FontId::new(14.0, font_medium())).color(MOSSLS.on_surface));
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        if m3_vector_icon_button(ui, "insp_del", M3Icon::Delete, false, MOSSLS.error, vec2(26.0, 26.0), "删除工具").clicked() {
                            delete_sel = true;
                        }
                        if m3_vector_icon_button(ui, "insp_rst", M3Icon::Reset, false, MOSSLS.on_surface, vec2(26.0, 26.0), "重置参数").clicked() {
                            reset_sel = true;
                        }
                        if m3_vector_icon_button(
                            ui,
                            "insp_on",
                            if enabled { M3Icon::EyeOpen } else { M3Icon::EyeClosed },
                            enabled,
                            MOSSLS.tertiary,
                            vec2(26.0, 26.0),
                            if enabled { "禁用工具" } else { "启用工具" },
                        )
                        .clicked()
                        {
                            toggle_sel = true;
                        }
                    });
                });
                ui.add_space(2.0);
                ui.label(RichText::new(kind.subtitle_zh()).font(FontId::new(11.0, FontFamily::Proportional)).color(MOSSLS.on_surface_variant));
            });
        ui.add_space(8.0);

        ScrollArea::vertical()
            .id_salt("lk_insp_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if kind == ToolKind::Colorista3Way {
                    let wheel_tex = self.ensure_wheel_disk_tex(ctx);
                    Frame::NONE
                        .fill(MOSSLS.surface_container)
                        .corner_radius(CornerRadius::same(16))
                        .inner_margin(Margin::same(10))
                        .show(ui, |ui| {
                            let tool = &mut self.st.tools[sel_idx];
                            let (ch, drg, rel) = draw_3way_wheels_panel(ui, wheel_tex, tool, &mut self.active_wheel_drag);
                            if ch { changed_slider = true; }
                            if drg { self.dragging_this_frame = true; }
                            if rel { flushed = true; }
                        });
                } else {
                    if kind == ToolKind::FilmCurve {
                        Frame::NONE
                            .fill(MOSSLS.surface_container)
                            .corner_radius(CornerRadius::same(16))
                            .inner_margin(Margin::same(10))
                            .show(ui, |ui| {
                                let tool = &mut self.st.tools[sel_idx];
                                let (ch, drg, rel) = draw_film_curve_widget(ui, tool, &mut self.active_curve_drag);
                                if ch { changed_slider = true; }
                                if drg { self.dragging_this_frame = true; }
                                if rel { flushed = true; }
                            });
                        ui.add_space(8.0);
                    }
                    let specs = chain::tool_sliders(kind);
                    ui.spacing_mut().item_spacing.y = 3.0;
                    for (si, spec) in specs.iter().enumerate() {
                        let val = self.st.tools[sel_idx].val(spec.idx);
                        let cr = segmented_card_corners(si, specs.len());
                        Frame::NONE
                            .fill(MOSSLS.surface_container)
                            .corner_radius(cr)
                            .inner_margin(Margin::symmetric(12, 10))
                            .show(ui, |ui| {
                                let (new_v, ch, drg, rel) = m3_expressive_slider(
                                    ui,
                                    spec.label,
                                    val,
                                    spec.min,
                                    spec.max,
                                    spec.def,
                                    spec.decimals as usize,
                                    spec.left,
                                    spec.right,
                                    spec.is_hue,
                                );
                                if ch {
                                    self.st.tools[sel_idx].set_val(spec.idx, new_v);
                                    changed_slider = true;
                                }
                                if drg { self.dragging_this_frame = true; }
                                if rel { flushed = true; }
                            });
                    }
                }
            });

        if delete_sel {
            self.st.tools.remove(sel_idx);
            self.st.selected = if self.st.tools.is_empty() { None } else { Some(sel_idx.min(self.st.tools.len() - 1)) };
            self.mark_dirty(true);
        } else if reset_sel {
            self.st.tools[sel_idx].reset();
            self.mark_dirty(true);
        } else if toggle_sel {
            self.st.tools[sel_idx].enabled = !self.st.tools[sel_idx].enabled;
            self.mark_dirty(true);
        } else if changed_slider {
            self.mark_dirty(false);
            if flushed { self.send_preview_now(); }
        } else if flushed {
            self.send_preview_now();
        }
    }

    fn draw_center_viewport(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        self.ensure_orig_tex_fallback(ctx);
        let scope_t = spring(ctx, Id::unique("lk_scope_open"), if self.st.scopes { 1.0 } else { 0.0 }, SpringSpec::EMPHASIZED_DECELERATE).clamp(0.0, 1.0);
        let cur_scope_h = self.scope_h * scope_t;
        let avail = ui.available_size();
        let vp_h = (avail.y - cur_scope_h - 24.0 - if scope_t > 0.01 { 8.0 } else { 0.0 }).max(160.0);
        let vp_w = avail.x.max(220.0);
        let (outer, resp) = ui.allocate_exact_size(vec2(vp_w, vp_h), Sense::click_and_drag());

        let p = ui.painter();
        p.rect_filled(outer, CornerRadius::same(16), MOSSLS.surface_container_lowest);

        let aspect = self.frame.width.max(1) as f32 / self.frame.height.max(1) as f32;
        let pad = 14.0;
        let max_w = (outer.width() - pad * 2.0).max(64.0);
        let max_h = (outer.height() - pad * 2.0).max(64.0);
        let (iw, ih) = if max_w / max_h > aspect { (max_h * aspect, max_h) } else { (max_w, max_w / aspect) };
        let img_rect = Rect::from_center_size(outer.center(), vec2(iw, ih));

        let ppp = ctx.pixels_per_point().clamp(1.0, 2.0);
        let desired_edge = ((iw.max(ih) * ppp).round() as usize).clamp(320, 1600);
        if desired_edge.abs_diff(self.last_vp_edge) > 64 {
            self.last_vp_edge = desired_edge;
            self.render_dirty = true;
        }

        let hold_before = ctx.input(|i| i.key_down(egui::Key::Space));
        let wipe_on = self.st.wipe_on && !hold_before;

        if wipe_on && (resp.dragged() || resp.clicked()) {
            if let Some(pos) = resp.interact_pointer_pos() {
                self.st.wipe_x = ((pos.x - img_rect.min.x) / img_rect.width().max(1.0)).clamp(0.03, 0.97);
            }
        }

        if let Some(orig) = &self.orig_tex {
            if hold_before {
                p.image(orig.id(), img_rect, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE);
            } else if wipe_on {
                let split_x = img_rect.min.x + img_rect.width() * self.st.wipe_x;
                let left_rect = Rect::from_min_max(img_rect.min, pos2(split_x, img_rect.max.y));
                let right_rect = Rect::from_min_max(pos2(split_x, img_rect.min.y), img_rect.max);
                p.image(orig.id(), left_rect, Rect::from_min_max(Pos2::ZERO, pos2(self.st.wipe_x, 1.0)), Color32::WHITE);
                if let Some(graded) = &self.graded_tex {
                    p.image(graded.id(), right_rect, Rect::from_min_max(pos2(self.st.wipe_x, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                }
                p.line_segment([pos2(split_x, img_rect.min.y), pos2(split_x, img_rect.max.y)], Stroke::new(1.5, MOSSLS.on_surface));
                let tri = vec![
                    pos2(split_x, img_rect.max.y + 2.0),
                    pos2(split_x - 5.5, img_rect.max.y + 11.0),
                    pos2(split_x + 5.5, img_rect.max.y + 11.0),
                ];
                p.add(Shape::convex_polygon(tri, MOSSLS.primary, Stroke::NONE));
            } else if let Some(graded) = &self.graded_tex {
                p.image(graded.id(), img_rect, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE);
            }
        }
        p.rect_stroke(img_rect, CornerRadius::ZERO, Stroke::new(1.0, MOSSLS.outline_variant), StrokeKind::Outside);

        ui.horizontal(|ui| {
            let status_txt = if let Some(hp) = self.hovered_preset {
                format!("预览: {}", hp.label_zh())
            } else if hold_before {
                "原片对比中 (Space)".to_string()
            } else {
                "原片 BEFORE".to_string()
            };
            ui.label(
                RichText::new(status_txt)
                    .font(FontId::new(11.0, FontFamily::Proportional))
                    .color(if self.hovered_preset.is_some() { MOSSLS.primary } else { MOSSLS.on_surface_variant }),
            );
            if !self.last_status.is_empty() {
                ui.label(RichText::new(&self.last_status).font(FontId::new(11.0, FontFamily::Proportional)).color(MOSSLS.error));
            }
            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new("效果 AFTER · 按住 Space 对比原片")
                        .font(FontId::new(11.0, FontFamily::Proportional))
                        .color(MOSSLS.primary),
                );
            });
        });

        // 3-Scope Panel (Luma Waveform + RGB Parade + Circular Vectorscope) with draggable top handle
        if scope_t > 0.01 {
            if scope_t > 0.95 {
                m3_resize_handle_h(ui, Id::unique("lk_scope_resize"), &mut self.scope_h, 88.0, 260.0, true);
            }
            let (srect, _) = ui.allocate_exact_size(vec2(vp_w, cur_scope_h), Sense::hover());
            let sp = ui.painter().with_clip_rect(srect);
            sp.rect_filled(srect, CornerRadius::same(14), MOSSLS.surface_container_low);
            let inner = srect.shrink2(vec2(10.0, 8.0));
            if let Some(stex) = &self.scope_tex {
                sp.image(stex.id(), inner, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE);
            }

            // Crisp vector overlay for the 3 scope labels & Circular Vectorscope graticule targets
            let cw = inner.width() * (172.0 / 540.0);
            let px0 = inner.min.x + inner.width() * (184.0 / 540.0);
            let vx0 = inner.min.x + inner.width() * (368.0 / 540.0);
            sp.text(pos2(inner.min.x + 6.0, inner.min.y + 4.0), Align2::LEFT_TOP, "LUMA", FontId::new(10.0, FontFamily::Monospace), MOSSLS.primary);
            sp.text(pos2(px0 + 6.0, inner.min.y + 4.0), Align2::LEFT_TOP, "RGB PARADE", FontId::new(10.0, FontFamily::Monospace), MOSSLS.secondary);
            sp.text(pos2(vx0 + 6.0, inner.min.y + 4.0), Align2::LEFT_TOP, "VECTORSCOPE", FontId::new(10.0, FontFamily::Monospace), MOSSLS.tertiary);

            let vcx = vx0 + cw * 0.5;
            let vcy = inner.center().y;
            let vrad = (inner.height() * 0.44).min(cw * 0.44);
            // 123° skin-tone I-line
            let skin_ang = 123.0_f32.to_radians();
            sp.line_segment(
                [pos2(vcx, vcy), pos2(vcx + skin_ang.cos() * vrad, vcy - skin_ang.sin() * vrad)],
                Stroke::new(1.0, Color32::from_rgba_unmultiplied(245, 178, 92, 180)),
            );
            // R / Mg / B / Cy / G / Yl target dots (75% sat Rec.709 angles)
            let targets: [([f32; 3], Color32); 6] = [
                ([1.0, 0.0, 0.0], Color32::from_rgb(255, 82, 82)),
                ([1.0, 0.0, 1.0], Color32::from_rgb(235, 92, 235)),
                ([0.0, 0.0, 1.0], Color32::from_rgb(92, 148, 255)),
                ([0.0, 1.0, 1.0], Color32::from_rgb(76, 232, 236)),
                ([0.0, 1.0, 0.0], Color32::from_rgb(92, 238, 138)),
                ([1.0, 1.0, 0.0], Color32::from_rgb(245, 224, 82)),
            ];
            for ([r, g, b], col) in targets {
                let cb = -0.114_572 * r - 0.385_428 * g + 0.5 * b;
                let cr = 0.5 * r - 0.454_153 * g - 0.045_847 * b;
                let pt = pos2(vcx + cb * vrad * 1.44, vcy - cr * vrad * 1.44);
                sp.circle_filled(pt, 2.5, col.linear_multiply(0.85));
            }
        }
    }
}

impl eframe::App for LooksEditorApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.dragging_this_frame = false;

        self.poll_ipc(&ctx);
        self.poll_workers(&ctx);

        let esc = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        let commit_key = ctx.input(|i| (i.modifiers.command || i.modifiers.ctrl) && i.key_pressed(egui::Key::Enter));
        if commit_key {
            self.do_commit(&ctx);
        } else if esc && ctx.memory(|m| m.focused()).is_none() {
            self.do_cancel(&ctx);
        }
        if ctx.input(|i| i.viewport().close_requested()) && !self.exit_sent {
            self.exit_sent = true;
            if self.modified {
                self.client.send(EditorToHost::Commit { set_params: self.state_update() });
            }
            self.client.send(EditorToHost::Closed {});
            self.client.flush_on_exit();
        }

        // Top App Bar
        egui::Panel::top("looks_top")
            .exact_size(48.0)
            .resizable(false)
            .frame(Frame::NONE.fill(MOSSLS.surface_container_low).inner_margin(Margin::symmetric(12, 0)))
            .show(ui, |ui| self.draw_top_bar(ui, &ctx));

        // Bottom Resizable Toolchain Dock
        egui::Panel::bottom("looks_chain")
            .exact_size(self.chain_h)
            .resizable(false)
            .frame(Frame::NONE.fill(MOSSLS.surface_container_low).inner_margin(Margin::symmetric(12, 6)))
            .show(ui, |ui| {
                m3_resize_handle_h(ui, Id::unique("lk_chain_resize"), &mut self.chain_h, 78.0, 156.0, true);
                self.draw_bottom_chain(ui);
            });

        // Far-left vertical LOOKS drawer handle rail
        egui::Panel::left("looks_rail")
            .exact_size(34.0)
            .resizable(false)
            .frame(Frame::NONE.fill(MOSSLS.surface).inner_margin(Margin::symmetric(4, 8)))
            .show(ui, |ui| self.draw_looks_rail(ui));

        // Animated collapsible + resizable LOOKS folder drawer
        let left_t = spring(
            &ctx,
            Id::unique("lk_drawer_t"),
            if self.st.left_open { 1.0 } else { 0.0 },
            SpringSpec { damping: 0.94, stiffness: 240.0 },
        )
        .clamp(0.0, 1.0);
        let drawer_w = self.left_w * left_t;
        if drawer_w > 4.0 {
            egui::Panel::left("looks_left")
                .exact_size(drawer_w)
                .resizable(false)
                .frame(Frame::NONE.fill(MOSSLS.surface_container_low).inner_margin(Margin::same(10)))
                .show(ui, |ui| {
                    ui.set_clip_rect(ui.max_rect());
                    if left_t > 0.35 {
                        ui.set_opacity(((left_t - 0.35) / 0.65).clamp(0.0, 1.0));
                        self.draw_looks_drawer(ui);
                    }
                });
            if left_t > 0.95 {
                egui::Panel::left("looks_left_resizer")
                    .exact_size(6.0)
                    .resizable(false)
                    .frame(Frame::NONE.fill(MOSSLS.surface))
                    .show(ui, |ui| {
                        m3_resize_handle_v(ui, Id::unique("lk_left_resize"), &mut self.left_w, 190.0, 460.0, false);
                    });
            }
        }

        // Right Dual-Mode Inspector / Tools Library + resize handle
        egui::Panel::right("looks_right")
            .exact_size(self.right_w)
            .resizable(false)
            .frame(Frame::NONE.fill(MOSSLS.surface_container_low).inner_margin(Margin::same(12)))
            .show(ui, |ui| self.draw_right_panel(ui, &ctx));
        egui::Panel::right("looks_right_resizer")
            .exact_size(6.0)
            .resizable(false)
            .frame(Frame::NONE.fill(MOSSLS.surface))
            .show(ui, |ui| {
                m3_resize_handle_v(ui, Id::unique("lk_right_resize"), &mut self.right_w, 260.0, 520.0, true);
            });

        // Center Cinema Viewport
        egui::CentralPanel::default()
            .frame(Frame::NONE.fill(MOSSLS.surface).inner_margin(Margin::same(12)))
            .show(ui, |ui| self.draw_center_viewport(ui, &ctx));

        // Adaptive drag -> crisp idle full-res render
        if self.last_drag_state && !self.dragging_this_frame {
            self.render_dirty = true;
            self.send_preview_now();
        }
        self.last_drag_state = self.dragging_this_frame;

        // Live Hover Preview trigger (without mutating self.st.tools!)
        if self.hovered_preset != self.last_rendered_hover {
            self.last_rendered_hover = self.hovered_preset;
            self.render_dirty = true;
        }

        if self.render_dirty || self.last_submitted_gen == 0 {
            self.render_dirty = false;
            self.render_gen = self.render_gen.wrapping_add(1);
            self.last_submitted_gen = self.render_gen;
            let (tools_to_render, eff_strength) = if let Some(hp) = self.hovered_preset {
                let mut uid = 9000u32;
                (chain::preset_to_tool_chain(hp, &mut uid), 100.0)
            } else {
                (self.st.tools.clone(), self.st.strength)
            };
            let max_edge = if self.dragging_this_frame {
                420
            } else if self.hovered_preset.is_some() {
                960
            } else {
                self.last_vp_edge.clamp(320, 1600)
            };
            self.render_wk.submit(RenderJob {
                frame: Arc::clone(&self.frame),
                tools: tools_to_render,
                strength: eff_strength,
                time: self.time,
                max_edge,
                compute_scopes: self.st.scopes,
                gen: self.render_gen,
            });
        }

        if self.pending_preview {
            let elapsed = self.last_preview_sent.elapsed();
            if elapsed >= PREVIEW_THROTTLE {
                self.send_preview_now();
            } else {
                ctx.request_repaint_after(PREVIEW_THROTTLE - elapsed);
            }
        }
    }
}

enum ChainAction {
    Select(usize),
    Toggle(usize),
    Delete(usize),
    Move(usize, usize),
}

// --- Color Wheels & Free X+Y Fritsch-Carlson FilmCurve ---

fn draw_3way_wheels_panel(
    ui: &mut egui::Ui,
    wheel_tex: egui::TextureId,
    tool: &mut ToolInstance,
    active_drag: &mut Option<(usize, bool)>,
) -> (bool, bool, bool) {
    let mut changed = false;
    let mut dragging = false;
    let mut released = false;

    let avail_w = ui.available_width().max(220.0);
    let max_by_w = (avail_w - 16.0) * 0.25;
    let ring_out = max_by_w.clamp(46.0, 68.0);
    let ring_in = ring_out - 8.5;
    let disk_r = ring_in - 3.5;
    let span_x = ring_out + 5.0;
    let total_h = (ring_out * 4.0 + 96.0).max(296.0);
    let (area, resp) = ui.allocate_exact_size(vec2(avail_w, total_h), Sense::click_and_drag());

    let top_y = area.min.y + 24.0 + ring_out;
    let bot_y = top_y + ring_out * 2.0 + 38.0;
    let cx = area.center().x;

    let centers = [
        pos2(cx - span_x, bot_y), // Lift
        pos2(cx, top_y),          // Gamma
        pos2(cx + span_x, bot_y), // Gain
    ];
    let labels = ["阴影 Lift", "中间调 Gamma", "高光 Gain"];

    if resp.double_clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            for (i, &c) in centers.iter().enumerate() {
                if (pos - c).length() <= ring_out + 6.0 {
                    let b = i * 3;
                    tool.set_val(b, 0.5);
                    tool.set_val(b + 1, 0.5);
                    tool.set_val(b + 2, 0.5);
                    changed = true;
                    released = true;
                    break;
                }
            }
        }
    }
    if resp.drag_started() || (resp.clicked() && active_drag.is_none()) {
        if let Some(pos) = resp.interact_pointer_pos() {
            for (i, &c) in centers.iter().enumerate() {
                let d = (pos - c).length();
                if d <= ring_out + 6.0 {
                    *active_drag = Some((i, d > ring_in - 2.0));
                    break;
                }
            }
        }
    }
    if let Some((i, is_ring)) = *active_drag {
        if resp.dragged() || resp.clicked() {
            if let Some(pos) = resp.interact_pointer_pos() {
                let c = centers[i];
                let b = i * 3;
                let rgb = [tool.val(b), tool.val(b + 1), tool.val(b + 2)];
                let (wx, wy, lum) = rgb_to_wheel_xy(rgb);
                let new_rgb = if is_ring {
                    wheel_xy_to_rgb(wx, wy, pos_to_luma(pos.x, pos.y, c.x, c.y))
                } else {
                    wheel_xy_to_rgb((pos.x - c.x) / disk_r, (pos.y - c.y) / disk_r, lum)
                };
                tool.set_val(b, new_rgb[0]);
                tool.set_val(b + 1, new_rgb[1]);
                tool.set_val(b + 2, new_rgb[2]);
                changed = true;
                if resp.dragged() { dragging = true; }
            }
        }
        if resp.drag_stopped() {
            *active_drag = None;
            released = true;
        }
    }

    let p = ui.painter();
    for i in 0..3 {
        let c = centers[i];
        let b = i * 3;
        let rgb = [tool.val(b), tool.val(b + 1), tool.val(b + 2)];
        let (wx, wy, lum) = rgb_to_wheel_xy(rgb);
        let rm = (ring_out + ring_in) * 0.5;
        p.circle_stroke(c, rm, Stroke::new(ring_out - ring_in, MOSSLS.surface_container_highest));

        let a_zero = -PI * 0.5;
        let a_val = luma_to_ring_ang(lum);
        let pts: Vec<Pos2> = (0..=24)
            .map(|s| {
                let a = a_zero + (a_val - a_zero) * (s as f32 / 24.0);
                pos2(c.x + a.cos() * rm, c.y + a.sin() * rm)
            })
            .collect();
        if pts.len() >= 2 {
            p.add(Shape::line(pts, Stroke::new(ring_out - ring_in - 2.0, MOSSLS.primary)));
        }

        let drect = Rect::from_center_size(c, Vec2::splat(disk_r * 2.0));
        p.image(wheel_tex, drect, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE);
        p.line_segment([pos2(c.x - 6.0, c.y), pos2(c.x + 6.0, c.y)], Stroke::new(1.0, Color32::from_rgba_unmultiplied(234, 238, 245, 90)));
        p.line_segment([pos2(c.x, c.y - 6.0), pos2(c.x, c.y + 6.0)], Stroke::new(1.0, Color32::from_rgba_unmultiplied(234, 238, 245, 90)));

        let rk = pos2(c.x + a_val.cos() * rm, c.y + a_val.sin() * rm);
        p.circle_filled(rk, 4.5, MOSSLS.on_surface);

        let pk = pos2(c.x + wx * disk_r * 0.92, c.y + wy * disk_r * 0.92);
        p.line_segment([c, pk], Stroke::new(1.0, Color32::from_rgba_unmultiplied(234, 238, 245, 110)));
        p.circle_filled(pk, 6.0, Color32::from_rgb((rgb[0] * 255.0) as u8, (rgb[1] * 255.0) as u8, (rgb[2] * 255.0) as u8));
        p.circle_stroke(pk, 6.0, Stroke::new(1.8, MOSSLS.on_surface));

        let label_y = if i == 1 { c.y - ring_out - 14.0 } else { c.y + ring_out + 12.0 };
        p.text(pos2(c.x, label_y), Align2::CENTER_CENTER, labels[i], FontId::new(11.0, font_medium()), MOSSLS.on_surface);
        let lum_i = ((lum - 0.5) * 200.0).round() as i32;
        let lum_y = if i == 1 { c.y + ring_out + 12.0 } else { c.y + ring_out + 26.0 };
        p.text(pos2(c.x, lum_y), Align2::CENTER_CENTER, format!("{lum_i:+}"), FontId::new(11.0, FontFamily::Monospace), if lum_i == 0 { MOSSLS.on_surface_variant } else { MOSSLS.primary });
    }
    ui.add_space(4.0);
    ui.label(RichText::new("拖盘调色 · 外环调明暗 · 双击归零").font(FontId::new(11.0, FontFamily::Proportional)).color(MOSSLS.on_surface_variant));
    (changed, dragging, released)
}

fn draw_film_curve_widget(
    ui: &mut egui::Ui,
    tool: &mut ToolInstance,
    active_pt: &mut Option<usize>,
) -> (bool, bool, bool) {
    let mut changed = false;
    let mut dragging = false;
    let mut released = false;

    if tool.curve_pts.len() < 2 {
        tool.curve_pts = chain::effective_curve_pts(tool);
    }

    let w = ui.available_width().max(180.0);
    let h = 168.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click_and_drag());
    let plot = rect.shrink2(vec2(12.0, 12.0));
    let p = ui.painter();

    p.rect_filled(rect, CornerRadius::same(12), MOSSLS.surface_container_lowest);
    for i in 1..4 {
        let t = i as f32 * 0.25;
        let gs = Stroke::new(1.0, MOSSLS.outline_variant.linear_multiply(0.75));
        p.line_segment([pos2(plot.min.x + plot.width() * t, plot.min.y), pos2(plot.min.x + plot.width() * t, plot.max.y)], gs);
        p.line_segment([pos2(plot.min.x, plot.min.y + plot.height() * t), pos2(plot.max.x, plot.min.y + plot.height() * t)], gs);
    }
    p.line_segment([pos2(plot.min.x, plot.max.y), pos2(plot.max.x, plot.min.y)], Stroke::new(1.0, Color32::from_rgba_unmultiplied(154, 163, 181, 64)));

    let to_screen = |pt: [f32; 2]| -> Pos2 {
        pos2(plot.min.x + pt[0] * plot.width(), plot.max.y - pt[1] * plot.height())
    };
    let to_norm = |pos: Pos2| -> [f32; 2] {
        [
            ((pos.x - plot.min.x) / plot.width().max(1.0)).clamp(0.0, 1.0),
            (1.0 - (pos.y - plot.min.y) / plot.height().max(1.0)).clamp(0.0, 1.0),
        ]
    };

    // Double-click resets curve to neutral
    if resp.double_clicked() {
        tool.curve_pts = chain::default_curve_pts();
        *active_pt = None;
        changed = true;
        released = true;
    }

    // Right-click interior point deletes it (keeps >= 2 points)
    if resp.secondary_clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            if tool.curve_pts.len() > 2 {
                if let Some((i, _)) = tool
                    .curve_pts
                    .iter()
                    .enumerate()
                    .min_by(|a, b| to_screen(*a.1).distance(pos).total_cmp(&to_screen(*b.1).distance(pos)))
                {
                    if to_screen(tool.curve_pts[i]).distance(pos) < 16.0 {
                        tool.curve_pts.remove(i);
                        *active_pt = None;
                        changed = true;
                        released = true;
                    }
                }
            }
        }
    }

    // Left-click / drag start: pick nearest point or add new point (up to 12)
    if resp.drag_started() || (resp.clicked() && active_pt.is_none()) {
        if let Some(pos) = resp.interact_pointer_pos() {
            let hit = tool
                .curve_pts
                .iter()
                .enumerate()
                .min_by(|a, b| to_screen(*a.1).distance(pos).total_cmp(&to_screen(*b.1).distance(pos)))
                .filter(|(_, pt)| to_screen(**pt).distance(pos) < 16.0)
                .map(|(i, _)| i);
            if let Some(i) = hit {
                *active_pt = Some(i);
            } else if tool.curve_pts.len() < 12 && plot.expand(4.0).contains(pos) {
                let np = to_norm(pos);
                let mut ins = tool.curve_pts.len();
                for (i, pt) in tool.curve_pts.iter().enumerate() {
                    if np[0] < pt[0] {
                        ins = i;
                        break;
                    }
                }
                tool.curve_pts.insert(ins, np);
                *active_pt = Some(ins);
                changed = true;
            }
        }
    }

    let mut drag_readout: Option<([f32; 2], Pos2)> = None;
    if let Some(ai) = *active_pt {
        if resp.dragged() {
            if let Some(pos) = resp.interact_pointer_pos() {
                // Drag >28px outside plot deletes interior point
                let dist_out = plot.distance_to_pos(pos);
                if dist_out > 28.0 && tool.curve_pts.len() > 2 && ai > 0 && ai + 1 < tool.curve_pts.len() {
                    tool.curve_pts.remove(ai);
                    *active_pt = None;
                    changed = true;
                    released = true;
                } else if ai < tool.curve_pts.len() {
                    let mut np = to_norm(pos);
                    let min_gap = 0.025;
                    let lo_x = if ai == 0 { 0.0 } else { (tool.curve_pts[ai - 1][0] + min_gap).min(1.0) };
                    let hi_x = if ai + 1 >= tool.curve_pts.len() { 1.0 } else { (tool.curve_pts[ai + 1][0] - min_gap).max(0.0) };
                    np[0] = np[0].clamp(lo_x, hi_x.max(lo_x));
                    tool.curve_pts[ai] = np;
                    drag_readout = Some((np, to_screen(np)));
                    changed = true;
                    dragging = true;
                }
            }
        }
        if resp.drag_stopped() {
            *active_pt = None;
            released = true;
        }
    }

    // Plot EXACT combined curve matching engine.rs 1:1
    let filmic = (tool.val(3) / 100.0).clamp(0.0, 1.0);
    let crush = (tool.val(4) / 100.0).clamp(0.0, 1.0);
    let fade = (tool.val(5) / 100.0).clamp(0.0, 1.0);
    let pts: Vec<Pos2> = (0..=64)
        .map(|s| {
            let x = s as f32 / 64.0;
            let mut y = chain::eval_monotone_spline(&tool.curve_pts, x);
            if filmic > 1e-4 {
                y = engine::apply_filmic(y, filmic);
            }
            if crush > 1e-4 {
                y = engine::apply_crush(y, crush);
            }
            if fade > 1e-4 {
                let floor = fade * 0.14;
                let scale_f = 1.0 - floor * 0.60;
                y = floor + y * scale_f;
            }
            pos2(plot.min.x + x * plot.width(), plot.max.y - y.clamp(0.0, 1.0) * plot.height())
        })
        .collect();
    p.add(Shape::line(pts, Stroke::new(2.2, MOSSLS.primary)));

    for (i, &cp) in tool.curve_pts.iter().enumerate() {
        let sp = to_screen(cp);
        let is_act = *active_pt == Some(i);
        p.circle_filled(sp, if is_act { 6.5 } else { 5.0 }, if is_act { MOSSLS.tertiary } else { MOSSLS.primary });
        p.circle_stroke(sp, if is_act { 6.5 } else { 5.0 }, Stroke::new(1.6, MOSSLS.surface_container_lowest));
    }

    if let Some((np, sp)) = drag_readout {
        let txt = format!("({:.2}, {:.2})", np[0], np[1]);
        let badge_pos = pos2((sp.x + 12.0).clamp(plot.min.x + 28.0, plot.max.x - 40.0), (sp.y - 16.0).max(plot.min.y + 8.0));
        p.rect_filled(Rect::from_center_size(badge_pos, vec2(68.0, 18.0)), CornerRadius::same(5), MOSSLS.surface_container_high);
        p.text(badge_pos, Align2::CENTER_CENTER, txt, FontId::new(10.0, FontFamily::Monospace), MOSSLS.primary);
    }

    ui.add_space(2.0);
    ui.label(RichText::new("单击加点 · 拖点调曲线 · 右键/拖出删点 · 双击重置").font(FontId::new(10.0, FontFamily::Proportional)).color(MOSSLS.on_surface_variant));
    (changed, dragging, released)
}
