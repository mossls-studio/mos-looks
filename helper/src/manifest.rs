// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 MOSSLS

//! EffectCraft API 2 manifest and parameter parsing for `mos_looks` (`mos.looks`).
//!
//! Translates EffectCraft's flat `f64` parameter slice and `texts` slice (plus optional
//! `preset_json` override parsed via `serde_json`) into typed `engine::Params`.

use crate::engine::{
    ColorParams, FilmParams, LensParams, LookConfig, LookPreset, Params, SubjectParams,
};
use crate::wheels_ui;
use serde_json::{json, Value};

pub const EFFECT_ID: &str = "mos.looks";

// Flat parameter indices (58 f64 slots total).
// `preset_json` is a `text` parameter (0 slots in `flat`, delivered in `texts[0]`).
pub const I_PRESET: usize = 0;
pub const I_STRENGTH: usize = 1;

pub const I_SUBJECT_ENABLE: usize = 2;
pub const I_EXPOSURE: usize = 3;
pub const I_CONTRAST: usize = 4;
pub const I_TEMPERATURE: usize = 5;
pub const I_TINT: usize = 6;
pub const I_SATURATION: usize = 7;
pub const I_SHADOWS: usize = 8;
pub const I_HIGHLIGHTS: usize = 9;

pub const I_COLOR_ENABLE: usize = 10;
pub const I_SPLIT_STRENGTH: usize = 11;
pub const I_SPLIT_BALANCE: usize = 12;
pub const I_SPLIT_SHADOW_R: usize = 13;
#[allow(dead_code)]
pub const I_SPLIT_SHADOW_G: usize = 14;
#[allow(dead_code)]
pub const I_SPLIT_SHADOW_B: usize = 15;
#[allow(dead_code)]
pub const I_SPLIT_SHADOW_A: usize = 16;
pub const I_SPLIT_HIGHLIGHT_R: usize = 17;
#[allow(dead_code)]
pub const I_SPLIT_HIGHLIGHT_G: usize = 18;
#[allow(dead_code)]
pub const I_SPLIT_HIGHLIGHT_B: usize = 19;
#[allow(dead_code)]
pub const I_SPLIT_HIGHLIGHT_A: usize = 20;
pub const I_WHEEL_LIFT_R: usize = 21;
#[allow(dead_code)]
pub const I_WHEEL_LIFT_G: usize = 22;
#[allow(dead_code)]
pub const I_WHEEL_LIFT_B: usize = 23;
#[allow(dead_code)]
pub const I_WHEEL_LIFT_A: usize = 24;
pub const I_WHEEL_GAMMA_R: usize = 25;
#[allow(dead_code)]
pub const I_WHEEL_GAMMA_G: usize = 26;
#[allow(dead_code)]
pub const I_WHEEL_GAMMA_B: usize = 27;
#[allow(dead_code)]
pub const I_WHEEL_GAMMA_A: usize = 28;
pub const I_WHEEL_GAIN_R: usize = 29;
#[allow(dead_code)]
pub const I_WHEEL_GAIN_G: usize = 30;
#[allow(dead_code)]
pub const I_WHEEL_GAIN_B: usize = 31;
#[allow(dead_code)]
pub const I_WHEEL_GAIN_A: usize = 32;
pub const I_CLARITY: usize = 33;
pub const I_CLARITY_RADIUS: usize = 34;

pub const I_LENS_ENABLE: usize = 35;
pub const I_DIFFUSION_AMOUNT: usize = 36;
pub const I_DIFFUSION_THRESHOLD: usize = 37;
pub const I_DIFFUSION_RADIUS: usize = 38;
pub const I_CA_AMOUNT: usize = 39;
pub const I_VIGNETTE_AMOUNT: usize = 40;
pub const I_VIGNETTE_MIDPOINT: usize = 41;
pub const I_VIGNETTE_FEATHER: usize = 42;
pub const I_VIGNETTE_ROUNDNESS: usize = 43;
pub const I_LENS_CENTER_X: usize = 44;
pub const I_LENS_CENTER_Y: usize = 45;

