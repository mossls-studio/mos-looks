// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 MOSSLS

//! Authentic Magic Bullet Looks-style Studio UI (`mos_looks`).
//!
//! Architecture:
//! - **Inline Launcher (`height: 74.0`, `w < 520 || h < 340`)**: borderless transparent strip
//!   showing live graded thumbnail, preset name, active tool count, `[打开工作室 ↗]`, and `[↺]`.
//! - **Standalone Studio (`1080 × 660`)**:
//!   - Collapsible **Left `LOOKS` Preset Browser** with 5 grouped categories (`电影`/`赛博`/`复古`/`动漫`/`暗调`).
//!   - Maximized **Center Cinema Viewport** with Before/After wipe & optional live scopes.
//!   - **Right Contextual Panel**: switches between Selected Tool Inspector and categorized `TOOLS` library.
//!   - **Bottom Tool Chain Dock**: `INPUT -> Tool 1 -> Tool 2 -> ... -> [+ 添加] -> OUTPUT` (enable/reorder/delete).
//! - **High-FPS Split**: ALL UI chrome, borders, buttons, `LinearGradient` sliders, curves, and
//!   labels are emitted as GPU vector ops in `UiDraw`; `UiPixels` only blits raster regions
//!   (viewport, visible sidebar thumbnails cached per group & skipped while dragging, 3-way wheel
//!   disks, optional scopes) into a reusable byte buffer.

use crate::chain::{self, ToolInstance, ToolKind, PRESET_GROUP_NAMES, TOOL_STAGE_NAMES};
use crate::engine::{self, LookPreset, Params};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::f32::consts::{PI, TAU};

const ACCENT: [f32; 3] = [0.27, 0.83, 0.86]; // MOSSLS Teal (#45D4DB)

#[derive(Clone)]
pub struct PreviewFrame {
    pub w: usize,
    pub h: usize,
    pub rgba: Vec<f32>, // premultiplied RGBA f32
    pub gen: u64,
}

