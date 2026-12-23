// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 MOSSLS

//! Pure-Rust 3-Way Color Wheels + Palette Swatches + Live Filmic Curve `custom_ui` widget
//! shared cleanly across grading plugins (`mos_looks`).

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::f32::consts::TAU;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct WheelsState {
    #[serde(default)]
    pub sel: usize, // 0=Lift, 1=Gamma, 2=Gain
    #[serde(default)]
    pub drag: Option<usize>,
    #[serde(default)]
    pub drag_bar: Option<usize>,
}

pub fn default_state_json() -> String {
    r#"{"sel":0}"#.to_string()
}

fn parse_state(state: &str) -> WheelsState {
    serde_json::from_str(state).unwrap_or_default()
}

// Flat offsets in `mos_looks`
const I_EXPOSURE: usize = 3;
const I_CONTRAST: usize = 4;
const I_WHEEL_LIFT_R: usize = 21;
const I_WHEEL_GAMMA_R: usize = 25;
const I_WHEEL_GAIN_R: usize = 29;
const I_FILMIC_CURVE: usize = 47;
const I_CRUSH_BLACKS: usize = 48;
const I_FADE_BLACKS: usize = 49;

const WHEEL_IDS: [&str; 3] = ["wheel_lift", "wheel_gamma", "wheel_gain"];
const WHEEL_LABELS: [&str; 3] = ["阴影 Lift", "中间调 Gamma", "高光 Gain"];

// Cinema palette swatches (label, rgb color applied to selected wheel — plus neutral reset)
const SWATCHES: [(&str, [f32; 3]); 8] = [
    ("中性", [0.50, 0.50, 0.50]),
    ("青影", [0.24, 0.58, 0.66]),
    ("冰蓝", [0.30, 0.46, 0.78]),
    ("暖橙", [0.80, 0.52, 0.28]),
    ("琥珀", [0.76, 0.62, 0.26]),
    ("翡翠", [0.28, 0.64, 0.46]),
    ("品红", [0.72, 0.34, 0.62]),
    ("暖白", [0.68, 0.62, 0.56]),
];

fn f_at(flat: &[f64], idx: usize, def: f32) -> f32 {
    flat.get(idx)
        .copied()
        .filter(|v| v.is_finite())
        .map(|v| v as f32)
        .unwrap_or(def)
}

fn wheel_rgb(flat: &[f64], idx: usize) -> [f32; 3] {
    let base = match idx {
        0 => I_WHEEL_LIFT_R,
        1 => I_WHEEL_GAMMA_R,
        _ => I_WHEEL_GAIN_R,
    };
    [
        f_at(flat, base, 0.5).clamp(0.0, 1.0),
        f_at(flat, base + 1, 0.5).clamp(0.0, 1.0),
        f_at(flat, base + 2, 0.5).clamp(0.0, 1.0),
    ]
}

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

/// Convert neutral-centered RGB (`[0.5, 0.5, 0.5]` = center) to polar disk offset `(dx, dy)` in `[-1, 1]` and mean luminance.
fn rgb_to_wheel_xy(rgb: [f32; 3]) -> (f32, f32, f32) {
    let luma = (rgb[0] + rgb[1] + rgb[2]) / 3.0;
    let dr = rgb[0] - luma;
    let dg = rgb[1] - luma;
    let db = rgb[2] - luma;
    // Project onto RY/B opponent basis (angle 0 = red, 120° = green, 240° = blue)
    let x = dr - 0.5 * dg - 0.5 * db;
    let y = -0.866_025_4 * dg + 0.866_025_4 * db;
    let scale = 2.0; // full ±0.5 chroma maps to radius 1
    let dx = (x * scale).clamp(-1.0, 1.0);
    let dy = (y * scale).clamp(-1.0, 1.0);
    let mag = dx.hypot(dy);
    let (cx, cy) = if mag > 1.0 { (dx / mag, dy / mag) } else { (dx, dy) };
    (cx, cy, luma.clamp(0.0, 1.0))
}