pub const I_FILM_ENABLE: usize = 46;
pub const I_FILMIC_CURVE: usize = 47;
pub const I_CRUSH_BLACKS: usize = 48;
pub const I_FADE_BLACKS: usize = 49;
pub const I_HALATION_AMOUNT: usize = 50;
pub const I_HALATION_THRESHOLD: usize = 51;
pub const I_HALATION_RADIUS: usize = 52;
pub const I_GRAIN_AMOUNT: usize = 53;
pub const I_GRAIN_SIZE: usize = 54;
pub const I_GRAIN_COLOR: usize = 55;
pub const I_GRAIN_SEED: usize = 56;

pub const I_MIX: usize = 57;

// Appended LooksBuilder v2 tools (indices 58..69; existing 0..57 unchanged).
pub const I_MOJO_STRENGTH: usize = 58;
pub const I_SAT_BY_LUM_SHADOW: usize = 59;
pub const I_SAT_BY_LUM_HIGH: usize = 60;
pub const I_ANAMORPHIC_FLARE: usize = 61;
pub const I_ANAMORPHIC_COLOR_R: usize = 62;
#[allow(dead_code)]
pub const I_ANAMORPHIC_COLOR_G: usize = 63;
#[allow(dead_code)]
pub const I_ANAMORPHIC_COLOR_B: usize = 64;
#[allow(dead_code)]
pub const I_ANAMORPHIC_COLOR_A: usize = 65;
pub const I_HAZE_AMOUNT: usize = 66;
pub const I_TONE_BLACK: usize = 67;
pub const I_TONE_MID: usize = 68;
pub const I_TONE_WHITE: usize = 69;

pub const FLAT_LEN: usize = 70;

pub const T_PRESET_JSON: usize = 0;

/// Neutral default values for all 70 internal `mos_looks` slots (stored inside the
/// `color_wheels_ui` state JSON rather than exposed as Effect Controls rows).
#[allow(dead_code)]
pub fn default_internal_flat() -> Vec<f64> {
    let mut f = vec![0.0_f64; FLAT_LEN];
    f[I_PRESET] = 0.0;
    f[I_STRENGTH] = 100.0;

    // Stage 1: Subject
    f[I_SUBJECT_ENABLE] = 1.0;
    f[I_SATURATION] = 100.0;

    // Stage 2: Matte & Color
    f[I_COLOR_ENABLE] = 1.0;
    f[I_SPLIT_SHADOW_R] = 0.12;
    f[I_SPLIT_SHADOW_G] = 0.48;
    f[I_SPLIT_SHADOW_B] = 0.56;
    f[I_SPLIT_SHADOW_A] = 1.0;
    f[I_SPLIT_HIGHLIGHT_R] = 0.98;
    f[I_SPLIT_HIGHLIGHT_G] = 0.62;
    f[I_SPLIT_HIGHLIGHT_B] = 0.28;
    f[I_SPLIT_HIGHLIGHT_A] = 1.0;
    for r in [I_WHEEL_LIFT_R, I_WHEEL_GAMMA_R, I_WHEEL_GAIN_R] {
        f[r] = 0.5;
        f[r + 1] = 0.5;
        f[r + 2] = 0.5;
        f[r + 3] = 1.0;
    }
    f[I_CLARITY_RADIUS] = 24.0;

    // Stage 3: Lens
    f[I_LENS_ENABLE] = 1.0;
    f[I_DIFFUSION_THRESHOLD] = 62.0;
    f[I_DIFFUSION_RADIUS] = 28.0;
    f[I_VIGNETTE_MIDPOINT] = 50.0;
    f[I_VIGNETTE_FEATHER] = 55.0;
    // Non-finite sentinel lets parse_params use the live layer center at any resolution.
    f[I_LENS_CENTER_X] = f64::NAN;
    f[I_LENS_CENTER_Y] = f64::NAN;

    // Stage 4: Film
    f[I_FILM_ENABLE] = 1.0;
    f[I_HALATION_THRESHOLD] = 72.0;
    f[I_HALATION_RADIUS] = 22.0;
    f[I_GRAIN_SIZE] = 1.3;
    f[I_GRAIN_COLOR] = 25.0;

    // Output
    f[I_MIX] = 100.0;

    // LooksBuilder v2 tools
    f[I_ANAMORPHIC_COLOR_R] = 0.28;
    f[I_ANAMORPHIC_COLOR_G] = 0.64;
    f[I_ANAMORPHIC_COLOR_B] = 1.0;
    f[I_ANAMORPHIC_COLOR_A] = 1.0;
    f
}