#[derive(Default)]
pub struct ThumbCache {
    pub gen: u64,
    pub group: u8,
    pub thumbs: Vec<(LookPreset, usize, usize, Vec<u8>)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DragOp {
    Wipe,
    Strength,
    Slider(usize), // index into tool_sliders(kind)
    Wheel(usize),
    Ring(usize),
    ToneAnchor(usize), // 0=black, 1=mid, 2=white
}

fn default_true() -> bool {
    true
}
fn default_100() -> f32 {
    100.0
}
fn default_wipe_x() -> f32 {
    0.50
}
fn default_uid() -> u32 {
    1
}
fn default_preset_name() -> String {
    "自定义".to_string()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StudioState {
    #[serde(default)]
    pub tools: Vec<ToolInstance>,
    #[serde(default)]
    pub selected: Option<usize>,
    #[serde(default = "default_preset_name")]
    pub preset_name: String,
    #[serde(default = "default_100")]
    pub strength: f32,
    #[serde(default = "default_true")]
    pub left_open: bool,
    #[serde(default)]
    pub preset_group: u8,
    #[serde(default)]
    pub right_tools_open: bool,
    #[serde(default)]
    pub tool_group: u8,
    #[serde(default)]
    pub scopes: bool,
    #[serde(default = "default_true")]
    pub wipe_on: bool,
    #[serde(default = "default_wipe_x")]
    pub wipe_x: f32,
    #[serde(default = "default_sel_wheel")]
    pub sel_wheel: usize,
    #[serde(default = "default_uid")]
    pub next_uid: u32,
    #[serde(default)]
    pub drag: Option<DragOp>,
}

fn default_sel_wheel() -> usize {
    1
}

impl Default for StudioState {
    fn default() -> Self {
        Self {
            tools: Vec::new(),
            selected: None,
            preset_name: default_preset_name(),
            strength: 100.0,
            left_open: true,
            preset_group: 0,
            right_tools_open: false,
            tool_group: 0,
            scopes: false,
            wipe_on: true,
            wipe_x: 0.50,
            sel_wheel: 1,
            next_uid: 1,
            drag: None,
        }
    }
}

pub fn default_state_json() -> String {
    serde_json::to_string(&StudioState::default()).unwrap_or_else(|_| "{}".to_string())
}

pub fn parse_state(state: &str) -> StudioState {
    let mut s: StudioState = serde_json::from_str(state).unwrap_or_default();
    s.preset_group = s.preset_group.min(4);
    s.tool_group = s.tool_group.min(3);
    s.sel_wheel = s.sel_wheel.min(2);
    s.wipe_x = s.wipe_x.clamp(0.05, 0.95);
    s.strength = if s.strength.is_finite() { s.strength.clamp(0.0, 100.0) } else { 100.0 };
    if s.selected.is_some_and(|i| i >= s.tools.len()) {
        s.selected = if s.tools.is_empty() { None } else { Some(0) };
    }
    if s.next_uid == 0 {
        s.next_uid = s.tools.iter().map(|t| t.uid).max().unwrap_or(0).saturating_add(1).max(1);
    }
    s
}

/// Fast 2x2 box-filter preview capture capped at `320×180`.
pub fn capture_preview(px: &[f32], src_w: usize, src_h: usize, slot: &mut Option<PreviewFrame>) {
    if src_w == 0 || src_h == 0 || px.len() < src_w * src_h * 4 {
        return;
    }
    let scale = (320.0_f32 / src_w as f32).min(180.0_f32 / src_h as f32).min(1.0);
    let dw = (src_w as f32 * scale).round().max(16.0) as usize;
    let dh = (src_h as f32 * scale).round().max(16.0) as usize;
    let mut out = vec![0.0_f32; dw * dh * 4];
    for y in 0..dh {
        let sy0 = (y * src_h / dh).min(src_h - 1);
        let sy1 = ((y * src_h + src_h / 2) / dh).min(src_h - 1);
        for x in 0..dw {
            let sx0 = (x * src_w / dw).min(src_w - 1);
            let sx1 = ((x * src_w + src_w / 2) / dw).min(src_w - 1);
            let di = (y * dw + x) * 4;
            for ch in 0..4 {
                let s00 = px[(sy0 * src_w + sx0) * 4 + ch];
                let s10 = px[(sy0 * src_w + sx1) * 4 + ch];
                let s01 = px[(sy1 * src_w + sx0) * 4 + ch];
                let s11 = px[(sy1 * src_w + sx1) * 4 + ch];
                let avg = (s00 + s10 + s01 + s11) * 0.25;
                out[di + ch] = avg.clamp(0.0, if ch == 3 { 1.0 } else { 2.0 });
            }
        }
    }
    let next_gen = slot.as_ref().map(|p| p.gen.wrapping_add(1)).unwrap_or(1);
    *slot = Some(PreviewFrame { w: dw, h: dh, rgba: out, gen: next_gen });
}

pub(crate) fn synthetic_cinema_frame() -> PreviewFrame {
    use std::sync::OnceLock;
    static CACHE: OnceLock<PreviewFrame> = OnceLock::new();
    CACHE
        .get_or_init(|| {
            let w = 256usize;
            let h = 144usize;
            let mut rgba = vec![0.0_f32; w * h * 4];
            for y in 0..h {
                let v = y as f32 / (h - 1) as f32;
                for x in 0..w {
                    let u = x as f32 / (w - 1) as f32;
                    let mut r = 0.09 + 0.42 * (1.0 - v).powf(1.45) + 0.36 * (-((u - 0.72) / 0.28).powi(2) - ((v - 0.28) / 0.34).powi(2)).exp();
                    let mut g = 0.22 + 0.48 * (1.0 - v).powf(1.25) + 0.26 * (-((u - 0.68) / 0.36).powi(2) - ((v - 0.32) / 0.38).powi(2)).exp();
                    let mut b = 0.28 + 0.44 * (1.0 - v).powf(1.10) + 0.14 * (-((u - 0.30) / 0.40).powi(2)).exp();

                    let city_h = 0.66 - 0.09 * ((u * 26.0).sin() * 0.5 + 0.5) - 0.06 * ((u * 59.0 + 1.2).sin() > 0.35) as i32 as f32;
                    if v > city_h {
                        r *= 0.34; g *= 0.42; b *= 0.46;
                    }
                    let sun_d2 = ((u - 0.74) / 0.06).powi(2) + ((v - 0.24) / 0.09).powi(2);
                    let sun = (-sun_d2 * 1.4).exp();
                    r += sun * 0.95; g += sun * 0.88; b += sun * 0.74;

                    if (u - 0.22).abs() < 0.010 || (u - 0.52).abs() < 0.010 || (u - 0.83).abs() < 0.010 {
                        r *= 0.16; g *= 0.18; b *= 0.20;
                    }
                    let dx = (u - 0.38) * (w as f32 / h as f32);
                    let dy = v - 0.56;
                    let d = dx.hypot(dy);
                    if d < 0.22 {
                        let nz = (1.0 - (d / 0.22).powi(2)).sqrt();
                        let key = ((dx * 0.55 - dy * 0.55 + nz * 0.65).max(0.0)).powf(0.85);
                        let rim = ((dx * 0.8 + 0.2).max(0.0) * (1.0 - nz)).powf(1.2);
                        r = 0.24 + key * 0.60 + rim * 0.34;
                        g = 0.15 + key * 0.42 + rim * 0.24;
                        b = 0.12 + key * 0.30 + rim * 0.14;
                    }
                    let i = (y * w + x) * 4;
                    rgba[i] = r.clamp(0.0, 1.4);
                    rgba[i + 1] = g.clamp(0.0, 1.4);
                    rgba[i + 2] = b.clamp(0.0, 1.4);
                    rgba[i + 3] = 1.0;
                }
            }
            PreviewFrame { w, h, rgba, gen: 0 }
        })
        .clone()
}

fn active_source(preview: Option<&PreviewFrame>) -> PreviewFrame {
    preview.cloned().unwrap_or_else(synthetic_cinema_frame)
}

fn downsample_frame(src: &PreviewFrame, max_w: usize, max_h: usize) -> PreviewFrame {
    if src.w <= max_w && src.h <= max_h {
        return src.clone();
    }
    let sc = (max_w as f32 / src.w as f32).min(max_h as f32 / src.h as f32);
    let dw = (src.w as f32 * sc).round().max(16.0) as usize;
    let dh = (src.h as f32 * sc).round().max(12.0) as usize;
    let mut out = vec![0.0_f32; dw * dh * 4];
    for y in 0..dh {
        let sy = (y * src.h / dh).min(src.h - 1);
        for x in 0..dw {
            let sx = (x * src.w / dw).min(src.w - 1);
            let si = (sy * src.w + sx) * 4;
            let di = (y * dw + x) * 4;
            out[di..di + 4].copy_from_slice(&src.rgba[si..si + 4]);
        }
    }
    PreviewFrame { w: dw, h: dh, rgba: out, gen: src.gen }
}

fn render_preview_chain(src: &PreviewFrame, st: &StudioState) -> Vec<f32> {
    let mut buf = src.rgba.clone();
    let sc = (src.w as f32 / 960.0).max(0.18);
    // Keep layer_size * sc == buffer dimensions so radial vignette never pinhole-shrinks!
    let ls = [src.w as f32 / sc, src.h as f32 / sc];
    let center = [src.w as f32 * 0.5, src.h as f32 * 0.5];
    let _ = chain::render_chain(&mut buf, src.w, src.h, &st.tools, (st.strength / 100.0).clamp(0.0, 1.0), 0.0, sc, ls, center);
    buf
}

fn ensure_group_thumbs(cache: &mut ThumbCache, src: &PreviewFrame, group: u8) {
    if cache.gen == src.gen && cache.group == group && !cache.thumbs.is_empty() {
        return;
    }
    cache.gen = src.gen;
    cache.group = group;
    cache.thumbs.clear();
    let tw = 160usize;
    let th = 90usize;
    let mut base = vec![0.0_f32; tw * th * 4];
    let sa = src.w.max(1) as f32 / src.h.max(1) as f32;
    let da = tw as f32 / th as f32;
    let (u0, u1, v0, v1) = if sa > da {
        let vis = da / sa;
        let pad = (1.0 - vis) * 0.5;
        (pad, 1.0 - pad, 0.0, 1.0)
    } else {
        let vis = sa / da;
        let pad = (1.0 - vis) * 0.5;
        (0.0, 1.0, pad, 1.0 - pad)
    };
    for y in 0..th {
        let vv = v0 + (v1 - v0) * ((y as f32 + 0.5) / th as f32);
        let sy = ((vv * src.h as f32) as usize).min(src.h - 1);
        for x in 0..tw {
            let uu = u0 + (u1 - u0) * ((x as f32 + 0.5) / tw as f32);
            let sx = ((uu * src.w as f32) as usize).min(src.w - 1);
            let si = (sy * src.w + sx) * 4;
            let di = (y * tw + x) * 4;
            base[di..di + 4].copy_from_slice(&src.rgba[si..si + 4]);
        }
    }
    let sc = (tw as f32 / 960.0).max(0.18);
    let ls = [tw as f32 / sc, th as f32 / sc];
    let center = [tw as f32 * 0.5, th as f32 * 0.5];
    for &preset in chain::group_presets(group) {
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
        let mut u8_buf = vec![0u8; tw * th * 4];
        for i in 0..(tw * th) {
            u8_buf[i * 4] = (buf[i * 4].clamp(0.0, 1.0) * 255.0).round() as u8;
            u8_buf[i * 4 + 1] = (buf[i * 4 + 1].clamp(0.0, 1.0) * 255.0).round() as u8;
            u8_buf[i * 4 + 2] = (buf[i * 4 + 2].clamp(0.0, 1.0) * 255.0).round() as u8;
            u8_buf[i * 4 + 3] = 255;
        }
        cache.thumbs.push((preset, tw, th, u8_buf));
    }
}

// --- Wheel math ---
fn hsv_to_rgb(h: f32, s: f32, v: f32) -> [f32; 3] {
    let h6 = h.rem_euclid(1.0) * 6.0;
    let i = h6.floor() as i32;
    let f = h6 - i as f32;
    let p = v * (1.0 - s);
    let q = v * (1.0 - s * f);
    let t = v * (1.0 - s * (1.0 - f));
    match i.rem_euclid(6) {
        0 => [v, t, p],
        1 => [q, v, p],
        2 => [p, v, t],
        3 => [p, q, v],
        4 => [t, p, v],
        _ => [v, p, q],
    }
}

fn balanced_hue_rgb(hue: f32, sat: f32, val: f32) -> [f32; 3] {
    let pure = hsv_to_rgb(hue, sat, 1.0);
    let lum = 0.2126 * pure[0] + 0.7152 * pure[1] + 0.0722 * pure[2];
    let target = (0.50 / lum.max(0.20)).clamp(0.64, 1.06);
    let k = (val * (0.34 + 0.66 * target)).clamp(0.0, 1.0);
    [(pure[0] * k).clamp(0.0, 1.0), (pure[1] * k).clamp(0.0, 1.0), (pure[2] * k).clamp(0.0, 1.0)]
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

const RING_SPAN: f32 = 2.356_194_5;
fn luma_to_ring_ang(luma: f32) -> f32 {
    -PI * 0.5 + ((luma - 0.5) * 2.0).clamp(-1.0, 1.0) * RING_SPAN
}
fn pos_to_luma(x: f32, y: f32, cx: f32, cy: f32) -> f32 {
    let mut rel = (y - cy).atan2(x - cx) + PI * 0.5;
    while rel > PI { rel -= TAU; }
    while rel < -PI { rel += TAU; }
    ((rel / RING_SPAN).clamp(-1.0, 1.0) * 0.45 + 0.5).clamp(0.05, 0.95)
}

#[inline]
fn hit_rect(x: f32, y: f32, r: [f32; 4], pad: f32) -> bool {
    r[2] > r[0] && r[3] > r[1] && x >= r[0] - pad && x <= r[2] + pad && y >= r[1] - pad && y <= r[3] + pad
}

// Fast opaque integer-coords blit (zero SDF loops!)
fn blit_f32_fast(dst: &mut [u8], dst_w: usize, dst_h: usize, src: &[f32], sw: usize, sh: usize, rect: [f32; 4]) {
    let x0 = rect[0].round().max(0.0) as usize;
    let x1 = rect[2].round().min(dst_w as f32) as usize;
    let y0 = rect[1].round().max(0.0) as usize;
    let y1 = rect[3].round().min(dst_h as f32) as usize;
    if x1 <= x0 || y1 <= y0 || sw == 0 || sh == 0 {
        return;
    }
    let rw = (x1 - x0) as usize;
    let rh = (y1 - y0) as usize;
    for y in y0..y1 {
        let sy = ((y - y0) * sh / rh).min(sh - 1);
        let src_row = &src[sy * sw * 4..];
        let dst_row = &mut dst[(y * dst_w + x0) * 4..];
        for dx in 0..rw {
            let sx = (dx * sw / rw).min(sw - 1);
            let si = sx * 4;
            let di = dx * 4;
            dst_row[di] = (src_row[si].clamp(0.0, 1.0) * 255.0) as u8;
            dst_row[di + 1] = (src_row[si + 1].clamp(0.0, 1.0) * 255.0) as u8;
            dst_row[di + 2] = (src_row[si + 2].clamp(0.0, 1.0) * 255.0) as u8;
            dst_row[di + 3] = 255;
        }
    }
}

fn blit_split_fast(
    dst: &mut [u8],
    dst_w: usize,
    dst_h: usize,
    raw: &PreviewFrame,
    graded: &[f32],
    rect: [f32; 4],
    wipe_on: bool,
    wipe_x: f32,
) {
    let x0 = rect[0].round().max(0.0) as usize;
    let x1 = rect[2].round().min(dst_w as f32) as usize;
    let y0 = rect[1].round().max(0.0) as usize;
    let y1 = rect[3].round().min(dst_h as f32) as usize;
    if x1 <= x0 || y1 <= y0 || raw.w == 0 || raw.h == 0 {
        return;
    }
    let rw = x1 - x0;
    let rh = y1 - y0;
    let split = if wipe_on { (wipe_x.clamp(0.05, 0.95) * rw as f32).round() as usize } else { 0 };
    for y in y0..y1 {
        let sy = ((y - y0) * raw.h / rh).min(raw.h - 1);
        let dst_row = &mut dst[(y * dst_w + x0) * 4..];
        let row_off = sy * raw.w * 4;
        for dx in 0..rw {
            let sx = (dx * raw.w / rw).min(raw.w - 1);
            let si = row_off + sx * 4;
            let buf = if wipe_on && dx < split { &raw.rgba[si..si + 3] } else { &graded[si..si + 3] };
            let di = dx * 4;
            dst_row[di] = (buf[0].clamp(0.0, 1.0) * 255.0) as u8;
            dst_row[di + 1] = (buf[1].clamp(0.0, 1.0) * 255.0) as u8;
            dst_row[di + 2] = (buf[2].clamp(0.0, 1.0) * 255.0) as u8;
            dst_row[di + 3] = 255;
        }
    }
}

fn blit_u8_thumb_fast(dst: &mut [u8], dst_w: usize, dst_h: usize, src: &[u8], sw: usize, sh: usize, rect: [f32; 4]) {
    let x0 = rect[0].round().max(0.0) as usize;
    let x1 = rect[2].round().min(dst_w as f32) as usize;
    let y0 = rect[1].round().max(0.0) as usize;
    let y1 = rect[3].round().min(dst_h as f32) as usize;
    if x1 <= x0 || y1 <= y0 || sw == 0 || sh == 0 {
        return;
    }
    let rw = x1 - x0;
    let rh = y1 - y0;
    for y in y0..y1 {
        let sy = ((y - y0) * sh / rh).min(sh - 1);
        let vt = (y - y0) as f32 / rh as f32;
        let dim = if vt > 0.62 { 1.0 - ((vt - 0.62) / 0.38) * 0.65 } else { 1.0 };
        let src_row = &src[sy * sw * 4..];
        let dst_row = &mut dst[(y * dst_w + x0) * 4..];
        for dx in 0..rw {
            let sx = (dx * sw / rw).min(sw - 1);
            let si = sx * 4;
            let di = dx * 4;
            dst_row[di] = (src_row[si] as f32 * dim) as u8;
            dst_row[di + 1] = (src_row[si + 1] as f32 * dim) as u8;
            dst_row[di + 2] = (src_row[si + 2] as f32 * dim) as u8;
            dst_row[di + 3] = 255;
        }
    }
}

fn paint_wheel_disk_fast(rgba: &mut [u8], w: usize, h: usize, center: [f32; 2], r: f32, ring_in: f32, ring_out: f32, rgb: [f32; 3], is_sel: bool) {
    let (_, _, luma) = rgb_to_wheel_xy(rgb);
    let m_norm = ((luma - 0.5) * 2.0).clamp(-1.0, 1.0);
    let dish_luma = 0.095 + 0.032 * m_norm;
    let x0 = (center[0] - ring_out - 1.5).floor().max(0.0) as usize;
    let x1 = (center[0] + ring_out + 1.5).ceil().min(w as f32) as usize;
    let y0 = (center[1] - ring_out - 1.5).floor().max(0.0) as usize;
    let y1 = (center[1] + ring_out + 1.5).ceil().min(h as f32) as usize;
    for y in y0..y1 {
        let dy = y as f32 + 0.5 - center[1];
        for x in x0..x1 {
            let dx = x as f32 + 0.5 - center[0];
            let dist = dx.hypot(dy);
            if dist > ring_out + 0.6 { continue; }
            let o = (y * w + x) * 4;
            if dist >= ring_in && dist <= ring_out {
                let mut rel = dy.atan2(dx) + PI * 0.5;
                while rel > PI { rel -= TAU; }
                while rel < -PI { rel += TAU; }
                if rel.abs() <= RING_SPAN + 0.06 {
                    let frac = (rel / RING_SPAN).clamp(-1.0, 1.0) * 0.5 + 0.5;
                    let base = 0.09 + 0.32 * frac * frac;
                    let lo = 0.0_f32.min(m_norm * RING_SPAN);
                    let hi = 0.0_f32.max(m_norm * RING_SPAN);
                    let (cr, cg, cb) = if rel >= lo && rel <= hi && (hi - lo) > 0.03 {
                        let km = if is_sel { 0.80 } else { 0.52 };
                        (base * (1.0 - km) + ACCENT[0] * km, base * (1.0 - km) + ACCENT[1] * km, (base + 0.02) * (1.0 - km) + ACCENT[2] * km)
                    } else {
                        (base, base + 0.008, base + 0.02)
                    };
                    rgba[o] = (cr.clamp(0.0, 1.0) * 255.0) as u8;
                    rgba[o + 1] = (cg.clamp(0.0, 1.0) * 255.0) as u8;
                    rgba[o + 2] = (cb.clamp(0.0, 1.0) * 255.0) as u8;
                    rgba[o + 3] = 255;
                }
            } else if dist <= r {
                let u = dist / r;
                let hcol = balanced_hue_rgb(((-dy).atan2(dx) / TAU).rem_euclid(1.0), 0.84, 0.78 + 0.12 * m_norm);
                let dish_sat = 0.04 + 0.25 * (u / 0.80).min(1.0).powf(1.5);
                let ring_t = ((u - 0.74) / 0.14).clamp(0.0, 1.0);
                let col_mix = (dish_sat * (1.0 - ring_t) + 0.76 * ring_t).clamp(0.0, 1.0);
                rgba[o] = ((dish_luma * (1.0 - col_mix) + hcol[0] * col_mix).clamp(0.0, 1.0) * 255.0) as u8;
                rgba[o + 1] = (((dish_luma + 0.008) * (1.0 - col_mix) + hcol[1] * col_mix).clamp(0.0, 1.0) * 255.0) as u8;
                rgba[o + 2] = (((dish_luma + 0.020) * (1.0 - col_mix) + hcol[2] * col_mix).clamp(0.0, 1.0) * 255.0) as u8;
                rgba[o + 3] = 255;
            }
        }
    }
}

fn paint_scopes_fast(rgba: &mut [u8], dst_w: usize, dst_h: usize, graded: &[f32], sw: usize, sh: usize, parade: [f32; 4], vec_r: [f32; 4]) {
    let pw = (parade[2] - parade[0]).max(12.0) as usize;
    let ph = (parade[3] - parade[1]).max(12.0) as usize;
    let col_w = (pw / 3).max(4);
    let px0 = parade[0] as usize;
    let py0 = parade[1] as usize;
    let vcx = (vec_r[0] + vec_r[2]) * 0.5;
    let vcy = (vec_r[1] + vec_r[3]) * 0.5;
    let vrad = ((vec_r[2] - vec_r[0]).min(vec_r[3] - vec_r[1]) * 0.44).max(10.0);
    let step = (sw * sh / 3000).max(1);
    for i in (0..(sw * sh)).step_by(step) {
        let sx = i % sw;
        let r = graded[i * 4].clamp(0.0, 1.0);
        let g = graded[i * 4 + 1].clamp(0.0, 1.0);
        let b = graded[i * 4 + 2].clamp(0.0, 1.0);
        for (ch, val) in [r, g, b].iter().enumerate() {
            let x = px0 + ch * col_w + (sx * col_w) / sw;
            let y = py0 + ((1.0 - val) * (ph - 1) as f32) as usize;
            if x < dst_w && y < dst_h {
                let o = (y * dst_w + x) * 4;
                rgba[o] = rgba[o].saturating_add(if ch == 0 { 52 } else { 10 });
                rgba[o + 1] = rgba[o + 1].saturating_add(if ch == 1 { 52 } else { 10 });
                rgba[o + 2] = rgba[o + 2].saturating_add(if ch == 2 { 58 } else { 10 });
                rgba[o + 3] = 255;
            }
        }
        let cb = -0.168_736 * r - 0.331_264 * g + 0.5 * b;
        let cr = 0.5 * r - 0.418_688 * g - 0.081_312 * b;
        let vx = (vcx + cb * vrad * 2.1).round() as isize;
        let vy = (vcy - cr * vrad * 2.1).round() as isize;
        if vx >= vec_r[0] as isize && vx < vec_r[2] as isize && vy >= vec_r[1] as isize && vy < vec_r[3] as isize {
            let (ux, uy) = (vx as usize, vy as usize);
            if ux < dst_w && uy < dst_h {
                let o = (uy * dst_w + ux) * 4;
                rgba[o] = rgba[o].saturating_add((r * 45.0 + 14.0) as u8);
                rgba[o + 1] = rgba[o + 1].saturating_add((g * 45.0 + 14.0) as u8);
                rgba[o + 2] = rgba[o + 2].saturating_add((b * 45.0 + 14.0) as u8);
                rgba[o + 3] = 255;
            }
        }
    }
}

// --- Layouts ---
struct InlineLayout {
    thumb: [f32; 4],
    launch_pill: [f32; 4],
}

fn inline_layout(w: f32, h: f32) -> InlineLayout {
    let left_guard = 38.0_f32;
    let right_guard = 26.0_f32;
    let avail_w = (w - left_guard - right_guard).max(110.0);
    let pad_y = 6.0_f32;
    let th = (h - pad_y * 2.0).clamp(32.0, 62.0);
    let gap = 14.0_f32;
    let pill_w = 108.0_f32.min((avail_w * 0.44).max(74.0));
    let tw = (th * 16.0 / 9.0).clamp(56.0, (avail_w - pill_w - gap).max(56.0));
    let total_w = tw + gap + pill_w;
    let start_x = left_guard + ((avail_w - total_w) * 0.5).max(0.0);
    let thumb = [start_x, (h - th) * 0.5, start_x + tw, (h + th) * 0.5];
    let px0 = thumb[2] + gap;
    let launch_pill = [px0, (h - 32.0) * 0.5, px0 + pill_w, (h + 32.0) * 0.5];
    InlineLayout { thumb, launch_pill }
}

struct StudioLayout {
    // Top bar
    looks_toggle_btn: [f32; 4],
    scopes_btn: [f32; 4],
    str_track: [f32; 4],
    str_hit: [f32; 4],
    wipe_btn: [f32; 4],
    clear_btn: [f32; 4],
    tools_toggle_btn: [f32; 4],
    done_btn: [f32; 4],
    // Left preset browser
    left_panel: [f32; 4],
    group_btns: [[f32; 4]; 5],
    preset_cards: Vec<(LookPreset, [f32; 4])>,
    // Center viewport (+ optional scopes)
    view_card: [f32; 4],
    img_rect: [f32; 4],
    scopes_card: Option<[f32; 4]>,
    parade_rect: [f32; 4],
    vec_rect: [f32; 4],
    // Right panel
    insp_card: [f32; 4],
    stage_tabs: [[f32; 4]; 4],
    tool_lib_cards: Vec<(ToolKind, [f32; 4])>,
    insp_enable_btn: [f32; 4],
    insp_reset_btn: [f32; 4],
    insp_del_btn: [f32; 4],
    empty_add_btn: [f32; 4],
    wheel_centers: [[f32; 2]; 3],
    wheel_r: f32,
    ring_in: f32,
    ring_out: f32,
    curve_rect: [f32; 4],
    slider_tracks: Vec<[f32; 4]>,
    slider_hits: Vec<[f32; 4]>,
    // Bottom tool chain dock
    dock_card: [f32; 4],
    chain_cards: Vec<(usize, [f32; 4])>,
    chain_leds: Vec<(usize, [f32; 4])>,
    chain_lefts: Vec<(usize, [f32; 4])>,
    chain_rights: Vec<(usize, [f32; 4])>,
    chain_dels: Vec<(usize, [f32; 4])>,
    add_chain_btn: [f32; 4],
}

fn studio_layout(w: f32, h: f32, st: &StudioState, aspect: f32) -> StudioLayout {
    let pad = 8.0;
    let gap = 8.0;

    // Top Bar (y = 5..30)
    let looks_toggle_btn = [pad, 5.0, pad + 78.0, 29.0];
    let scopes_btn = [looks_toggle_btn[2] + 6.0, 5.0, looks_toggle_btn[2] + 64.0, 29.0];

    let done_btn = [w - pad - 54.0, 5.0, w - pad, 29.0];
    let tools_toggle_btn = [done_btn[0] - 78.0, 5.0, done_btn[0] - 6.0, 29.0];
    let clear_btn = [tools_toggle_btn[0] - 54.0, 5.0, tools_toggle_btn[0] - 6.0, 29.0];
    let wipe_btn = [clear_btn[0] - 68.0, 5.0, clear_btn[0] - 6.0, 29.0];

    let str_tx1 = wipe_btn[0] - 44.0;
    let str_tx0 = (str_tx1 - 92.0).max(scopes_btn[2] + 180.0);
    let str_track = [str_tx0, 14.0, str_tx1.max(str_tx0 + 40.0), 20.0];
    let str_hit = [str_track[0] - 4.0, 6.0, str_track[2] + 4.0, 28.0];

    let dock_h = 68.0;
    let dock_card = [pad, h - pad - dock_h, w - pad, h - pad];
    let body_y0 = 36.0;
    let body_y1 = dock_card[1] - gap;

    // Left Collapsible Preset Sidebar
    let left_w = if st.left_open { 224.0 } else { 26.0 };
    let left_panel = [pad, body_y0, pad + left_w, body_y1];
    let mut group_btns = [[0.0; 4]; 5];
    let mut preset_cards = Vec::new();
    if st.left_open {
        let gp = 8.0;
        let gw = ((left_w - gp * 2.0 - 4.0 * 4.0) / 5.0).max(28.0);
        for i in 0..5 {
            let x0 = left_panel[0] + gp + i as f32 * (gw + 4.0);
            group_btns[i] = [x0, body_y0 + 28.0, x0 + gw, body_y0 + 50.0];
        }
        let presets = chain::group_presets(st.preset_group);
        let list_y0 = body_y0 + 58.0;
        let list_h = (body_y1 - list_y0 - 8.0).max(80.0);
        let cg = 8.0;
        let n = presets.len().max(1);
        let card_h = ((list_h - cg * (n.saturating_sub(1) as f32)) / n as f32).clamp(62.0, 122.0);
        let card_w = left_w - 16.0;
        for (i, &p) in presets.iter().enumerate() {
            let y0 = list_y0 + i as f32 * (card_h + cg);
            preset_cards.push((p, [left_panel[0] + 8.0, y0, left_panel[0] + 8.0 + card_w, y0 + card_h]));
        }
    }

    // Right Panel (Inspector OR Tools Library)
    let insp_w = 280.0_f32.min((w * 0.30).max(240.0));
    let insp_card = [w - pad - insp_w, body_y0, w - pad, body_y1];

    // Center Cinema Viewport (+ optional Scopes strip at bottom of center area)
    let view_x0 = left_panel[2] + gap;
    let view_x1 = insp_card[0] - gap;
    let (view_card, scopes_card, parade_rect, vec_rect) = if st.scopes {
        let sh = 132.0;
        let vc = [view_x0, body_y0, view_x1, body_y1 - sh - gap];
        let sc = [view_x0, vc[3] + gap, view_x1, body_y1];
        let half = (sc[2] - sc[0] - 24.0) * 0.5;
        let pr = [sc[0] + 8.0, sc[1] + 22.0, sc[0] + 8.0 + half, sc[3] - 8.0];
        let vr = [pr[2] + 8.0, sc[1] + 22.0, sc[2] - 8.0, sc[3] - 8.0];
        (vc, Some(sc), pr, vr)
    } else {
        ([view_x0, body_y0, view_x1, body_y1], None, [0.0; 4], [0.0; 4])
    };
    let max_vw = (view_card[2] - view_card[0] - 20.0).max(80.0);
    let max_vh = (view_card[3] - view_card[1] - 32.0).max(60.0);
    let (iw, ih) = if max_vw / max_vh > aspect { (max_vh * aspect, max_vh) } else { (max_vw, max_vw / aspect) };
    let ix0 = view_card[0] + (view_card[2] - view_card[0] - iw) * 0.5;
    let iy0 = view_card[1] + 10.0 + (max_vh - ih) * 0.5;
    let img_rect = [ix0, iy0, ix0 + iw, iy0 + ih];

    // Right Panel internals
    let mut stage_tabs = [[0.0; 4]; 4];
    let mut tool_lib_cards = Vec::new();
    let insp_del_btn = [insp_card[2] - 28.0, insp_card[1] + 7.0, insp_card[2] - 8.0, insp_card[1] + 27.0];
    let insp_reset_btn = [insp_del_btn[0] - 26.0, insp_card[1] + 7.0, insp_del_btn[0] - 4.0, insp_card[1] + 27.0];
    let insp_enable_btn = [insp_reset_btn[0] - 42.0, insp_card[1] + 7.0, insp_reset_btn[0] - 4.0, insp_card[1] + 27.0];
    let icw = insp_card[2] - insp_card[0];
    let empty_add_btn = [insp_card[0] + 52.0, insp_card[1] + 148.0, insp_card[2] - 52.0, insp_card[1] + 180.0];

    let mut wheel_centers = [[0.0; 2]; 3];
    let ring_out = ((icw - 20.0) / 4.0).clamp(44.0, 62.0);
    let ring_in = ring_out - 7.5;
    let wheel_r = ring_in - 3.0;
    let mut curve_rect = [0.0; 4];
    let mut slider_tracks = Vec::new();
    let mut slider_hits = Vec::new();

    if st.right_tools_open {
        let tw = (icw - 16.0 - 4.0 * 3.0) / 4.0;
        for i in 0..4 {
            let tx = insp_card[0] + 8.0 + i as f32 * (tw + 4.0);
            stage_tabs[i] = [tx, insp_card[1] + 34.0, tx + tw, insp_card[1] + 56.0];
        }
        let kinds = ToolKind::tools_in_stage(st.tool_group);
        let mut cy = insp_card[1] + 66.0;
        for &k in kinds {
            tool_lib_cards.push((k, [insp_card[0] + 10.0, cy, insp_card[2] - 10.0, cy + 52.0]));
            cy += 60.0;
        }
    } else if let Some(tool) = st.selected.and_then(|i| st.tools.get(i)) {
        let kind = tool.kind;
        if kind == ToolKind::Colorista3Way {
            let mid_x = (insp_card[0] + insp_card[2]) * 0.5;
            let span_x = (ring_out + 5.0).min((icw * 0.5 - ring_out - 4.0).max(ring_out + 2.0));
            let top_y = insp_card[1] + 56.0 + ring_out;
            let sep = 2.0 * ring_out + 18.0;
            let dy = (sep * sep - span_x * span_x).max(0.0).sqrt();
            let bot_y = top_y + dy;
            wheel_centers = [[mid_x - span_x, bot_y], [mid_x, top_y], [mid_x + span_x, bot_y]];
        } else if kind == ToolKind::FilmCurve {
            curve_rect = [insp_card[0] + 14.0, insp_card[1] + 44.0, insp_card[2] - 14.0, insp_card[1] + 196.0];
            let s_start = curve_rect[3] + 20.0;
            for i in 0..chain::tool_sliders(kind).len() {
                let ry = s_start + i as f32 * 38.0;
                let tx0 = insp_card[0] + 72.0;
                let tx1 = insp_card[2] - 40.0;
                slider_tracks.push([tx0, ry + 7.0, tx1, ry + 14.0]);
                slider_hits.push([tx0 - 4.0, ry, tx1 + 4.0, ry + 22.0]);
            }
        } else {
            let s_start = insp_card[1] + 48.0;
            for i in 0..chain::tool_sliders(kind).len() {
                let ry = s_start + i as f32 * 40.0;
                let tx0 = insp_card[0] + 72.0;
                let tx1 = insp_card[2] - 42.0;
                slider_tracks.push([tx0, ry + 7.0, tx1, ry + 14.0]);
                slider_hits.push([tx0 - 4.0, ry, tx1 + 4.0, ry + 22.0]);
            }
        }
    }

    // Bottom Tool Chain Dock
    let ix_start = dock_card[0] + 66.0;
    let ix_end = dock_card[2] - 74.0;
    let avail = (ix_end - ix_start).max(160.0);
    let add_w = 68.0;
    let max_cards_w = (avail - add_w - 8.0).max(80.0);
    let count = st.tools.len();
    let cg = 8.0;
    let card_w = if count == 0 {
        92.0
    } else {
        ((max_cards_w - cg * count.saturating_sub(1) as f32) / count as f32).clamp(56.0, 108.0)
    };
    let mut chain_cards = Vec::with_capacity(count);
    let mut chain_leds = Vec::with_capacity(count);
    let mut chain_lefts = Vec::with_capacity(count);
    let mut chain_rights = Vec::with_capacity(count);
    let mut chain_dels = Vec::with_capacity(count);
    let mut cx = ix_start;
    for i in 0..count {
        let r = [cx, dock_card[1] + 10.0, cx + card_w, dock_card[3] - 10.0];
        chain_cards.push((i, r));
        chain_leds.push((i, [r[0] + 5.0, r[1] + 7.0, r[0] + 17.0, r[1] + 19.0]));
        chain_dels.push((i, [r[2] - 18.0, r[1] + 4.0, r[2] - 3.0, r[1] + 19.0]));
        chain_lefts.push((i, [r[0] + 4.0, r[3] - 17.0, r[0] + 18.0, r[3] - 3.0]));
        chain_rights.push((i, [r[2] - 18.0, r[3] - 17.0, r[2] - 4.0, r[3] - 3.0]));
        cx += card_w + cg;
    }
    let add_chain_btn = [cx.min(ix_end - add_w), dock_card[1] + 10.0, (cx + add_w).min(ix_end), dock_card[3] - 10.0];

    StudioLayout {
        looks_toggle_btn, scopes_btn, str_track, str_hit, wipe_btn, clear_btn, tools_toggle_btn, done_btn,
        left_panel, group_btns, preset_cards, view_card, img_rect, scopes_card, parade_rect, vec_rect,
        insp_card, stage_tabs, tool_lib_cards, insp_enable_btn, insp_reset_btn, insp_del_btn, empty_add_btn,
        wheel_centers, wheel_r, ring_in, ring_out, curve_rect, slider_tracks, slider_hits,
        dock_card, chain_cards, chain_leds, chain_lefts, chain_rights, chain_dels, add_chain_btn,
    }
}

/// Fast raster-only pixel layer (zero SDF loops for UI cards/sliders!).
pub fn render_pixels_into(
    width: u32,
    height: u32,
    state: &str,
    preview: Option<&PreviewFrame>,
    thumb_cache: &mut ThumbCache,
    out: &mut Vec<u8>,
) -> bool {
    let w = width.clamp(1, 1280) as usize;
    let h = height.clamp(1, 1024) as usize;
    let needed = w * h * 4;
    out.clear();
    out.resize(needed, 0);

    let st = parse_state(state);
    let base_src = active_source(preview);

    if w < 520 || h < 340 {
        let lay = inline_layout(w as f32, h as f32);
        let mini = downsample_frame(&base_src, 160, 90);
        let graded = render_preview_chain(&mini, &st);
        // Borderless launcher: outer pixels stay alpha == 0.
        blit_f32_fast(out, w, h, &graded, mini.w, mini.h, lay.thumb);
        return true;
    }

    let is_dragging = st.drag.is_some();
    let work_src = if is_dragging {
        downsample_frame(&base_src, 200, 112)
    } else {
        base_src.clone()
    };
    let graded = render_preview_chain(&work_src, &st);
    let aspect = (base_src.w as f32 / base_src.h.max(1) as f32).clamp(0.35, 3.0);
    let lay = studio_layout(w as f32, h as f32, &st, aspect);

    // 1. Center Before/After cinema viewport
    blit_split_fast(out, w, h, &work_src, &graded, lay.img_rect, st.wipe_on, st.wipe_x);

    // 2. Left Sidebar preset thumbs (only when open; cached & NEVER recomputed during drags!)
    if st.left_open {
        if !is_dragging {
            ensure_group_thumbs(thumb_cache, &base_src, st.preset_group);
        }
        if thumb_cache.group == st.preset_group {
            for ((preset, rect), item) in lay.preset_cards.iter().zip(thumb_cache.thumbs.iter()) {
                if item.0 == *preset {
                    blit_u8_thumb_fast(out, w, h, &item.3, item.1, item.2, *rect);
                }
            }
        }
    }

    // 3. Optional 3-Way Wheel disks (only when Colorista3Way tool is active in inspector)
    if !st.right_tools_open {
        if let Some(tool) = st.selected.and_then(|i| st.tools.get(i)) {
            if tool.kind == ToolKind::Colorista3Way {
                // Fill the unoccluded horizontal band behind the 3 wheel disks with panel bg
                let ic = lay.insp_card;
                let min_y = lay.wheel_centers.iter().map(|c| c[1] - lay.ring_out - 2.0).fold(ic[3], f32::min).floor().max(0.0) as usize;
                let max_y = lay.wheel_centers.iter().map(|c| c[1] + lay.ring_out + 2.0).fold(ic[1], f32::max).ceil().min(h as f32) as usize;
                let rx0 = ic[0].ceil().max(0.0) as usize;
                let rx1 = ic[2].floor().min(w as f32) as usize;
                for y in min_y..max_y {
                    let row = &mut out[y * w * 4..];
                    for x in rx0..rx1 {
                        let o = x * 4;
                        row[o] = 24; row[o + 1] = 27; row[o + 2] = 35; row[o + 3] = 245;
                    }
                }
                for i in 0..3 {
                    let b = i * 3;
                    let rgb = [tool.val(b), tool.val(b + 1), tool.val(b + 2)];
                    paint_wheel_disk_fast(out, w, h, lay.wheel_centers[i], lay.wheel_r, lay.ring_in, lay.ring_out, rgb, st.sel_wheel == i);
                }
            }
        }
    }

    // 4. Optional Scopes (skipped during drag for ultra-high FPS)
    if st.scopes && !is_dragging {
        paint_scopes_fast(out, w, h, &graded, work_src.w, work_src.h, lay.parade_rect, lay.vec_rect);
    }

    true
}

fn slider_gradient_op(tr: [f32; 4], spec: &chain::ToolSliderSpec) -> Value {
    let stops = if spec.is_hue {
        json!([
            {"t":0.0, "color":[0.92,0.26,0.26,1.0]},
            {"t":0.17,"color":[0.94,0.88,0.24,1.0]},
            {"t":0.33,"color":[0.28,0.88,0.40,1.0]},
            {"t":0.50,"color":[0.24,0.86,0.92,1.0]},
            {"t":0.67,"color":[0.30,0.44,0.96,1.0]},
            {"t":0.83,"color":[0.88,0.28,0.84,1.0]},
            {"t":1.0, "color":[0.92,0.26,0.26,1.0]}
        ])
    } else {
        json!([
            {"t":0.0, "color":[spec.left[0], spec.left[1], spec.left[2], 1.0]},
            {"t":1.0, "color":[spec.right[0], spec.right[1], spec.right[2], 1.0]}
        ])
    };
    json!({
        "kind": "linearGradient",
        "min": [tr[0], tr[1]], "max": [tr[2], tr[3]],
        "from": [tr[0], tr[1]], "to": [tr[2], tr[1]],
        "stops": stops,
        "rounding": (tr[3] - tr[1]) * 0.5
    })
}

pub fn draw(size: [f32; 2], state: &str, _histogram: Option<&[u32]>, preview: Option<&PreviewFrame>) -> Value {
    let w = size[0].max(160.0);
    let h = size[1].max(44.0);
    let st = parse_state(state);

    if w < 520.0 || h < 340.0 {
        let lay = inline_layout(w, h);
        let ops = vec![
            json!({"kind":"rect","min":[lay.thumb[0],lay.thumb[1]],"max":[lay.thumb[2],lay.thumb[3]],"stroke":[1,1,1,0.18],"stroke_width":0.8,"rounding":8.0}),
            json!({
                "kind":"rect","min":[lay.launch_pill[0],lay.launch_pill[1]],"max":[lay.launch_pill[2],lay.launch_pill[3]],
                "fill":[ACCENT[0]*0.24,ACCENT[1]*0.24,ACCENT[2]*0.24,1.0],"stroke":[ACCENT[0],ACCENT[1],ACCENT[2],0.88],"stroke_width":1.0,"rounding":15.0
            }),
            json!({"kind":"text","at":[(lay.launch_pill[0]+lay.launch_pill[2])*0.5,(lay.launch_pill[1]+lay.launch_pill[3])*0.5],"text":"打开 Studio","size":9.6,"color":[ACCENT[0],ACCENT[1],ACCENT[2],1.0],"align":"center"}),
        ];
        return Value::Array(ops);
    }

    let base_src = active_source(preview);
    let aspect = (base_src.w as f32 / base_src.h.max(1) as f32).clamp(0.35, 3.0);
    let lay = studio_layout(w, h, &st, aspect);
    let mut ops = Vec::with_capacity(220);

    // Top bar
    let tcy = 17.0;
    push_pill(&mut ops, lay.looks_toggle_btn, if st.left_open { "预设库 ▾" } else { "预设库 ▸" }, st.left_open, ACCENT, 9.0);
    push_pill(&mut ops, lay.scopes_btn, "示波器", st.scopes, ACCENT, 9.0);
    ops.push(json!({"kind":"text","at":[lay.scopes_btn[2]+12.0,tcy],"text":format!("Looks 工作室 · {}", st.preset_name),"size":10.2,"color":[0.95,0.96,0.99,0.96],"align":"left"}));

    // Global strength bar in top bar
    if lay.str_track[2] - lay.str_track[0] >= 40.0 {
        ops.push(json!({"kind":"text","at":[lay.str_track[0]-8.0,tcy],"text":"强度","size":8.6,"color":[0.66,0.72,0.80,0.90],"align":"right"}));
        ops.push(json!({
            "kind":"linearGradient","min":[lay.str_track[0],lay.str_track[1]],"max":[lay.str_track[2],lay.str_track[3]],
            "from":[lay.str_track[0],lay.str_track[1]],"to":[lay.str_track[2],lay.str_track[1]],
            "stops":[{"t":0.0,"color":[0.18,0.20,0.24,1.0]},{"t":1.0,"color":[ACCENT[0],ACCENT[1],ACCENT[2],1.0]}],
            "rounding":3.0
        }));
        let kx = lay.str_track[0] + (st.strength / 100.0).clamp(0.0, 1.0) * (lay.str_track[2] - lay.str_track[0]);
        ops.push(json!({"kind":"circle","center":[kx,tcy],"radius":4.8,"fill":[0.98,0.98,1.0,1.0],"stroke":[0.12,0.14,0.18,1.0],"stroke_width":1.0}));
        ops.push(json!({"kind":"text","at":[lay.str_track[2]+6.0,tcy],"text":format!("{:.0}%", st.strength),"size":8.4,"color":[0.88,0.90,0.96,0.94],"align":"left","mono":true}));
    }

    push_pill(&mut ops, lay.wipe_btn, "卷帘对比", st.wipe_on, ACCENT, 8.8);
    push_pill(&mut ops, lay.clear_btn, "清空", false, [0.90, 0.42, 0.38], 8.8);
    push_pill(&mut ops, lay.tools_toggle_btn, if st.right_tools_open { "返回参数" } else { "+ 工具库" }, st.right_tools_open, [0.28, 0.84, 0.86], 8.8);
    push_pill(&mut ops, lay.done_btn, "完成", true, ACCENT, 9.0);

    // Left Collapsible Preset Browser (keep preset card rects uncovered so UiPixels thumbs shine at 100%!)
    let lp = lay.left_panel;
    if st.left_open {
        let mut cursor_y = lp[1];
        for (_preset, r) in &lay.preset_cards {
            if r[1] > cursor_y {
                ops.push(json!({"kind":"rect","min":[lp[0],cursor_y],"max":[lp[2],r[1]],"fill":[0.088,0.098,0.126,0.96]}));
            }
            if r[0] > lp[0] {
                ops.push(json!({"kind":"rect","min":[lp[0],r[1]],"max":[r[0],r[3]],"fill":[0.088,0.098,0.126,0.96]}));
            }
            if lp[2] > r[2] {
                ops.push(json!({"kind":"rect","min":[r[2],r[1]],"max":[lp[2],r[3]],"fill":[0.088,0.098,0.126,0.96]}));
            }
            cursor_y = r[3];
        }
        if lp[3] > cursor_y {
            ops.push(json!({"kind":"rect","min":[lp[0],cursor_y],"max":[lp[2],lp[3]],"fill":[0.088,0.098,0.126,0.96]}));
        }
        ops.push(json!({"kind":"rect","min":[lp[0],lp[1]],"max":[lp[2],lp[3]],"stroke":[0.24,0.28,0.36,0.55],"stroke_width":0.8,"rounding":9.0}));
        ops.push(json!({"kind":"text","at":[lp[0]+10.0,lp[1]+14.5],"text":"LOOKS 预设库","size":9.0,"color":[ACCENT[0],ACCENT[1],ACCENT[2],0.95],"align":"left"}));
        for (i, &gname) in PRESET_GROUP_NAMES.iter().enumerate() {
            push_pill(&mut ops, lay.group_btns[i], gname, st.preset_group == i as u8, ACCENT, 8.4);
        }
        for (preset, r) in &lay.preset_cards {
            let active = st.preset_name == preset.label_zh();
            ops.push(json!({
                "kind":"rect","min":[r[0],r[1]],"max":[r[2],r[3]],
                "stroke": if active { [ACCENT[0],ACCENT[1],ACCENT[2],0.98] } else { [1.0,1.0,1.0,0.18] },
                "stroke_width": if active { 1.8 } else { 0.8 },"rounding":4.0
            }));
            ops.push(json!({
                "kind":"text","at":[r[0]+8.0,r[3]-10.5],"text":preset.label_zh(),"size":9.2,
                "color": if active { [ACCENT[0],ACCENT[1],ACCENT[2],1.0] } else { [0.96,0.97,1.0,0.98] },"align":"left"
            }));
        }
    } else {
        ops.push(json!({"kind":"rect","min":[lp[0],lp[1]],"max":[lp[2],lp[3]],"fill":[0.088,0.098,0.126,0.96],"stroke":[0.24,0.28,0.36,0.55],"stroke_width":0.8,"rounding":9.0}));
        ops.push(json!({"kind":"text","at":[(lp[0]+lp[2])*0.5,(lp[1]+lp[3])*0.5],"text":"▸","size":12.0,"color":[ACCENT[0],ACCENT[1],ACCENT[2],0.95],"align":"center"}));
    }

    // Center Cinema Viewport Chrome (4 frame strips around img_rect so viewport pixels stay 100% unoccluded!)
    let vc = lay.view_card;
    let ir = lay.img_rect;
    let vfill = [0.048, 0.054, 0.072, 0.96];
    if ir[1] > vc[1] { ops.push(json!({"kind":"rect","min":[vc[0],vc[1]],"max":[vc[2],ir[1]],"fill":vfill})); }
    if vc[3] > ir[3] { ops.push(json!({"kind":"rect","min":[vc[0],ir[3]],"max":[vc[2],vc[3]],"fill":vfill})); }
    if ir[0] > vc[0] { ops.push(json!({"kind":"rect","min":[vc[0],ir[1]],"max":[ir[0],ir[3]],"fill":vfill})); }
    if vc[2] > ir[2] { ops.push(json!({"kind":"rect","min":[ir[2],ir[1]],"max":[vc[2],ir[3]],"fill":vfill})); }
    ops.push(json!({"kind":"rect","min":[vc[0],vc[1]],"max":[vc[2],vc[3]],"stroke":[0.22,0.26,0.34,0.52],"stroke_width":0.8,"rounding":9.0}));
    ops.push(json!({"kind":"rect","min":[ir[0],ir[1]],"max":[ir[2],ir[3]],"stroke":[1,1,1,0.16],"stroke_width":0.8,"rounding":2.0}));
    if st.wipe_on {
        let sx = ir[0] + st.wipe_x * (ir[2] - ir[0]);
        ops.push(json!({"kind":"polyline","points":[[sx,ir[1]],[sx,ir[3]]],"stroke":[1,1,1,0.78],"stroke_width":1.1}));
        ops.push(json!({"kind":"polyline","points":[[sx,ir[3]+1.0],[sx-5.5,ir[3]+10.0],[sx+5.5,ir[3]+10.0]],"closed":true,"fill":[ACCENT[0],ACCENT[1],ACCENT[2],1.0]}));
        ops.push(json!({"kind":"text","at":[ir[0]+6.0,ir[3]+11.0],"text":"原片 BEFORE","size":8.0,"color":[0.58,0.62,0.70,0.88],"align":"left","mono":true}));
        ops.push(json!({"kind":"text","at":[ir[2]-6.0,ir[3]+11.0],"text":"效果 AFTER","size":8.0,"color":[ACCENT[0],ACCENT[1],ACCENT[2],0.94],"align":"right","mono":true}));
    }

    // Optional Scopes Chrome (leave parade/vectorscope pixel wells uncovered!)
    if let Some(sc) = lay.scopes_card {
        let sfill = [0.058, 0.066, 0.086, 0.96];
        let pr = lay.parade_rect;
        let vr = lay.vec_rect;
        ops.push(json!({"kind":"rect","min":[sc[0],sc[1]],"max":[sc[2],pr[1]],"fill":sfill}));
        ops.push(json!({"kind":"rect","min":[sc[0],pr[3]],"max":[sc[2],sc[3]],"fill":sfill}));
        ops.push(json!({"kind":"rect","min":[sc[0],pr[1]],"max":[pr[0],pr[3]],"fill":sfill}));
        ops.push(json!({"kind":"rect","min":[pr[2],pr[1]],"max":[vr[0],pr[3]],"fill":sfill}));
        ops.push(json!({"kind":"rect","min":[vr[2],pr[1]],"max":[sc[2],pr[3]],"fill":sfill}));
        ops.push(json!({"kind":"rect","min":[sc[0],sc[1]],"max":[sc[2],sc[3]],"stroke":[0.22,0.26,0.34,0.52],"stroke_width":0.8,"rounding":9.0}));
        ops.push(json!({"kind":"text","at":[pr[0],sc[1]+12.0],"text":"RGB PARADE","size":8.0,"color":[0.66,0.72,0.80,0.9],"align":"left","mono":true}));
        ops.push(json!({"kind":"rect","min":[pr[0],pr[1]],"max":[pr[2],pr[3]],"stroke":[1,1,1,0.12],"stroke_width":0.7,"rounding":3.0}));
        ops.push(json!({"kind":"text","at":[vr[0],sc[1]+12.0],"text":"VECTORSCOPE","size":8.0,"color":[0.66,0.72,0.80,0.9],"align":"left","mono":true}));
        let vcx = (vr[0] + vr[2]) * 0.5;
        let vcy = (vr[1] + vr[3]) * 0.5;
        let vrad = ((vr[2] - vr[0]).min(vr[3] - vr[1]) * 0.44).max(10.0);
        ops.push(json!({"kind":"circle","center":[vcx,vcy],"radius":vrad,"stroke":[1,1,1,0.14],"stroke_width":0.8}));
        let sk_a = 123.0_f32.to_radians();
        ops.push(json!({"kind":"polyline","points":[[vcx,vcy],[vcx+sk_a.cos()*vrad,vcy-sk_a.sin()*vrad]],"stroke":[0.95,0.72,0.40,0.72],"stroke_width":1.0,"dashed":true}));
    }

    // Right Panel Chrome (Tools Library OR Selected Tool Inspector; leave wheel disks uncovered!)
    let ic = lay.insp_card;
    let is_wheels = !st.right_tools_open && st.selected.and_then(|i| st.tools.get(i)).is_some_and(|t| t.kind == ToolKind::Colorista3Way);
    if is_wheels {
        let rfill = [0.094, 0.106, 0.138, 0.96];
        let min_y = lay.wheel_centers.iter().map(|c| c[1] - lay.ring_out - 2.0).fold(ic[3], f32::min);
        let max_y = lay.wheel_centers.iter().map(|c| c[1] + lay.ring_out + 2.0).fold(ic[1], f32::max);
        ops.push(json!({"kind":"rect","min":[ic[0],ic[1]],"max":[ic[2],min_y],"fill":rfill}));
        ops.push(json!({"kind":"rect","min":[ic[0],max_y],"max":[ic[2],ic[3]],"fill":rfill}));
        ops.push(json!({"kind":"rect","min":[ic[0],ic[1]],"max":[ic[2],ic[3]],"stroke":[0.24,0.28,0.36,0.55],"stroke_width":0.8,"rounding":9.0}));
    } else {
        ops.push(json!({"kind":"rect","min":[ic[0],ic[1]],"max":[ic[2],ic[3]],"fill":[0.094,0.106,0.138,0.96],"stroke":[0.24,0.28,0.36,0.55],"stroke_width":0.8,"rounding":9.0}));
    }

    if st.right_tools_open {
        ops.push(json!({"kind":"text","at":[ic[0]+10.0,ic[1]+17.0],"text":"工具库 TOOLS · 点击添加到工具链","size":9.2,"color":[0.28,0.84,0.86,0.98],"align":"left"}));
        for (i, &sn) in TOOL_STAGE_NAMES.iter().enumerate() {
            push_pill(&mut ops, lay.stage_tabs[i], sn, st.tool_group == i as u8, ToolKind::stage_accent(i as u8), 8.6);
        }
        for (kind, r) in &lay.tool_lib_cards {
            let ac = ToolKind::stage_accent(kind.stage());
            ops.push(json!({"kind":"rect","min":[r[0],r[1]],"max":[r[2],r[3]],"fill":[0.13,0.148,0.192,0.96],"stroke":[0.28,0.32,0.40,0.62],"stroke_width":0.8,"rounding":7.0}));
            ops.push(json!({"kind":"rect","min":[r[0],r[1]+6.0],"max":[r[0]+3.5,r[3]-6.0],"fill":[ac[0],ac[1],ac[2],0.95],"rounding":1.5}));
            ops.push(json!({"kind":"text","at":[r[0]+13.0,r[1]+17.5],"text":kind.label_zh(),"size":10.2,"color":[0.94,0.96,0.99,0.96],"align":"left"}));
            ops.push(json!({"kind":"text","at":[r[0]+13.0,r[1]+35.5],"text":kind.subtitle_zh(),"size":8.2,"color":[0.62,0.68,0.78,0.88],"align":"left"}));
            ops.push(json!({"kind":"text","at":[r[2]-12.0,(r[1]+r[3])*0.5],"text":"+ 添加","size":8.6,"color":[ac[0],ac[1],ac[2],0.95],"align":"right"}));
        }
    } else if let Some(tool) = st.selected.and_then(|i| st.tools.get(i)) {
        let kind = tool.kind;
        let ac = ToolKind::stage_accent(kind.stage());
        ops.push(json!({"kind":"circle","center":[ic[0]+15.0,ic[1]+17.0],"radius":3.6,"fill":[ac[0],ac[1],ac[2],1.0]}));
        ops.push(json!({"kind":"text","at":[ic[0]+24.0,ic[1]+17.0],"text":kind.label_zh(),"size":10.2,"color":[0.95,0.96,0.99,0.96],"align":"left"}));
        push_pill(&mut ops, lay.insp_enable_btn, if tool.enabled { "开" } else { "关" }, tool.enabled, [0.34, 0.86, 0.54], 8.6);
        push_pill(&mut ops, lay.insp_reset_btn, "↺", false, ACCENT, 9.6);
        push_pill(&mut ops, lay.insp_del_btn, "×", false, [0.92, 0.38, 0.36], 11.0);

        if kind == ToolKind::Colorista3Way {
            let names = ["阴影 Lift", "中间调 Gamma", "高光 Gain"];
            for i in 0..3 {
                let c = lay.wheel_centers[i];
                let r = lay.wheel_r;
                let b = i * 3;
                let rgb = [tool.val(b), tool.val(b + 1), tool.val(b + 2)];
                let (dx, dy, luma) = rgb_to_wheel_xy(rgb);
                let is_sel = st.sel_wheel == i;
                let ly = if i == 1 { c[1] - lay.ring_out - 10.0 } else { c[1] + lay.ring_out + 11.0 };
                ops.push(json!({"kind":"text","at":[c[0],ly],"text":names[i],"size":8.4,"color": if is_sel { [ACCENT[0],ACCENT[1],ACCENT[2],1.0] } else { [0.74,0.78,0.86,0.9] },"align":"center"}));
                ops.push(json!({"kind":"circle","center":c,"radius":r+0.2,"stroke": if is_sel { [ACCENT[0],ACCENT[1],ACCENT[2],0.9] } else { [0.30,0.34,0.42,0.7] },"stroke_width":1.1}));
                let rang = luma_to_ring_ang(luma);
                let rmid = (lay.ring_in + lay.ring_out) * 0.5;
                ops.push(json!({"kind":"circle","center":[c[0]+rang.cos()*rmid,c[1]+rang.sin()*rmid],"radius":3.4,"fill":[0.96,0.97,0.99,1.0],"stroke":[ACCENT[0],ACCENT[1],ACCENT[2],1.0],"stroke_width":1.0}));
                let px = c[0] + dx * (r * 0.80);
                let py = c[1] + dy * (r * 0.80);
                ops.push(json!({"kind":"circle","center":[px,py],"radius":4.2,"fill":[rgb[0],rgb[1],rgb[2],1.0],"stroke":[1,1,1,0.96],"stroke_width":1.4}));
            }
            ops.push(json!({"kind":"text","at":[(ic[0]+ic[2])*0.5,ic[3]-18.0],"text":"拖动色盘调色 · 外环调明暗 · 双击归零","size":8.0,"color":[0.56,0.62,0.72,0.82],"align":"center"}));
        } else {
            if kind == ToolKind::FilmCurve {
                let cr = lay.curve_rect;
                ops.push(json!({"kind":"rect","min":[cr[0],cr[1]],"max":[cr[2],cr[3]],"fill":[0.055,0.062,0.082,0.96],"stroke":[0.28,0.32,0.40,0.68],"stroke_width":0.8,"rounding":7.0}));
                ops.push(json!({"kind":"polyline","points":[[cr[0],cr[3]],[cr[2],cr[1]]],"stroke":[1,1,1,0.16],"stroke_width":0.8,"dashed":true}));
                let (tb, tm, tw) = (tool.val(0) / 50.0, tool.val(1) / 50.0, tool.val(2) / 50.0);
                let mut pts = Vec::with_capacity(25);
                for k in 0..=24 {
                    let u = k as f32 / 24.0;
                    let yv = engine::apply_weighted_tone(u, tb, tm, tw).clamp(0.0, 1.0);
                    pts.push([cr[0] + u * (cr[2] - cr[0]), cr[3] - yv * (cr[3] - cr[1])]);
                }
                ops.push(json!({"kind":"polyline","points":pts,"stroke":[ACCENT[0],ACCENT[1],ACCENT[2],0.96],"stroke_width":2.0}));
                for u in [0.15_f32, 0.50_f32, 0.85_f32] {
                    let yv = engine::apply_weighted_tone(u, tb, tm, tw).clamp(0.0, 1.0);
                    ops.push(json!({"kind":"circle","center":[cr[0]+u*(cr[2]-cr[0]),cr[3]-yv*(cr[3]-cr[1])],"radius":4.8,"fill":[0.08,0.09,0.12,1.0],"stroke":[ACCENT[0],ACCENT[1],ACCENT[2],1.0],"stroke_width":1.6}));
                }
                ops.push(json!({"kind":"text","at":[cr[0]+7.0,cr[1]+10.0],"text":"三点安全曲线 (拖动暗/中/亮)","size":7.8,"color":[0.60,0.66,0.76,0.86],"align":"left"}));
            }
            for (i, spec) in chain::tool_sliders(kind).iter().enumerate() {
                let Some(&tr) = lay.slider_tracks.get(i) else { continue };
                let val = tool.val(spec.idx).clamp(spec.min, spec.max);
                let frac = ((val - spec.min) / (spec.max - spec.min).max(1e-5)).clamp(0.0, 1.0);
                let cy = (tr[1] + tr[3]) * 0.5;
                let kx = tr[0] + frac * (tr[2] - tr[0]);
                ops.push(json!({"kind":"text","at":[tr[0]-8.0,cy],"text":spec.label,"size":8.6,"color":[0.78,0.82,0.90,0.94],"align":"right"}));
                ops.push(slider_gradient_op(tr, spec));
                ops.push(json!({"kind":"circle","center":[kx,cy],"radius":4.8,"fill":[0.96,0.97,0.99,1.0],"stroke":[0.12,0.14,0.18,0.95],"stroke_width":1.0}));
                let txt = if spec.decimals == 2 {
                    format!("{:+.2}", val)
                } else if spec.min < 0.0 {
                    format!("{:+.0}", val)
                } else {
                    format!("{:.0}", val)
                };
                ops.push(json!({"kind":"text","at":[tr[2]+6.0,cy],"text":txt,"size":8.4,"color":[0.90,0.92,0.97,0.94],"align":"left","mono":true}));
            }
        }
    } else {
        ops.push(json!({"kind":"text","at":[(ic[0]+ic[2])*0.5,ic[1]+92.0],"text":"工具链为空","size":12.0,"color":[0.90,0.92,0.96,0.92],"align":"center"}));
        ops.push(json!({"kind":"text","at":[(ic[0]+ic[2])*0.5,ic[1]+118.0],"text":"点击左侧预设加载整套工具，","size":8.8,"color":[0.60,0.66,0.76,0.84],"align":"center"}));
        ops.push(json!({"kind":"text","at":[(ic[0]+ic[2])*0.5,ic[1]+134.0],"text":"或打开工具库自由拼接调色管线","size":8.8,"color":[0.60,0.66,0.76,0.84],"align":"center"}));
        push_pill(&mut ops, lay.empty_add_btn, "+ 打开工具库", true, ACCENT, 9.6);
    }

    // Bottom Tool Chain Dock
    let dc = lay.dock_card;
    let dcy = (dc[1] + dc[3]) * 0.5;
    ops.push(json!({"kind":"rect","min":[dc[0],dc[1]],"max":[dc[2],dc[3]],"fill":[0.084,0.094,0.122,0.96],"stroke":[0.24,0.28,0.36,0.55],"stroke_width":0.8,"rounding":9.0}));
    ops.push(json!({"kind":"text","at":[dc[0]+12.0,dcy],"text":"INPUT →","size":8.2,"color":[0.56,0.62,0.72,0.88],"align":"left","mono":true}));
    ops.push(json!({"kind":"text","at":[dc[2]-12.0,dcy],"text":"→ OUTPUT","size":8.2,"color":[0.56,0.62,0.72,0.88],"align":"right","mono":true}));

    for (idx, r) in &lay.chain_cards {
        let tool = &st.tools[*idx];
        let active = st.selected == Some(*idx) && !st.right_tools_open;
        let ac = ToolKind::stage_accent(tool.kind.stage());
        ops.push(json!({
            "kind":"rect","min":[r[0],r[1]],"max":[r[2],r[3]],
            "fill": if active { [0.18,0.20,0.26,0.98] } else { [0.125,0.140,0.182,0.94] },
            "stroke": if active { [ACCENT[0],ACCENT[1],ACCENT[2],0.96] } else { [0.28,0.32,0.40,0.56] },
            "stroke_width": if active { 1.4 } else { 0.8 },"rounding":7.0
        }));
        ops.push(json!({"kind":"rect","min":[r[0]+6.0,r[1]+1.5],"max":[r[2]-6.0,r[1]+4.0],"fill":[ac[0],ac[1],ac[2], if tool.enabled { 0.95 } else { 0.25 }],"rounding":1.2}));
        let led = lay.chain_leds[*idx].1;
        ops.push(json!({"kind":"circle","center":[(led[0]+led[2])*0.5,(led[1]+led[3])*0.5],"radius":3.4,"fill": if tool.enabled { [0.34,0.86,0.54,1.0] } else { [0.32,0.34,0.40,0.78] }}));
        ops.push(json!({"kind":"text","at":[(r[0]+r[2])*0.5,dcy+1.0],"text":tool.kind.short_label(),"size":9.4,"color": if active { [ACCENT[0],ACCENT[1],ACCENT[2],1.0] } else if tool.enabled { [0.90,0.92,0.97,0.95] } else { [0.50,0.54,0.62,0.72] },"align":"center"}));
        if active {
            let del = lay.chain_dels[*idx].1;
            ops.push(json!({"kind":"text","at":[(del[0]+del[2])*0.5,(del[1]+del[3])*0.5],"text":"×","size":9.2,"color":[0.92,0.42,0.40,0.92],"align":"center"}));
            if *idx > 0 {
                let lf = lay.chain_lefts[*idx].1;
                ops.push(json!({"kind":"text","at":[(lf[0]+lf[2])*0.5,(lf[1]+lf[3])*0.5],"text":"‹","size":10.0,"color":[0.80,0.84,0.92,0.9],"align":"center"}));
            }
            if *idx + 1 < st.tools.len() {
                let rt = lay.chain_rights[*idx].1;
                ops.push(json!({"kind":"text","at":[(rt[0]+rt[2])*0.5,(rt[1]+rt[3])*0.5],"text":"›","size":10.0,"color":[0.80,0.84,0.92,0.9],"align":"center"}));
            }
        }
    }

    let ar = lay.add_chain_btn;
    ops.push(json!({"kind":"rect","min":[ar[0],ar[1]],"max":[ar[2],ar[3]],"fill":[0.11,0.125,0.16,0.90],"stroke":[ACCENT[0],ACCENT[1],ACCENT[2],0.60],"stroke_width":0.9,"rounding":7.0}));
    ops.push(json!({"kind":"text","at":[(ar[0]+ar[2])*0.5,(ar[1]+ar[3])*0.5],"text":"+ 添加","size":9.2,"color":[ACCENT[0],ACCENT[1],ACCENT[2],0.96],"align":"center"}));

    Value::Array(ops)
}

fn push_pill(ops: &mut Vec<Value>, r: [f32; 4], label: &str, active: bool, accent: [f32; 3], size: f32) {
    ops.push(json!({
        "kind":"rect","min":[r[0],r[1]],"max":[r[2],r[3]],
        "fill": if active { [accent[0]*0.24,accent[1]*0.24,accent[2]*0.24,1.0] } else { [0.135,0.152,0.194,0.92] },
        "stroke": if active { [accent[0],accent[1],accent[2],0.88] } else { [0.27,0.31,0.39,0.58] },
        "stroke_width":0.85,"rounding":6.5
    }));
    ops.push(json!({
        "kind":"text","at":[(r[0]+r[2])*0.5,(r[1]+r[3])*0.5],"text":label,"size":size,
        "color": if active { [accent[0],accent[1],accent[2],1.0] } else { [0.84,0.88,0.94,0.92] },
        "align":"center"
    }));
}

pub fn handle_event(param_id: &str, state: &str, event: &Value, preview: Option<&PreviewFrame>) -> Value {
    let w = event.get("width").and_then(|v| v.as_f64()).unwrap_or(400.0) as f32;
    let h = event.get("height").and_then(|v| v.as_f64()).unwrap_or(74.0) as f32;
    let x = event.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
    let y = event.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
    let kind = event.get("kind").and_then(|v| v.as_str()).unwrap_or("");
    let mut st = parse_state(state);
    let mut changed = false;
    let mut open_popout: Option<bool> = None;
    let mut cursor = "default";

    if kind == "scroll" {
        return json!({"setParams":[],"cursor":"default","repaint":false});
    }

    if w < 520.0 || h < 340.0 {
        match kind {
            "hover" => return json!({"setParams":[],"cursor":"pointer","repaint":false}),
            "down" => {
                open_popout = Some(true);
                cursor = "pointer";
            }
            _ => {}
        }
        let mut resp = json!({"setParams": [], "cursor": cursor, "repaint": false});
        if let Some(op) = open_popout {
            resp["openExternalEditor"] = Value::Bool(op);
            resp["openPopout"] = Value::Bool(op);
        }
        return resp;
    }

    let base_src = active_source(preview);
    let aspect = (base_src.w as f32 / base_src.h.max(1) as f32).clamp(0.35, 3.0);
    let lay = studio_layout(w, h, &st, aspect);

    match kind {
        "hover" => {
            if hit_rect(x, y, lay.looks_toggle_btn, 0.0)
                || hit_rect(x, y, lay.scopes_btn, 0.0)
                || hit_rect(x, y, lay.wipe_btn, 0.0)
                || hit_rect(x, y, lay.clear_btn, 0.0)
                || hit_rect(x, y, lay.tools_toggle_btn, 0.0)
                || hit_rect(x, y, lay.done_btn, 0.0)
                || hit_rect(x, y, lay.add_chain_btn, 0.0)
                || (!st.left_open && hit_rect(x, y, lay.left_panel, 0.0))
                || (st.left_open && (lay.group_btns.iter().any(|r| hit_rect(x, y, *r, 0.0)) || lay.preset_cards.iter().any(|(_, r)| hit_rect(x, y, *r, 0.0))))
                || (st.right_tools_open && (lay.stage_tabs.iter().any(|r| hit_rect(x, y, *r, 0.0)) || lay.tool_lib_cards.iter().any(|(_, r)| hit_rect(x, y, *r, 0.0))))
                || lay.chain_cards.iter().any(|(_, r)| hit_rect(x, y, *r, 0.0))
            {
                cursor = "pointer";
            } else if hit_rect(x, y, lay.str_hit, 0.0) || lay.slider_hits.iter().any(|r| hit_rect(x, y, *r, 0.0)) {
                cursor = "resizeHorizontal";
            } else if st.wipe_on && hit_rect(x, y, lay.img_rect, 4.0) {
                cursor = "resizeHorizontal";
            }
            return json!({"setParams":[],"cursor":cursor,"repaint":false});
        }
        "doubleClick" => {
            if let Some(si) = st.selected {
                if let Some(tool) = st.tools.get_mut(si) {
                    if tool.kind == ToolKind::Colorista3Way {
                        for i in 0..3 {
                            let c = lay.wheel_centers[i];
                            if (x - c[0]).hypot(y - c[1]) <= lay.ring_out + 4.0 {
                                let b = i * 3;
                                tool.set_val(b, 0.5);
                                tool.set_val(b + 1, 0.5);
                                tool.set_val(b + 2, 0.5);
                                changed = true;
                                break;
                            }
                        }
                    } else {
                        let specs = chain::tool_sliders(tool.kind);
                        for (i, hr) in lay.slider_hits.iter().enumerate() {
                            if hit_rect(x, y, *hr, 0.0) {
                                tool.set_val(specs[i].idx, specs[i].def);
                                changed = true;
                                break;
                            }
                        }
                    }
                }
            }
        }
        "down" => {
            if hit_rect(x, y, lay.done_btn, 0.0) {
                open_popout = Some(false); cursor = "pointer";
            } else if hit_rect(x, y, lay.looks_toggle_btn, 0.0) || (!st.left_open && hit_rect(x, y, lay.left_panel, 0.0)) {
                st.left_open = !st.left_open; changed = true; cursor = "pointer";
            } else if hit_rect(x, y, lay.scopes_btn, 0.0) {
                st.scopes = !st.scopes; changed = true; cursor = "pointer";
            } else if hit_rect(x, y, lay.wipe_btn, 0.0) {
                st.wipe_on = !st.wipe_on; changed = true; cursor = "pointer";
            } else if hit_rect(x, y, lay.clear_btn, 0.0) {
                st.tools.clear(); st.selected = None; st.preset_name = "自定义".into(); changed = true; cursor = "pointer";
            } else if hit_rect(x, y, lay.tools_toggle_btn, 0.0) || hit_rect(x, y, lay.add_chain_btn, 0.0) {
                st.right_tools_open = !st.right_tools_open; changed = true; cursor = "pointer";
            } else if hit_rect(x, y, lay.str_hit, 0.0) {
                st.drag = Some(DragOp::Strength);
                let f = ((x - lay.str_track[0]) / (lay.str_track[2] - lay.str_track[0]).max(1.0)).clamp(0.0, 1.0);
                st.strength = (f * 100.0).round();
                changed = true; cursor = "grabbing";
            } else if st.left_open && lay.group_btns.iter().any(|r| hit_rect(x, y, *r, 0.0)) {
                if let Some(gi) = lay.group_btns.iter().position(|r| hit_rect(x, y, *r, 0.0)) {
                    st.preset_group = gi as u8; changed = true; cursor = "pointer";
                }
            } else if st.left_open && lay.preset_cards.iter().any(|(_, r)| hit_rect(x, y, *r, 0.0)) {
                if let Some((preset, _)) = lay.preset_cards.iter().find(|(_, r)| hit_rect(x, y, *r, 0.0)) {
                    let mut uid = st.next_uid;
                    st.tools = chain::preset_to_tool_chain(*preset, &mut uid);
                    st.next_uid = uid;
                    st.selected = if st.tools.is_empty() { None } else { Some(0) };
                    st.preset_name = preset.label_zh().to_string();
                    st.right_tools_open = false;
                    changed = true; cursor = "pointer";
                }
            } else if st.right_tools_open && lay.stage_tabs.iter().any(|r| hit_rect(x, y, *r, 0.0)) {
                if let Some(ti) = lay.stage_tabs.iter().position(|r| hit_rect(x, y, *r, 0.0)) {
                    st.tool_group = ti as u8; changed = true; cursor = "pointer";
                }
            } else if st.right_tools_open && lay.tool_lib_cards.iter().any(|(_, r)| hit_rect(x, y, *r, 0.0)) {
                if let Some((tk, _)) = lay.tool_lib_cards.iter().find(|(_, r)| hit_rect(x, y, *r, 0.0)) {
                    let uid = st.next_uid;
                    st.next_uid = st.next_uid.saturating_add(1);
                    st.tools.push(ToolInstance::new(uid, *tk));
                    st.selected = Some(st.tools.len() - 1);
                    st.right_tools_open = false;
                    st.preset_name = "自定义".into();
                    changed = true; cursor = "pointer";
                }
            } else if !st.right_tools_open && st.selected.is_none() && hit_rect(x, y, lay.empty_add_btn, 0.0) {
                st.right_tools_open = true; changed = true; cursor = "pointer";
            } else if let Some(ci) = lay.chain_cards.iter().position(|(_, r)| hit_rect(x, y, *r, 0.0)) {
                let is_active = st.selected == Some(ci) && !st.right_tools_open;
                if hit_rect(x, y, lay.chain_leds[ci].1, 3.0) {
                    st.tools[ci].enabled = !st.tools[ci].enabled;
                } else if is_active && hit_rect(x, y, lay.chain_dels[ci].1, 2.0) {
                    st.tools.remove(ci);
                    st.selected = if st.tools.is_empty() { None } else { Some(ci.min(st.tools.len() - 1)) };
                    st.preset_name = "自定义".into();
                } else if is_active && ci > 0 && hit_rect(x, y, lay.chain_lefts[ci].1, 2.0) {
                    st.tools.swap(ci, ci - 1);
                    st.selected = Some(ci - 1);
                } else if is_active && ci + 1 < st.tools.len() && hit_rect(x, y, lay.chain_rights[ci].1, 2.0) {
                    st.tools.swap(ci, ci + 1);
                    st.selected = Some(ci + 1);
                } else {
                    st.selected = Some(ci);
                    st.right_tools_open = false;
                }
                changed = true; cursor = "pointer";
            } else if st.wipe_on && hit_rect(x, y, lay.img_rect, 8.0) {
                st.drag = Some(DragOp::Wipe);
                st.wipe_x = ((x - lay.img_rect[0]) / (lay.img_rect[2] - lay.img_rect[0]).max(1.0)).clamp(0.05, 0.95);
                changed = true; cursor = "resizeHorizontal";
            } else if !st.right_tools_open {
                if let Some(si) = st.selected {
                    if hit_rect(x, y, lay.insp_enable_btn, 0.0) {
                        st.tools[si].enabled = !st.tools[si].enabled;
                        changed = true; cursor = "pointer";
                    } else if hit_rect(x, y, lay.insp_reset_btn, 0.0) {
                        st.tools[si].reset();
                        changed = true; cursor = "pointer";
                    } else if hit_rect(x, y, lay.insp_del_btn, 0.0) {
                        st.tools.remove(si);
                        st.selected = if st.tools.is_empty() { None } else { Some(si.min(st.tools.len() - 1)) };
                        st.preset_name = "自定义".into();
                        changed = true; cursor = "pointer";
                    } else {
                        let tkind = st.tools[si].kind;
                        if tkind == ToolKind::Colorista3Way {
                            for i in 0..3 {
                                let c = lay.wheel_centers[i];
                                let d = (x - c[0]).hypot(y - c[1]);
                                let b = i * 3;
                                if d <= lay.wheel_r {
                                    st.sel_wheel = i; st.drag = Some(DragOp::Wheel(i));
                                    let (_, _, luma) = rgb_to_wheel_xy([st.tools[si].val(b), st.tools[si].val(b + 1), st.tools[si].val(b + 2)]);
                                    let eff = (lay.wheel_r * 0.80).max(1.0);
                                    let rgb = wheel_xy_to_rgb((x - c[0]) / eff, (y - c[1]) / eff, luma);
                                    st.tools[si].set_val(b, rgb[0]); st.tools[si].set_val(b + 1, rgb[1]); st.tools[si].set_val(b + 2, rgb[2]);
                                    changed = true; cursor = "grabbing"; break;
                                } else if d <= lay.ring_out + 4.0 {
                                    st.sel_wheel = i; st.drag = Some(DragOp::Ring(i));
                                    let (dx, dy, _) = rgb_to_wheel_xy([st.tools[si].val(b), st.tools[si].val(b + 1), st.tools[si].val(b + 2)]);
                                    let rgb = wheel_xy_to_rgb(dx, dy, pos_to_luma(x, y, c[0], c[1]));
                                    st.tools[si].set_val(b, rgb[0]); st.tools[si].set_val(b + 1, rgb[1]); st.tools[si].set_val(b + 2, rgb[2]);
                                    changed = true; cursor = "grabbing"; break;
                                }
                            }
                        } else {
                            let mut hit = false;
                            if tkind == ToolKind::FilmCurve && hit_rect(x, y, lay.curve_rect, 4.0) {
                                let u = ((x - lay.curve_rect[0]) / (lay.curve_rect[2] - lay.curve_rect[0]).max(1.0)).clamp(0.0, 1.0);
                                let anchor = if u < 0.33 { 0 } else if u < 0.67 { 1 } else { 2 };
                                st.drag = Some(DragOp::ToneAnchor(anchor));
                                apply_tone_anchor(lay.curve_rect, anchor, y, &mut st.tools[si]);
                                changed = true; cursor = "grabbing"; hit = true;
                            }
                            if !hit {
                                let specs = chain::tool_sliders(tkind);
                                for (i, hr) in lay.slider_hits.iter().enumerate() {
                                    if hit_rect(x, y, *hr, 0.0) {
                                        st.drag = Some(DragOp::Slider(i));
                                        apply_slider(&mut st.tools[si], &specs[i], lay.slider_tracks[i], x);
                                        changed = true; cursor = "grabbing"; break;
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        "drag" => {
            if let Some(op) = st.drag {
                cursor = "grabbing";
                match op {
                    DragOp::Wipe => {
                        st.wipe_x = ((x - lay.img_rect[0]) / (lay.img_rect[2] - lay.img_rect[0]).max(1.0)).clamp(0.05, 0.95);
                        changed = true;
                    }
                    DragOp::Strength => {
                        let f = ((x - lay.str_track[0]) / (lay.str_track[2] - lay.str_track[0]).max(1.0)).clamp(0.0, 1.0);
                        st.strength = (f * 100.0).round();
                        changed = true;
                    }
                    DragOp::Slider(idx) => {
                        if let Some(si) = st.selected {
                            let specs = chain::tool_sliders(st.tools[si].kind);
                            if let (Some(spec), Some(&tr)) = (specs.get(idx), lay.slider_tracks.get(idx)) {
                                apply_slider(&mut st.tools[si], spec, tr, x);
                                changed = true;
                            }
                        }
                    }
                    DragOp::Wheel(i) => {
                        if let Some(si) = st.selected {
                            let i = i.min(2); let b = i * 3; let c = lay.wheel_centers[i];
                            let eff = (lay.wheel_r * 0.80).max(1.0);
                            let (_, _, luma) = rgb_to_wheel_xy([st.tools[si].val(b), st.tools[si].val(b + 1), st.tools[si].val(b + 2)]);
                            let rgb = wheel_xy_to_rgb((x - c[0]) / eff, (y - c[1]) / eff, luma);
                            st.tools[si].set_val(b, rgb[0]); st.tools[si].set_val(b + 1, rgb[1]); st.tools[si].set_val(b + 2, rgb[2]);
                            changed = true;
                        }
                    }
                    DragOp::Ring(i) => {
                        if let Some(si) = st.selected {
                            let i = i.min(2); let b = i * 3; let c = lay.wheel_centers[i];
                            let (dx, dy, _) = rgb_to_wheel_xy([st.tools[si].val(b), st.tools[si].val(b + 1), st.tools[si].val(b + 2)]);
                            let rgb = wheel_xy_to_rgb(dx, dy, pos_to_luma(x, y, c[0], c[1]));
                            st.tools[si].set_val(b, rgb[0]); st.tools[si].set_val(b + 1, rgb[1]); st.tools[si].set_val(b + 2, rgb[2]);
                            changed = true;
                        }
                    }
                    DragOp::ToneAnchor(anchor) => {
                        if let Some(si) = st.selected {
                            apply_tone_anchor(lay.curve_rect, anchor, y, &mut st.tools[si]);
                            changed = true;
                        }
                    }
                }
            }
        }
        "up" => {
            if st.drag.is_some() { st.drag = None; changed = true; }
        }
        _ => {}
    }

    let updates = if changed {
        vec![json!({"id": param_id, "value": serde_json::to_string(&st).unwrap_or_else(|_| state.to_string())})]
    } else {
        vec![]
    };
    let mut resp = json!({"setParams": updates, "cursor": cursor, "repaint": !updates.is_empty()});
    if let Some(op) = open_popout { resp["openPopout"] = Value::Bool(op); }
    resp
}

fn apply_slider(tool: &mut ToolInstance, spec: &chain::ToolSliderSpec, tr: [f32; 4], x: f32) {
    let f = ((x - tr[0]) / (tr[2] - tr[0]).max(1.0)).clamp(0.0, 1.0);
    let raw = spec.min + f * (spec.max - spec.min);
    let val = if spec.decimals == 2 { (raw * 100.0).round() / 100.0 } else { raw.round() };
    tool.set_val(spec.idx, val);
}

fn apply_tone_anchor(cr: [f32; 4], anchor: usize, y: f32, tool: &mut ToolInstance) {
    let u = match anchor { 0 => 0.15_f32, 1 => 0.50_f32, _ => 0.85_f32 };
    let target_y = (1.0 - (y - cr[1]) / (cr[3] - cr[1]).max(1.0)).clamp(0.0, 1.0);
    let delta = ((target_y - u) / 0.20).clamp(-1.0, 1.0) * 50.0;
    tool.set_val(anchor, delta.round());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn looks_launcher_and_modular_toolchain_smoke() {
        let mut cache = ThumbCache::default();
        let mut buf = Vec::new();
        assert!(render_pixels_into(400, 74, &default_state_json(), None, &mut cache, &mut buf));
        assert_eq!(buf.len(), 400 * 74 * 4);
        assert_eq!(buf[3], 0);

        let inline_ops = draw([400.0, 74.0], &default_state_json(), None, None);
        let inline_arr = inline_ops.as_array().unwrap();
        assert_eq!(inline_arr.len(), 3, "inline card should only render thumb frame + clean pill button");
        assert_eq!(inline_arr[2]["text"], "打开 Studio");
        let click_in = handle_event("color_wheels_ui", &default_state_json(), &json!({"kind":"down","x":200.0,"y":37.0,"width":400.0,"height":74.0}), None);
        assert_eq!(click_in["openPopout"], true);

        // Select first preset in sidebar -> builds editable tool chain
        let lay = studio_layout(1080.0, 660.0, &StudioState::default(), 16.0 / 9.0);
        let pc = lay.preset_cards[0].1;
        let click_preset = handle_event(
            "color_wheels_ui",
            &default_state_json(),
            &json!({"kind":"down","x":(pc[0]+pc[2])*0.5,"y":(pc[1]+pc[3])*0.5,"width":1080.0,"height":660.0}),
            None,
        );
        let next_json = click_preset["setParams"][0]["value"].as_str().unwrap();
        let next_st = parse_state(next_json);
        assert!(next_st.tools.len() >= 4);

        // Render studio with populated chain
        assert!(render_pixels_into(1080, 660, next_json, None, &mut cache, &mut buf));
        assert_eq!(buf.len(), 1080 * 660 * 4);
        let studio_ops = draw([1080.0, 660.0], next_json, None, None);
        assert!(studio_ops.as_array().unwrap().len() > 40);

        // Done closes popout
        let dc = lay.done_btn;
        let done = handle_event("color_wheels_ui", next_json, &json!({"kind":"down","x":(dc[0]+dc[2])*0.5,"y":(dc[1]+dc[3])*0.5,"width":1080.0,"height":660.0}), None);
        assert_eq!(done["openPopout"], false);

        // Scroll ignored
        let sc = handle_event("color_wheels_ui", next_json, &json!({"kind":"scroll","x":500.0,"y":300.0,"width":1080.0,"height":660.0,"scrollY":10.0}), None);
        assert_eq!(sc["setParams"].as_array().unwrap().len(), 0);
    }
}