/// Inverse: polar disk offset `(dx, dy)` + mean luminance `luma` (`0..1`) → RGB (`0..1`).
fn wheel_xy_to_rgb(dx: f32, dy: f32, luma: f32) -> [f32; 3] {
    let mag = dx.hypot(dy);
    let (cx, cy) = if mag > 1.0 { (dx / mag, dy / mag) } else { (dx, dy) };
    // Map back from opponent basis (radius 1 -> max chroma ~0.5 around luma)
    let r = luma + cx * 0.333_333_3;
    let g = luma - cx * 0.166_666_7 - cy * 0.288_675_1;
    let b = luma - cx * 0.166_666_7 + cy * 0.288_675_1;
    [r.clamp(0.0, 1.0), g.clamp(0.0, 1.0), b.clamp(0.0, 1.0)]
}

struct Layout {
    centers: [[f32; 2]; 3],
    radius: f32,
    bar_rects: [[f32; 4]; 3],     // [x0, y0, x1, y1]
    swatch_rects: [[f32; 4]; 8],  // bottom palette bar
    curve_rect: [f32; 4],         // right/bottom mini curve preview
}

fn layout(w: f32, h: f32) -> Layout {
    let pad_l = 10.0;
    let pad_r = 28.0; // space for ↗ pop-out button
    let top = 22.0;
    let swatch_h = 22.0;
    let bar_h = 10.0;
    let inner_w = (w - pad_l - pad_r).max(160.0);
    let col_w = inner_w / 3.0;
    let avail_h = (h - top - swatch_h - bar_h - 32.0).max(40.0);
    let radius = ((col_w * 0.44).min(avail_h * 0.5)).max(22.0);
    let cy = top + avail_h * 0.5;
    let mut centers = [[0.0; 2]; 3];
    let mut bar_rects = [[0.0; 4]; 3];
    for i in 0..3 {
        let cx = pad_l + col_w * (i as f32 + 0.5);
        centers[i] = [cx, cy];
        let bw = (radius * 1.9).min(col_w - 14.0).max(36.0);
        let by = cy + radius + 8.0;
        bar_rects[i] = [cx - bw * 0.5, by, cx + bw * 0.5, by + bar_h];
    }
    let curve_w = if w >= 420.0 { 92.0 } else { 0.0 };
    let sw_total = (inner_w - curve_w - if curve_w > 0.0 { 10.0 } else { 0.0 }).max(120.0);
    let sw_gap = 4.0;
    let sw_w = ((sw_total - sw_gap * 7.0) / 8.0).max(12.0);
    let sw_y = (h - swatch_h - 8.0).max(cy + radius + bar_h + 14.0);
    let mut swatch_rects = [[0.0; 4]; 8];
    for i in 0..8 {
        let x0 = pad_l + i as f32 * (sw_w + sw_gap);
        swatch_rects[i] = [x0, sw_y, x0 + sw_w, sw_y + swatch_h];
    }
    let curve_rect = if curve_w > 0.0 {
        let cx0 = pad_l + sw_total + 10.0;
        [cx0, sw_y - 2.0, cx0 + curve_w, sw_y + swatch_h]
    } else {
        [0.0; 4]
    };
    Layout { centers, radius, bar_rects, swatch_rects, curve_rect }
}