pub fn manifest() -> Value {
    json!({
        "api": 2,
        "id": EFFECT_ID,
        "name": "mos_looks",
        "category": "MOS 调色",
        "version": "5.1.0",
        "author": "MOSSLS",
        "description": "Magic Bullet Looks 风格独立调色工作室：MOSSLS × M3 Expressive 零描边动效界面，支持原生独立 GPU 窗口（实时真实画面、折叠分组预设库、每项工具与工具链实时效果缩略图预览、肩并肩三路色轮、交互曲线与 GPU 示波器）；兼容旧版宿主 1024×640 等比弹窗。",
        "params": [
            {
                "id": "color_wheels_ui",
                "name": "Looks 工作室",
                "type": "customui",
                "height": 74.0,
                "default": wheels_ui::default_state_json(),
                "expanded": true,
                "popout": false,
                "popoutSize": [1024.0, 640.0],
                "externalEditor": true
            }
        ]
    })
}

pub fn padding_from_flat(_flat: &[f64], scale: f64) -> u32 {
    crate::engine::padding(&Params::default(), scale)
}

#[inline]
fn f_at(flat: &[f64], idx: usize, default: f32) -> f32 {
    match flat.get(idx).copied() {
        Some(v) if v.is_finite() => v as f32,
        _ => default,
    }
}

#[inline]
fn b_at(flat: &[f64], idx: usize, default: bool) -> bool {
    match flat.get(idx).copied() {
        Some(v) if v.is_finite() => v >= 0.5,
        _ => default,
    }
}

#[inline]
fn rgb_at(flat: &[f64], r_idx: usize, default: [f32; 3]) -> [f32; 3] {
    [
        f_at(flat, r_idx, default[0]).clamp(0.0, 1.0),
        f_at(flat, r_idx + 1, default[1]).clamp(0.0, 1.0),
        f_at(flat, r_idx + 2, default[2]).clamp(0.0, 1.0),
    ]
}

