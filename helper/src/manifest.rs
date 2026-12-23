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

#[allow(dead_code)]
pub const FLAT_LEN: usize = 58;

pub const T_PRESET_JSON: usize = 0;

pub fn manifest() -> Value {
    json!({
        "api": 2,
        "id": EFFECT_ID,
        "name": "mos_looks",
        "category": "MOS 调色",
        "version": "1.0.0",
        "author": "MOSSLS",
        "description": "Magic Bullet Looks 风格多阶段电影调色管线：涵盖主体（曝光/对比/色温/色调/饱和/阴影/高光）、色彩与分区（青橙分离色调/三路色轮/清晰度）、镜头光学（漫射柔光/径向色差/暗角）、胶片质感（电影 S 曲线/暗部压黑/抬黑/红晕光渗/胶片颗粒）四大模块，内置 8 套电影预设并支持 preset_json 覆盖与配套 ScriptUI 编辑面板。",
        "params": [
            // Top-level preset controls
            {
                "id": "preset",
                "name": "预设",
                "type": "popup",
                "options": [
                    "自定义参数",
                    "大片青橙",
                    "赛博霓虹",
                    "跳漂白银",
                    "暖调胶片",
                    "冷峻暗调",
                    "鲜亮动漫",
                    "高对比冲击"
                ],
                "default": 0
            },
            {
                "id": "strength",
                "name": "风格强度 %",
                "type": "slider",
                "default": 100,
                "min": 0,
                "max": 100,
                "decimals": 1
            },
            {
                "id": "preset_json",
                "name": "预设 JSON 覆盖",
                "type": "text",
                "default": ""
            },

            // Stage 1: Subject
            {"id": "subject_enable", "name": "启用主体调色", "type": "checkbox", "default": true, "group": "主体调色"},
            {"id": "exposure", "name": "曝光 (EV)", "type": "slider", "default": 0, "min": -5, "max": 5, "sliderMin": -3, "sliderMax": 3, "decimals": 2, "group": "主体调色"},
            {"id": "contrast", "name": "对比度", "type": "slider", "default": 0, "min": -100, "max": 100, "decimals": 1, "group": "主体调色"},
            {"id": "temperature", "name": "色温", "type": "slider", "default": 0, "min": -100, "max": 100, "decimals": 1, "group": "主体调色"},
            {"id": "tint", "name": "色调", "type": "slider", "default": 0, "min": -100, "max": 100, "decimals": 1, "group": "主体调色"},
            {"id": "saturation", "name": "饱和度 %", "type": "slider", "default": 100, "min": 0, "max": 200, "decimals": 1, "group": "主体调色"},
            {"id": "shadows", "name": "阴影", "type": "slider", "default": 0, "min": -100, "max": 100, "decimals": 1, "group": "主体调色"},
            {"id": "highlights", "name": "高光", "type": "slider", "default": 0, "min": -100, "max": 100, "decimals": 1, "group": "主体调色"},

            // Stage 2: Matte & Color
            {"id": "color_enable", "name": "启用色彩与分区", "type": "checkbox", "default": true, "group": "色彩与分区"},
            {"id": "split_strength", "name": "分离色调强度 %", "type": "slider", "default": 0, "min": 0, "max": 100, "decimals": 1, "group": "色彩与分区"},
            {"id": "split_balance", "name": "分离色调平衡", "type": "slider", "default": 0, "min": -100, "max": 100, "decimals": 1, "group": "色彩与分区"},
            {"id": "split_shadow_color", "name": "阴影着色", "type": "color", "default": [0.12, 0.48, 0.56, 1.0], "group": "色彩与分区"},
            {"id": "split_highlight_color", "name": "高光着色", "type": "color", "default": [0.98, 0.62, 0.28, 1.0], "group": "色彩与分区"},
            {"id": "wheel_lift", "name": "阴影色轮 (Lift)", "type": "color", "default": [0.5, 0.5, 0.5, 1.0], "group": "色彩与分区"},
            {"id": "wheel_gamma", "name": "中间调色轮 (Gamma)", "type": "color", "default": [0.5, 0.5, 0.5, 1.0], "group": "色彩与分区"},
            {"id": "wheel_gain", "name": "高光色轮 (Gain)", "type": "color", "default": [0.5, 0.5, 0.5, 1.0], "group": "色彩与分区"},
            {"id": "color_wheels_ui", "name": "三路色轮与调色板", "type": "custom_ui", "height": 220.0, "default": wheels_ui::default_state_json(), "expanded": true, "group": "色彩与分区"},
            {"id": "clarity", "name": "清晰度 / 质感", "type": "slider", "default": 0, "min": -100, "max": 100, "decimals": 1, "group": "色彩与分区"},
            {"id": "clarity_radius", "name": "清晰度半径 px", "type": "slider", "default": 24, "min": 2, "max": 120, "sliderMax": 80, "decimals": 1, "group": "色彩与分区"},

            // Stage 3: Lens
            {"id": "lens_enable", "name": "启用镜头光学", "type": "checkbox", "default": true, "group": "镜头光学"},
            {"id": "diffusion_amount", "name": "漫射柔光 %", "type": "slider", "default": 0, "min": 0, "max": 100, "decimals": 1, "group": "镜头光学"},
            {"id": "diffusion_threshold", "name": "漫射阈值 %", "type": "slider", "default": 62, "min": 0, "max": 100, "decimals": 1, "group": "镜头光学"},
            {"id": "diffusion_radius", "name": "漫射半径 px", "type": "slider", "default": 28, "min": 2, "max": 160, "sliderMax": 100, "decimals": 1, "group": "镜头光学"},
            {"id": "ca_amount", "name": "径向色差", "type": "slider", "default": 0, "min": -100, "max": 100, "decimals": 1, "group": "镜头光学"},
            {"id": "vignette_amount", "name": "暗角强度 %", "type": "slider", "default": 0, "min": 0, "max": 100, "decimals": 1, "group": "镜头光学"},
            {"id": "vignette_midpoint", "name": "暗角中点 %", "type": "slider", "default": 50, "min": 0, "max": 100, "decimals": 1, "group": "镜头光学"},
            {"id": "vignette_feather", "name": "暗角羽化 %", "type": "slider", "default": 55, "min": 0, "max": 100, "decimals": 1, "group": "镜头光学"},
            {"id": "vignette_roundness", "name": "暗角圆度", "type": "slider", "default": 0, "min": -100, "max": 100, "decimals": 1, "group": "镜头光学"},
            {"id": "lens_center", "name": "镜头中心", "type": "point", "default": [0.5, 0.5], "group": "镜头光学"},

            // Stage 4: Film
            {"id": "film_enable", "name": "启用胶片质感", "type": "checkbox", "default": true, "group": "胶片质感"},
            {"id": "filmic_curve", "name": "电影 S 曲线 %", "type": "slider", "default": 0, "min": 0, "max": 100, "decimals": 1, "group": "胶片质感"},
            {"id": "crush_blacks", "name": "压黑程度 %", "type": "slider", "default": 0, "min": 0, "max": 100, "decimals": 1, "group": "胶片质感"},
            {"id": "fade_blacks", "name": "胶片抬黑 %", "type": "slider", "default": 0, "min": 0, "max": 100, "decimals": 1, "group": "胶片质感"},
            {"id": "halation_amount", "name": "胶片红晕 %", "type": "slider", "default": 0, "min": 0, "max": 100, "decimals": 1, "group": "胶片质感"},
            {"id": "halation_threshold", "name": "红晕阈值 %", "type": "slider", "default": 72, "min": 0, "max": 100, "decimals": 1, "group": "胶片质感"},
            {"id": "halation_radius", "name": "红晕半径 px", "type": "slider", "default": 22, "min": 2, "max": 140, "sliderMax": 80, "decimals": 1, "group": "胶片质感"},
            {"id": "grain_amount", "name": "颗粒强度 %", "type": "slider", "default": 0, "min": 0, "max": 100, "decimals": 1, "group": "胶片质感"},
            {"id": "grain_size", "name": "颗粒大小", "type": "slider", "default": 1.3, "min": 0.5, "max": 4.0, "decimals": 2, "group": "胶片质感"},
            {"id": "grain_color", "name": "彩色颗粒 %", "type": "slider", "default": 25, "min": 0, "max": 100, "decimals": 1, "group": "胶片质感"},
            {"id": "grain_seed", "name": "颗粒种子", "type": "slider", "default": 0, "min": 0, "max": 9999, "sliderMax": 100, "decimals": 0, "integer": true, "group": "胶片质感"},

            // Output
            {"id": "mix", "name": "总体混合 %", "type": "slider", "default": 100, "min": 0, "max": 100, "decimals": 1, "group": "输出"}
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
        },
    }
}

fn preset_from_json_value(v: &Value) -> Option<LookPreset> {
    if let Some(n) = v.as_i64() {
        return Some(LookPreset::from_index(n.clamp(0, 7) as i32));
    }
    if let Some(f) = v.as_f64().filter(|x| x.is_finite()) {
        return Some(LookPreset::from_index(f.round().clamp(0.0, 7.0) as i32));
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
        let mut flat = Vec::with_capacity(FLAT_LEN);
        let m = manifest();
        for p in m["params"].as_array().unwrap() {
            match p["type"].as_str().unwrap() {
                "slider" | "angle" | "popup" => flat.push(p["default"].as_f64().unwrap()),
                "checkbox" => flat.push(if p["default"].as_bool().unwrap() { 1.0 } else { 0.0 }),
                "point" => {
                    let arr = p["default"].as_array().unwrap();
                    flat.push(arr[0].as_f64().unwrap() * w);
                    flat.push(arr[1].as_f64().unwrap() * h);
                }
                "color" => {
                    for c in p["default"].as_array().unwrap() {
                        flat.push(c.as_f64().unwrap());
                    }
                }
                "text" | "hidden" | "custom_ui" => {}
                other => panic!("unexpected param type: {other}"),
            }
        }
        flat
    }

    #[test]
    fn manifest_schema_and_i18n_match() {
        let m = manifest();
        assert_eq!(m["api"], 2);
        assert_eq!(m["id"], EFFECT_ID);

        let params = m["params"].as_array().unwrap();
        let i18n: Value = serde_json::from_str(include_str!("i18n.json")).unwrap();
        let groups = i18n["groups"].as_object().unwrap();
        let iparams = i18n["params"].as_object().unwrap();

        let mut flat_count = 0usize;
        let mut text_count = 0usize;
        let mut seen = std::collections::HashSet::new();
        for p in params {
            let id = p["id"].as_str().unwrap();
            assert!(seen.insert(id), "duplicate param id: {id}");
            let entry = iparams.get(id).unwrap_or_else(|| panic!("missing i18n for {id}"));
            assert!(entry["name"]["zh"].is_string() && entry["name"]["en"].is_string());

            if let Some(g) = p.get("group").and_then(|v| v.as_str()) {
                let ge = groups.get(g).unwrap_or_else(|| panic!("missing i18n group: {g}"));
                assert!(ge["zh"].is_string() && ge["en"].is_string());
            }

            match p["type"].as_str().unwrap() {
                "slider" => {
                    let def = p["default"].as_f64().unwrap();
                    let min = p["min"].as_f64().unwrap();
                    let max = p["max"].as_f64().unwrap();
                    assert!(min <= def && def <= max, "bad slider range for {id}");
                    if let (Some(smin), Some(smax)) = (
                        p.get("sliderMin").and_then(|v| v.as_f64()),
                        p.get("sliderMax").and_then(|v| v.as_f64()),
                    ) {
                        assert!(smin <= smax, "bad sliderMin/Max for {id}");
                    }
                    flat_count += 1;
                }
                "popup" => {
                    let opts = p["options"].as_array().unwrap();
                    let def = p["default"].as_u64().unwrap() as usize;
                    assert!(def < opts.len(), "bad popup default for {id}");
                    let zh = entry["options"]["zh"].as_array().unwrap();
                    let en = entry["options"]["en"].as_array().unwrap();
                    assert_eq!(opts.len(), zh.len(), "zh popup len mismatch for {id}");
                    assert_eq!(opts.len(), en.len(), "en popup len mismatch for {id}");
                    flat_count += 1;
                }
                "checkbox" => flat_count += 1,
                "point" => flat_count += 2,
                "color" => flat_count += 4,
                "text" | "hidden" | "custom_ui" => text_count += 1,
                other => panic!("unexpected type {other}"),
            }
        }
        assert_eq!(flat_count, FLAT_LEN);
        assert_eq!(text_count, 2);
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