pub fn render_pixels(width: u32, height: u32, flat: &[f64]) -> Option<Vec<u8>> {
    let w = width.clamp(1, 1024) as usize;
    let h = height.clamp(1, 1024) as usize;
    let lay = layout(w as f32, h as f32);
    let mut rgba = vec![0u8; w * h * 4];
    // Fill dark studio background
    for px in rgba.chunks_exact_mut(4) {
        px[0] = 22;
        px[1] = 24;
        px[2] = 30;
        px[3] = 255;
    }
    let r = lay.radius;
    for (idx, center) in lay.centers.iter().enumerate() {
        let (_, _, luma) = rgb_to_wheel_xy(wheel_rgb(flat, idx));
        let v_disp = (0.42 + 0.58 * luma).clamp(0.28, 1.0);
        let x0 = (center[0] - r - 2.0).floor().max(0.0) as usize;
        let x1 = (center[0] + r + 2.0).ceil().min(w as f32) as usize;
        let y0 = (center[1] - r - 2.0).floor().max(0.0) as usize;
        let y1 = (center[1] + r + 2.0).ceil().min(h as f32) as usize;
        for y in y0..y1 {
            let dy = y as f32 + 0.5 - center[1];
            for x in x0..x1 {
                let dx = x as f32 + 0.5 - center[0];
                let dist = dx.hypot(dy);
                if dist <= r + 1.2 {
                    let sat = (dist / r).clamp(0.0, 1.0);
                    let ang = (-dy).atan2(dx);
                    let hue = (ang / TAU).rem_euclid(1.0);
                    let mut rgb = hsv_to_rgb(hue, sat.powf(0.95), v_disp);
                    // Soft radial vignette inside wheel edge for depth
                    let rim_shade = 1.0 - 0.14 * sat.powi(4);
                    rgb[0] *= rim_shade;
                    rgb[1] *= rim_shade;
                    rgb[2] *= rim_shade;
                    let aa = (r + 0.8 - dist).clamp(0.0, 1.0);
                    let o = (y * w + x) * 4;
                    let inv = 1.0 - aa;
                    rgba[o] = (22.0 * inv + rgb[0] * 255.0 * aa).round().clamp(0.0, 255.0) as u8;
                    rgba[o + 1] = (24.0 * inv + rgb[1] * 255.0 * aa).round().clamp(0.0, 255.0) as u8;
                    rgba[o + 2] = (30.0 * inv + rgb[2] * 255.0 * aa).round().clamp(0.0, 255.0) as u8;
                    rgba[o + 3] = 255;
                }
            }
        }
    }
    Some(rgba)
}