fn slider_config(flat: &[f64]) -> LookConfig {
    LookConfig {
        subject: SubjectParams {
            enabled: b_at(flat, I_SUBJECT_ENABLE, true),
            exposure_ev: f_at(flat, I_EXPOSURE, 0.0).clamp(-5.0, 5.0),
            contrast: f_at(flat, I_CONTRAST, 0.0).clamp(-100.0, 100.0),
            temperature: f_at(flat, I_TEMPERATURE, 0.0).clamp(-100.0, 100.0),
            tint: f_at(flat, I_TINT, 0.0).clamp(-100.0, 100.0),
            saturation: f_at(flat, I_SATURATION, 100.0).clamp(0.0, 200.0),
            shadows: f_at(flat, I_SHADOWS, 0.0).clamp(-100.0, 100.0),
            highlights: f_at(flat, I_HIGHLIGHTS, 0.0).clamp(-100.0, 100.0),
        },
        color: ColorParams {
            enabled: b_at(flat, I_COLOR_ENABLE, true),
            split_strength: f_at(flat, I_SPLIT_STRENGTH, 0.0).clamp(0.0, 100.0),
            split_balance: f_at(flat, I_SPLIT_BALANCE, 0.0).clamp(-100.0, 100.0),
            split_shadow_color: rgb_at(flat, I_SPLIT_SHADOW_R, ColorParams::DEFAULT_SHADOW),
            split_highlight_color: rgb_at(
                flat,
                I_SPLIT_HIGHLIGHT_R,
                ColorParams::DEFAULT_HIGHLIGHT,
            ),
            wheel_lift: rgb_at(flat, I_WHEEL_LIFT_R, [0.5, 0.5, 0.5]),
            wheel_gamma: rgb_at(flat, I_WHEEL_GAMMA_R, [0.5, 0.5, 0.5]),
            wheel_gain: rgb_at(flat, I_WHEEL_GAIN_R, [0.5, 0.5, 0.5]),
            clarity: f_at(flat, I_CLARITY, 0.0).clamp(-100.0, 100.0),
            clarity_radius: f_at(flat, I_CLARITY_RADIUS, 24.0).clamp(2.0, 120.0),
            mojo_strength: f_at(flat, I_MOJO_STRENGTH, 0.0).clamp(0.0, 100.0),
            sat_by_lum_shadow: f_at(flat, I_SAT_BY_LUM_SHADOW, 0.0).clamp(-100.0, 100.0),
            sat_by_lum_high: f_at(flat, I_SAT_BY_LUM_HIGH, 0.0).clamp(-100.0, 100.0),
        },
        lens: LensParams {
            enabled: b_at(flat, I_LENS_ENABLE, true),
            diffusion_amount: f_at(flat, I_DIFFUSION_AMOUNT, 0.0).clamp(0.0, 100.0),
            diffusion_threshold: f_at(flat, I_DIFFUSION_THRESHOLD, 62.0).clamp(0.0, 100.0),
            diffusion_radius: f_at(flat, I_DIFFUSION_RADIUS, 28.0).clamp(2.0, 160.0),
            ca_amount: f_at(flat, I_CA_AMOUNT, 0.0).clamp(-100.0, 100.0),
            vignette_amount: f_at(flat, I_VIGNETTE_AMOUNT, 0.0).clamp(0.0, 100.0),
            vignette_midpoint: f_at(flat, I_VIGNETTE_MIDPOINT, 50.0).clamp(0.0, 100.0),
            vignette_feather: f_at(flat, I_VIGNETTE_FEATHER, 55.0).clamp(0.0, 100.0),
            vignette_roundness: f_at(flat, I_VIGNETTE_ROUNDNESS, 0.0).clamp(-100.0, 100.0),
            center: [0.5, 0.5],
            anamorphic_flare: f_at(flat, I_ANAMORPHIC_FLARE, 0.0).clamp(0.0, 100.0),
            anamorphic_color: rgb_at(flat, I_ANAMORPHIC_COLOR_R, LensParams::DEFAULT_FLARE_COLOR),
            haze_amount: f_at(flat, I_HAZE_AMOUNT, 0.0).clamp(0.0, 100.0),
        },
        film: FilmParams {
            enabled: b_at(flat, I_FILM_ENABLE, true),
            filmic_curve: f_at(flat, I_FILMIC_CURVE, 0.0).clamp(0.0, 100.0),
            crush_blacks: f_at(flat, I_CRUSH_BLACKS, 0.0).clamp(0.0, 100.0),
            fade_blacks: f_at(flat, I_FADE_BLACKS, 0.0).clamp(0.0, 100.0),
            halation_amount: f_at(flat, I_HALATION_AMOUNT, 0.0).clamp(0.0, 100.0),
            halation_threshold: f_at(flat, I_HALATION_THRESHOLD, 72.0).clamp(0.0, 100.0),
            halation_radius: f_at(flat, I_HALATION_RADIUS, 22.0).clamp(2.0, 140.0),
            grain_amount: f_at(flat, I_GRAIN_AMOUNT, 0.0).clamp(0.0, 100.0),
            grain_size: f_at(flat, I_GRAIN_SIZE, 1.3).clamp(0.5, 4.0),
            grain_color: f_at(flat, I_GRAIN_COLOR, 25.0).clamp(0.0, 100.0),
            grain_seed: f_at(flat, I_GRAIN_SEED, 0.0).round().clamp(0.0, 9999.0) as u32,
            tone_black: f_at(flat, I_TONE_BLACK, 0.0).clamp(-50.0, 50.0),
            tone_mid: f_at(flat, I_TONE_MID, 0.0).clamp(-50.0, 50.0),
            tone_white: f_at(flat, I_TONE_WHITE, 0.0).clamp(-50.0, 50.0),
            custom_curve_lut: None,
        },
    }
}