pub fn draw(size: [f32; 2], flat: &[f64], state: &str) -> Value {
    let w = size[0].max(180.0);
    let h = size[1].max(120.0);
    let lay = layout(w, h);
    let st = parse_state(state);
    let mut ops = Vec::with_capacity(64);

    for i in 0..3 {
        let c = lay.centers[i];
        let r = lay.radius;
        let rgb = wheel_rgb(flat, i);
        let (dx, dy, luma) = rgb_to_wheel_xy(rgb);
        let is_sel = st.sel == i;

        // Wheel title
        ops.push(json!({
            "kind":"text","at":[c[0], 11.0],"text":WHEEL_LABELS[i],"size":10.5,
            "color": if is_sel { [0.98, 0.86, 0.56, 1.0] } else { [0.76, 0.80, 0.88, 1.0] },
            "align":"center"
        }));

        // Subtle ring & neutral crosshair
        ops.push(json!({
            "kind":"circle","center":[c[0], c[1]],"radius": r + 1.0,
            "stroke": if is_sel { [0.96, 0.78, 0.36, 0.95] } else { [0.34, 0.38, 0.46, 0.85] },
            "stroke_width": if is_sel { 1.8 } else { 1.0 }
        }));
        ops.push(json!({"kind":"polyline","points":[[c[0]-6.0,c[1]],[c[0]+6.0,c[1]]],"stroke":[1,1,1,0.32],"stroke_width":0.8}));
        ops.push(json!({"kind":"polyline","points":[[c[0],c[1]-6.0],[c[0],c[1]+6.0]],"stroke":[1,1,1,0.32],"stroke_width":0.8}));

        // Draggable puck
        let px = c[0] + dx * (r - 4.0);
        let py = c[1] + dy * (r - 4.0);
        if dx.hypot(dy) > 0.02 {
            ops.push(json!({"kind":"polyline","points":[[c[0],c[1]],[px,py]],"stroke":[1,1,1,0.42],"stroke_width":1.0}));
        }
        ops.push(json!({
            "kind":"circle","center":[px, py],"radius": 5.5,
            "fill":[rgb[0], rgb[1], rgb[2], 1.0],"stroke":[1.0,1.0,1.0,0.95],"stroke_width":1.6
        }));

        // Luminance bar underneath
        let br = lay.bar_rects[i];
        ops.push(json!({
            "kind":"linearGradient","min":[br[0],br[1]],"max":[br[2],br[3]],
            "from":[br[0],br[1]],"to":[br[2],br[1]],
            "stops":[{"t":0,"color":[0.08,0.09,0.11,1]},{"t":0.5,"color":[0.45,0.47,0.52,1]},{"t":1,"color":[0.96,0.96,0.98,1]}],
            "rounding":3.0
        }));
        let kx = br[0] + luma * (br[2] - br[0]);
        ops.push(json!({
            "kind":"rect","min":[kx-2.5,br[1]-1.5],"max":[kx+2.5,br[3]+1.5],
            "fill":[1,1,1,0.95],"stroke":[0.08,0.09,0.12,1],"stroke_width":1.0,"rounding":1.5
        }));
    }

    // Palette swatches strip
    for (i, (label, col)) in SWATCHES.iter().enumerate() {
        let sr = lay.swatch_rects[i];
        ops.push(json!({
            "kind":"rect","min":[sr[0],sr[1]],"max":[sr[2],sr[3]],
            "fill":[col[0],col[1],col[2],1.0],"stroke":[0.28,0.32,0.40,0.9],"stroke_width":1.0,"rounding":3.0
        }));
        let lum = 0.2126 * col[0] + 0.7152 * col[1] + 0.0722 * col[2];
        ops.push(json!({
            "kind":"text","at":[(sr[0]+sr[2])*0.5, (sr[1]+sr[3])*0.5],"text":label,"size":9.0,
            "color": if lum > 0.52 { [0.06,0.07,0.09,0.9] } else { [0.95,0.96,0.98,0.92] },
            "align":"center"
        }));
    }

    // Mini filmic S-curve preview box on wide panels / pop-out window
    let cr = lay.curve_rect;
    if cr[2] > cr[0] {
        ops.push(json!({
            "kind":"rect","min":[cr[0],cr[1]],"max":[cr[2],cr[3]],
            "fill":[0.06,0.07,0.09,1.0],"stroke":[0.28,0.32,0.4,0.9],"stroke_width":1.0,"rounding":3.0
        }));
        let exp = (f_at(flat, I_EXPOSURE, 0.0) * 0.25).clamp(-0.6, 0.6);
        let con = (f_at(flat, I_CONTRAST, 0.0) / 100.0).clamp(-1.0, 1.0);
        let film = (f_at(flat, I_FILMIC_CURVE, 0.0) / 100.0).clamp(0.0, 1.0);
        let crush = (f_at(flat, I_CRUSH_BLACKS, 0.0) / 100.0).clamp(0.0, 1.0);
        let fade = (f_at(flat, I_FADE_BLACKS, 0.0) / 100.0).clamp(0.0, 1.0);
        let cw = cr[2] - cr[0] - 6.0;
        let ch = cr[3] - cr[1] - 4.0;
        let mut pts = Vec::with_capacity(21);
        for k in 0..=20 {
            let u = k as f32 / 20.0;
            let mut y = (u + exp * 0.5).clamp(0.0, 1.0);
            y = ((y - 0.5) * (1.0 + con * 0.6) + 0.5).clamp(0.0, 1.0);
            let s_curve = y * y * (3.0 - 2.0 * y);
            y = y * (1.0 - film * 0.7) + s_curve * (film * 0.7);
            y = (y - crush * 0.16 * (1.0 - y)).clamp(0.0, 1.0);
            y = fade * 0.18 + y * (1.0 - fade * 0.18);
            pts.push([cr[0] + 3.0 + u * cw, cr[3] - 2.0 - y * ch]);
        }
        ops.push(json!({"kind":"polyline","points":pts,"stroke":[0.96,0.78,0.36,0.95],"stroke_width":1.6}));
    }

    Value::Array(ops)
}