fn preset_from_json_value(v: &Value) -> Option<LookPreset> {
    if let Some(n) = v.as_i64() {
        return Some(LookPreset::from_index(n.clamp(0, 15) as i32));
    }
    if let Some(f) = v.as_f64().filter(|x| x.is_finite()) {
        return Some(LookPreset::from_index(f.round().clamp(0.0, 15.0) as i32));
    }
    let s = v.as_str()?.trim().to_ascii_lowercase();
    match s.as_str() {
        "custom" | "0" => Some(LookPreset::Custom),
        "blockbuster" | "blockbuster_teal_orange" | "teal_orange" | "teal-orange" | "1" => {
            Some(LookPreset::BlockbusterTealOrange)
        }
        "cyberpunk" | "cyberpunk_neon" | "neon" | "2" => Some(LookPreset::CyberpunkNeon),
        "bleach" | "bleach_bypass" | "bleach-bypass" | "3" => Some(LookPreset::BleachBypass),
        "warm_film" | "warm-film" | "warm" | "4" => Some(LookPreset::WarmFilm),
        "moody_dark" | "moody-dark" | "moody" | "5" => Some(LookPreset::MoodyDark),
        "anime_vibrant" | "anime-vibrant" | "anime" | "6" => Some(LookPreset::AnimeVibrant),
        "high_contrast_impact" | "high-contrast-impact" | "impact" | "high_contrast" | "7" => {
            Some(LookPreset::HighContrastImpact)
        }
        _ => None,
    }
}

fn json_bool(obj: &serde_json::Map<String, Value>, key: &str, out: &mut bool) {
    if let Some(b) = obj.get(key).and_then(|v| v.as_bool()) {
        *out = b;
    }
}

fn json_f32_clamped(
    obj: &serde_json::Map<String, Value>,
    keys: &[&str],
    min: f32,
    max: f32,
    out: &mut f32,
) {
    for &k in keys {
        if let Some(v) = obj.get(k).and_then(|v| v.as_f64()) {
            if v.is_finite() {
                *out = (v as f32).clamp(min, max);
            }
            return;
        }
    }
}

fn json_rgb(obj: &serde_json::Map<String, Value>, key: &str, out: &mut [f32; 3]) {
    let Some(arr) = obj.get(key).and_then(|v| v.as_array()) else {
        return;
    };
    if arr.len() < 3 {
        return;
    }
    let (Some(r), Some(g), Some(b)) = (arr[0].as_f64(), arr[1].as_f64(), arr[2].as_f64()) else {
        return;
    };
    if r.is_finite() && g.is_finite() && b.is_finite() {
        *out = [
            (r as f32).clamp(0.0, 1.0),
            (g as f32).clamp(0.0, 1.0),
            (b as f32).clamp(0.0, 1.0),
        ];
    }
}