pub fn handle_event(param_id: &str, flat: &[f64], state: &str, event: &Value) -> Value {
    let w = event.get("width").and_then(|v| v.as_f64()).unwrap_or(320.0) as f32;
    let h = event.get("height").and_then(|v| v.as_f64()).unwrap_or(210.0) as f32;
    let x = event.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
    let y = event.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
    let kind = event.get("kind").and_then(|v| v.as_str()).unwrap_or("");
    let lay = layout(w, h);
    let mut st = parse_state(state);
    let mut updates: Vec<Value> = Vec::new();
    let mut st_changed = false;

    let set_wheel = |idx: usize, rgb: [f32; 3], updates: &mut Vec<Value>| {
        updates.push(json!({"id": WHEEL_IDS[idx], "value": [rgb[0], rgb[1], rgb[2], 1.0]}));
    };

    match kind {
        "doubleClick" => {
            for i in 0..3 {
                let c = lay.centers[i];
                if (x - c[0]).hypot(y - c[1]) <= lay.radius + 4.0 {
                    st.sel = i;
                    st_changed = true;
                    set_wheel(i, [0.5, 0.5, 0.5], &mut updates);
                    break;
                }
            }
        }
        "down" => {
            let mut hit = false;
            for i in 0..3 {
                let c = lay.centers[i];
                if (x - c[0]).hypot(y - c[1]) <= lay.radius + 4.0 {
                    st.sel = i;
                    st.drag = Some(i);
                    st.drag_bar = None;
                    st_changed = true;
                    let (_, _, luma) = rgb_to_wheel_xy(wheel_rgb(flat, i));
                    let dx = (x - c[0]) / (lay.radius - 4.0).max(1.0);
                    let dy = (y - c[1]) / (lay.radius - 4.0).max(1.0);
                    set_wheel(i, wheel_xy_to_rgb(dx, dy, luma), &mut updates);
                    hit = true;
                    break;
                }
                let br = lay.bar_rects[i];
                if x >= br[0] - 4.0 && x <= br[2] + 4.0 && y >= br[1] - 4.0 && y <= br[3] + 4.0 {
                    st.sel = i;
                    st.drag = None;
                    st.drag_bar = Some(i);
                    st_changed = true;
                    let (dx, dy, _) = rgb_to_wheel_xy(wheel_rgb(flat, i));
                    let luma = ((x - br[0]) / (br[2] - br[0]).max(1.0)).clamp(0.05, 0.95);
                    set_wheel(i, wheel_xy_to_rgb(dx, dy, luma), &mut updates);
                    hit = true;
                    break;
                }
            }
            if !hit {
                for (si, sr) in lay.swatch_rects.iter().enumerate() {
                    if x >= sr[0] && x <= sr[2] && y >= sr[1] && y <= sr[3] {
                        set_wheel(st.sel.min(2), SWATCHES[si].1, &mut updates);
                        break;
                    }
                }
            }
        }
        "drag" => {
            if let Some(i) = st.drag {
                let i = i.min(2);
                let c = lay.centers[i];
                let (_, _, luma) = rgb_to_wheel_xy(wheel_rgb(flat, i));
                let dx = (x - c[0]) / (lay.radius - 4.0).max(1.0);
                let dy = (y - c[1]) / (lay.radius - 4.0).max(1.0);
                set_wheel(i, wheel_xy_to_rgb(dx, dy, luma), &mut updates);
            } else if let Some(i) = st.drag_bar {
                let i = i.min(2);
                let br = lay.bar_rects[i];
                let (dx, dy, _) = rgb_to_wheel_xy(wheel_rgb(flat, i));
                let luma = ((x - br[0]) / (br[2] - br[0]).max(1.0)).clamp(0.05, 0.95);
                set_wheel(i, wheel_xy_to_rgb(dx, dy, luma), &mut updates);
            }
        }
        "up" => {
            if st.drag.is_some() || st.drag_bar.is_some() {
                st.drag = None;
                st.drag_bar = None;
                st_changed = true;
            }
        }
        _ => {}
    }

    if st_changed {
        let s = serde_json::to_string(&st).unwrap_or_else(|_| state.to_string());
        updates.push(json!({"id": param_id, "value": s}));
    }
    let repaint = !updates.is_empty();
    json!({"setParams": updates, "cursor": if repaint { "grabbing" } else { "default" }, "repaint": repaint})
}