/// Applies a validated `preset_json` object on top of `preset`/`look`.
/// Returns `(center_overridden, seed_overridden)`.
/// Invalid or empty JSON strings fall back silently without failing the render.
fn apply_preset_json(
    raw: &str,
    preset: &mut LookPreset,
    look: &mut LookConfig,
) -> (bool, bool) {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return (false, false);
    }
    let Ok(val) = serde_json::from_str::<Value>(trimmed) else {
        return (false, false);
    };
    let Some(root) = val.as_object() else {
        return (false, false);
    };

    if let Some(p_val) = root.get("preset") {
        if let Some(p) = preset_from_json_value(p_val) {
            *preset = p;
            *look = p.config();
        }
    }

    if let Some(subj) = root.get("subject").and_then(|v| v.as_object()) {
        json_bool(subj, "enabled", &mut look.subject.enabled);
        json_f32_clamped(subj, &["exposure_ev", "exposure"], -5.0, 5.0, &mut look.subject.exposure_ev);
        json_f32_clamped(subj, &["contrast"], -100.0, 100.0, &mut look.subject.contrast);
        json_f32_clamped(subj, &["temperature"], -100.0, 100.0, &mut look.subject.temperature);
        json_f32_clamped(subj, &["tint"], -100.0, 100.0, &mut look.subject.tint);
        json_f32_clamped(subj, &["saturation"], 0.0, 200.0, &mut look.subject.saturation);
        json_f32_clamped(subj, &["shadows"], -100.0, 100.0, &mut look.subject.shadows);
        json_f32_clamped(subj, &["highlights"], -100.0, 100.0, &mut look.subject.highlights);
    }

    if let Some(col) = root.get("color").and_then(|v| v.as_object()) {
        json_bool(col, "enabled", &mut look.color.enabled);
        json_f32_clamped(col, &["split_strength"], 0.0, 100.0, &mut look.color.split_strength);
        json_f32_clamped(col, &["split_balance"], -100.0, 100.0, &mut look.color.split_balance);
        json_rgb(col, "split_shadow_color", &mut look.color.split_shadow_color);
        json_rgb(col, "split_highlight_color", &mut look.color.split_highlight_color);
        json_rgb(col, "wheel_lift", &mut look.color.wheel_lift);
        json_rgb(col, "wheel_gamma", &mut look.color.wheel_gamma);
        json_rgb(col, "wheel_gain", &mut look.color.wheel_gain);
        json_f32_clamped(col, &["clarity"], -100.0, 100.0, &mut look.color.clarity);
        json_f32_clamped(col, &["clarity_radius"], 2.0, 120.0, &mut look.color.clarity_radius);
    }

    let mut center_overridden = false;
    if let Some(lens) = root.get("lens").and_then(|v| v.as_object()) {
        json_bool(lens, "enabled", &mut look.lens.enabled);
        json_f32_clamped(lens, &["diffusion_amount", "diffusion"], 0.0, 100.0, &mut look.lens.diffusion_amount);
        json_f32_clamped(lens, &["diffusion_threshold"], 0.0, 100.0, &mut look.lens.diffusion_threshold);
        json_f32_clamped(lens, &["diffusion_radius"], 2.0, 160.0, &mut look.lens.diffusion_radius);
        json_f32_clamped(lens, &["ca_amount", "ca"], -100.0, 100.0, &mut look.lens.ca_amount);
        json_f32_clamped(lens, &["vignette_amount", "vignette"], 0.0, 100.0, &mut look.lens.vignette_amount);
        json_f32_clamped(lens, &["vignette_midpoint"], 0.0, 100.0, &mut look.lens.vignette_midpoint);
        json_f32_clamped(lens, &["vignette_feather"], 0.0, 100.0, &mut look.lens.vignette_feather);
        json_f32_clamped(lens, &["vignette_roundness"], -100.0, 100.0, &mut look.lens.vignette_roundness);
        if let Some(arr) = lens.get("center").and_then(|v| v.as_array()) {
            if arr.len() >= 2 {
                if let (Some(cx), Some(cy)) = (arr[0].as_f64(), arr[1].as_f64()) {
                    if cx.is_finite() && cy.is_finite() {
                        look.lens.center = [
                            (cx as f32).clamp(-2.0, 3.0),
                            (cy as f32).clamp(-2.0, 3.0),
                        ];
                        center_overridden = true;
                    }
                }
            }
        }
    }

    let mut seed_overridden = false;
    if let Some(film) = root.get("film").and_then(|v| v.as_object()) {
        json_bool(film, "enabled", &mut look.film.enabled);
        json_f32_clamped(film, &["filmic_curve", "filmic"], 0.0, 100.0, &mut look.film.filmic_curve);
        json_f32_clamped(film, &["crush_blacks"], 0.0, 100.0, &mut look.film.crush_blacks);
        json_f32_clamped(film, &["fade_blacks"], 0.0, 100.0, &mut look.film.fade_blacks);
        json_f32_clamped(film, &["halation_amount", "halation"], 0.0, 100.0, &mut look.film.halation_amount);
        json_f32_clamped(film, &["halation_threshold"], 0.0, 100.0, &mut look.film.halation_threshold);
        json_f32_clamped(film, &["halation_radius"], 2.0, 140.0, &mut look.film.halation_radius);
        json_f32_clamped(film, &["grain_amount", "grain"], 0.0, 100.0, &mut look.film.grain_amount);
        json_f32_clamped(film, &["grain_size"], 0.5, 4.0, &mut look.film.grain_size);
        json_f32_clamped(film, &["grain_color"], 0.0, 100.0, &mut look.film.grain_color);
        if let Some(seed_v) = film.get("grain_seed").and_then(|v| v.as_f64()) {
            if seed_v.is_finite() {
                look.film.grain_seed = seed_v.round().clamp(0.0, 9999.0) as u32;
                seed_overridden = true;
            }
        }
    }

    (center_overridden, seed_overridden)
}

pub fn parse_params(
    flat: &[f64],
    texts: &[String],
    origin: [f64; 2],
    layer_size: [f64; 2],
    scale: f64,
) -> Params {
    let sc = if scale.is_finite() && scale > 0.0 {
        scale as f32
    } else {
        1.0
    };
    let ox = if origin[0].is_finite() { origin[0] as f32 } else { 0.0 };
    let oy = if origin[1].is_finite() { origin[1] as f32 } else { 0.0 };
    let lw = if layer_size[0].is_finite() && layer_size[0] > 0.0 {
        layer_size[0] as f32
    } else {
        1920.0
    };
    let lh = if layer_size[1].is_finite() && layer_size[1] > 0.0 {
        layer_size[1] as f32
    } else {
        1080.0
    };

    let preset_idx = f_at(flat, I_PRESET, 0.0).round() as i32;
    let mut preset = LookPreset::from_index(preset_idx);
    let strength = (f_at(flat, I_STRENGTH, 100.0) / 100.0).clamp(0.0, 1.0);
    let mix = (f_at(flat, I_MIX, 100.0) / 100.0).clamp(0.0, 1.0);

    let mut look = preset.config();
    let json_raw = texts.get(T_PRESET_JSON).map(String::as_str).unwrap_or("");
    let (center_from_json, seed_from_json) = apply_preset_json(json_raw, &mut preset, &mut look);
    let json_seed = look.film.grain_seed;

    let slider = slider_config(flat);
    look.apply_slider_deltas(&slider);
    // Preserve preset_json's grain_seed when the slider is left at its default (0).
    if seed_from_json && slider.film.grain_seed == 0 {
        look.film.grain_seed = json_seed;
    }

    let default_cx = ox + lw * sc * 0.5;
    let default_cy = oy + lh * sc * 0.5;
    let lens_center_px = if center_from_json {
        [
            ox + look.lens.center[0] * lw * sc,
            oy + look.lens.center[1] * lh * sc,
        ]
    } else {
        // Point parameters arrive in buffer pixels at render time.
        [
            f_at(flat, I_LENS_CENTER_X, default_cx),
            f_at(flat, I_LENS_CENTER_Y, default_cy),
        ]
    };

    Params {
        preset,
        strength,
        mix,
        time: 0.0,
        scale: sc,
        origin: [ox, oy],
        layer_size: [lw, lh],
        lens_center_px,
        look,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn default_flat(w: f64, h: f64) -> Vec<f64> {
        let mut flat = default_internal_flat();
        flat[I_LENS_CENTER_X] = 0.5 * w;
        flat[I_LENS_CENTER_Y] = 0.5 * h;
        flat
    }

    #[test]
    fn manifest_schema_and_i18n_match() {
        let m = manifest();
        assert_eq!(m["api"], 2);
        assert_eq!(m["id"], EFFECT_ID);

        let params = m["params"].as_array().unwrap();
        assert_eq!(params.len(), 1, "mos_looks should expose only the single studio launcher");
        let p = &params[0];
        assert_eq!(p["id"], "color_wheels_ui");
        assert_eq!(p["type"], "customui");
        assert_eq!(p["popout"], false);
        assert_eq!(p["externalEditor"], true);
        let i18n: Value = serde_json::from_str(include_str!("i18n.json")).unwrap();
        let entry = i18n["params"].get("color_wheels_ui").expect("missing i18n for color_wheels_ui");
        assert!(entry["name"]["zh"].is_string() && entry["name"]["en"].is_string());
        assert_eq!(default_internal_flat().len(), FLAT_LEN);
    }

    #[test]
    fn default_flat_is_neutral_and_padding_is_zero() {
        let flat = default_flat(1280.0, 720.0);
        assert_eq!(padding_from_flat(&flat, 1.0), 0);
        let p = parse_params(&flat, &[String::new()], [10.0, 20.0], [1280.0, 720.0], 1.0);
        assert_eq!(p.preset, LookPreset::Custom);
        assert!(p.look.is_neutral());
        assert!((p.strength - 1.0).abs() < 1e-6);
        assert!((p.mix - 1.0).abs() < 1e-6);
        assert_eq!(p.lens_center_px, [640.0, 360.0]);
    }

    #[test]
    fn preset_json_valid_invalid_and_delta_override() {
        let mut flat = default_flat(100.0, 80.0);
        flat[I_PRESET] = 2.0; // CyberpunkNeon

        // Invalid JSON falls back gracefully to selected preset.
        let p_bad = parse_params(
            &flat,
            &["{not valid json".to_owned()],
            [0.0, 0.0],
            [100.0, 80.0],
            1.0,
        );
        assert_eq!(p_bad.preset, LookPreset::CyberpunkNeon);
        assert!((p_bad.look.lens.diffusion_amount - 38.0).abs() < 1e-4);

        // Non-object JSON falls back gracefully.
        let p_arr = parse_params(&flat, &["[1,2,3]".to_owned()], [0.0, 0.0], [100.0, 80.0], 1.0);
        assert_eq!(p_arr.preset, LookPreset::CyberpunkNeon);

        // Valid JSON overrides preset, specific fields, and normalized lens center.
        let mut flat_delta = default_flat(100.0, 80.0);
        flat_delta[I_EXPOSURE] = 0.25;
        let json_str = r#"{
            "preset": "warm_film",
            "subject": { "exposure_ev": 0.5, "contrast": 200 },
            "color": { "split_shadow_color": [0.1, 0.2, 0.3], "clarity": 30 },
            "lens": { "center": [0.25, 0.75], "diffusion_amount": 0 },
            "film": { "grain_amount": 40, "grain_seed": 77 }
        }"#;
        let p = parse_params(
            &flat_delta,
            &[json_str.to_owned()],
            [10.0, 20.0],
            [100.0, 80.0],
            2.0,
        );
        assert_eq!(p.preset, LookPreset::WarmFilm);
        // 0.5 from JSON + 0.25 slider delta
        assert!((p.look.subject.exposure_ev - 0.75).abs() < 1e-4);
        // Clamped to 100.0
        assert!((p.look.subject.contrast - 100.0).abs() < 1e-4);
        assert!((p.look.color.split_shadow_color[2] - 0.3).abs() < 1e-4);
        assert!((p.look.lens.diffusion_amount - 0.0).abs() < 1e-4);
        assert!((p.look.film.grain_amount - 40.0).abs() < 1e-4);
        assert_eq!(p.look.film.grain_seed, 77);
        // origin + normalized * layer_size * scale
        assert!((p.lens_center_px[0] - (10.0 + 0.25 * 100.0 * 2.0)).abs() < 1e-4);
        assert!((p.lens_center_px[1] - (20.0 + 0.75 * 80.0 * 2.0)).abs() < 1e-4);
    }
}
