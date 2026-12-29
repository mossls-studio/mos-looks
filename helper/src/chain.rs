// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 MOSSLS

//! Modular Magic Bullet Looks-style Tool Chain data model & renderer for `mos_looks`.
//!
//! Instead of dumping every grading slider onto the screen at once, users compose a real
//! linear pipeline (`INPUT -> Tool 1 -> Tool 2 -> ... -> OUTPUT`) by adding tools from the
//! categorized Tools library or loading a preset that populates an editable chain of tools.

use crate::engine::{self, ColorParams, FilmParams, LensParams, LookConfig, LookPreset, Params, SubjectParams};
use serde::{Deserialize, Serialize};
use std::f32::consts::TAU;

pub const PRESET_GROUP_NAMES: [&str; 5] = ["电影", "赛博", "复古", "动漫", "暗调"];
pub const TOOL_STAGE_NAMES: [&str; 4] = ["主体", "色彩", "镜头", "胶片"];

pub fn group_presets(group: u8) -> &'static [LookPreset] {
    match group {
        0 => &[
            LookPreset::BlockbusterTealOrange,
            LookPreset::Kodak2383,
            LookPreset::FujiEterna,
            LookPreset::BleachBypass,
        ],
        1 => &[
            LookPreset::CyberpunkNeon,
            LookPreset::HongKongNeon,
            LookPreset::SciFiAnamorphic,
        ],
        2 => &[
            LookPreset::WarmFilm,
            LookPreset::GoldenHour,
            LookPreset::RetroVintage,
        ],
        3 => &[LookPreset::AnimeVibrant, LookPreset::JapaneseAiry],
        _ => &[
            LookPreset::MoodyDark,
            LookPreset::HighContrastImpact,
            LookPreset::NoirBW,
        ],
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ToolKind {
    // Stage 0: Subject
    Exposure,
    WhiteBalance,
    // Stage 1: Matte / Color
    Colorista3Way,
    Mojo,
    SplitTone,
    PopClarity,
    // Stage 2: Lens
    Diffusion,
    Vignette,
    ChromaticAberration,
    AnamorphicFlare,
    Haze,
    // Stage 3: Film
    FilmCurve,
    Halation,
    FilmGrain,
}

impl ToolKind {
    pub fn stage(self) -> u8 {
        match self {
            Self::Exposure | Self::WhiteBalance => 0,
            Self::Colorista3Way | Self::Mojo | Self::SplitTone | Self::PopClarity => 1,
            Self::Diffusion | Self::Vignette | Self::ChromaticAberration | Self::AnamorphicFlare | Self::Haze => 2,
            Self::FilmCurve | Self::Halation | Self::FilmGrain => 3,
        }
    }

    pub fn stage_accent(stage: u8) -> [f32; 3] {
        match stage {
            0 => [0.27, 0.83, 0.86], // Subject MOSSLS Teal (#45D4DB)
            1 => [0.36, 0.55, 1.00], // Color MOSSLS Cobalt (#5B8DFF)
            2 => [0.65, 0.55, 0.98], // Lens Violet (#A78BFA)
            _ => [0.81, 1.00, 0.74], // Film MOSSLS Mint (#CFFFBC)
        }
    }

    /// Vivid illustrative parameters for live tool-library visual preview cards so users can
    /// immediately see what each tool does on their actual footage.
    #[allow(dead_code)]
    pub fn illustrative_preview_instance(kind: ToolKind) -> ToolInstance {
        let values = match kind {
            Self::Exposure => vec![0.95, 28.0, 22.0, -18.0],
            Self::WhiteBalance => vec![52.0, 10.0, 138.0],
            Self::Colorista3Way => vec![0.38, 0.50, 0.62, 0.52, 0.50, 0.48, 0.68, 0.54, 0.36],
            Self::Mojo => vec![88.0],
            Self::SplitTone => vec![78.0, -10.0, 198.0, 32.0],
            Self::PopClarity => vec![75.0, -15.0, 35.0],
            Self::Diffusion => vec![82.0, 48.0, 36.0],
            Self::Vignette => vec![80.0, 44.0, 52.0, 10.0],
            Self::ChromaticAberration => vec![75.0],
            Self::AnamorphicFlare => vec![92.0, 204.0],
            Self::Haze => vec![62.0],
            Self::FilmCurve => vec![12.0, 8.0, -8.0, 82.0, 18.0, 36.0],
            Self::Halation => vec![85.0, 54.0, 28.0],
            Self::FilmGrain => vec![72.0, 1.8, 35.0, 7.0],
        };
        ToolInstance {
            uid: 0,
            kind,
            enabled: true,
            values,
            curve_pts: if kind == Self::FilmCurve {
                vec![[0.0, 0.0], [0.25, 0.18], [0.75, 0.84], [1.0, 1.0]]
            } else {
                Vec::new()
            },
        }
    }

    pub fn tools_in_stage(stage: u8) -> &'static [ToolKind] {
        match stage {
            0 => &[Self::Exposure, Self::WhiteBalance],
            1 => &[Self::Colorista3Way, Self::Mojo, Self::SplitTone, Self::PopClarity],
            2 => &[Self::Diffusion, Self::Vignette, Self::ChromaticAberration, Self::AnamorphicFlare, Self::Haze],
            _ => &[Self::FilmCurve, Self::Halation, Self::FilmGrain],
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Exposure => "曝光对比",
            Self::WhiteBalance => "白平衡饱和",
            Self::Colorista3Way => "三路色轮",
            Self::Mojo => "Mojo 青橙",
            Self::SplitTone => "分离色调",
            Self::PopClarity => "清晰度",
            Self::Diffusion => "柔光扩散",
            Self::Vignette => "光学暗角",
            Self::ChromaticAberration => "径向色差",
            Self::AnamorphicFlare => "宽银幕拉丝",
            Self::Haze => "大气雾化",
            Self::FilmCurve => "胶片曲线",
            Self::Halation => "胶片红晕",
            Self::FilmGrain => "胶片颗粒",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::Exposure => "曝光",
            Self::WhiteBalance => "白平衡",
            Self::Colorista3Way => "色轮",
            Self::Mojo => "Mojo",
            Self::SplitTone => "分色",
            Self::PopClarity => "清晰",
            Self::Diffusion => "柔光",
            Self::Vignette => "暗角",
            Self::ChromaticAberration => "色差",
            Self::AnamorphicFlare => "拉丝",
            Self::Haze => "雾化",
            Self::FilmCurve => "曲线",
            Self::Halation => "红晕",
            Self::FilmGrain => "颗粒",
        }
    }

    pub fn subtitle_zh(self) -> &'static str {
        match self {
            Self::Exposure => "EV / 对比度 / 阴影与高光",
            Self::WhiteBalance => "色温 / 色调 / 饱和度",
            Self::Colorista3Way => "阴影·中间调·高光三路色轮",
            Self::Mojo => "保护肤色的电影青橙分离",
            Self::SplitTone => "暗部与高光双色染色",
            Self::PopClarity => "局部反差与明度饱和度",
            Self::Diffusion => "高光柔和光学晕散",
            Self::Vignette => "真实镜头边缘自然暗角",
            Self::ChromaticAberration => "边缘红蓝径向光学色散",
            Self::AnamorphicFlare => "高光横向宽银幕蓝光拉丝",
            Self::Haze => "空气透视与柔和雾纱",
            Self::FilmCurve => "可拖三点曲线 / S 曲线 / 抬压黑",
            Self::Halation => "胶片高光边缘暖红光渗",
            Self::FilmGrain => "确定性银盐质感颗粒",
        }
    }

    pub fn default_values(self) -> Vec<f32> {
        match self {
            // [ev, contrast, shadows, highlights]
            Self::Exposure => vec![0.0, 0.0, 0.0, 0.0],
            // [temp, tint, sat]
            Self::WhiteBalance => vec![0.0, 0.0, 100.0],
            // [lift_r, lift_g, lift_b, gamma_r, gamma_g, gamma_b, gain_r, gain_g, gain_b]
            Self::Colorista3Way => vec![0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5],
            // [mojo_strength]
            Self::Mojo => vec![45.0],
            // [strength, balance, sh_hue, hi_hue]
            Self::SplitTone => vec![45.0, 0.0, 195.0, 32.0],
            // [clarity, sh_sat, hi_sat]
            Self::PopClarity => vec![25.0, 0.0, 0.0],
            // [amount, threshold, radius]
            Self::Diffusion => vec![30.0, 62.0, 28.0],
            // [amount, midpoint, feather, roundness]
            Self::Vignette => vec![40.0, 50.0, 55.0, 0.0],
            // [ca_amount]
            Self::ChromaticAberration => vec![18.0],
            // [amount, hue]
            Self::AnamorphicFlare => vec![45.0, 210.0],
            // [amount]
            Self::Haze => vec![28.0],
            // [tone_black, tone_mid, tone_white, filmic_curve, crush_blacks, fade_blacks]
            Self::FilmCurve => vec![0.0, 0.0, 0.0, 35.0, 0.0, 0.0],
            // [amount, threshold, radius]
            Self::Halation => vec![28.0, 68.0, 22.0],
            // [amount, size, color, seed]
            Self::FilmGrain => vec![22.0, 1.3, 25.0, 0.0],
        }
    }
}

pub struct ToolSliderSpec {
    pub label: &'static str,
    pub idx: usize,
    pub min: f32,
    pub max: f32,
    pub def: f32,
    pub decimals: u8,
    pub left: [f32; 3],
    pub right: [f32; 3],
    pub is_hue: bool,
}

const S_EXPOSURE: &[ToolSliderSpec] = &[
    ToolSliderSpec { label: "曝光 EV", idx: 0, min: -3.0, max: 3.0, def: 0.0, decimals: 2, left: [0.06, 0.07, 0.09], right: [0.94, 0.94, 0.96], is_hue: false },
    ToolSliderSpec { label: "对比度", idx: 1, min: -100.0, max: 100.0, def: 0.0, decimals: 0, left: [0.30, 0.32, 0.36], right: [0.96, 0.97, 0.99], is_hue: false },
    ToolSliderSpec { label: "阴影", idx: 2, min: -100.0, max: 100.0, def: 0.0, decimals: 0, left: [0.04, 0.05, 0.07], right: [0.64, 0.68, 0.76], is_hue: false },
    ToolSliderSpec { label: "高光", idx: 3, min: -100.0, max: 100.0, def: 0.0, decimals: 0, left: [0.28, 0.30, 0.34], right: [0.98, 0.96, 0.90], is_hue: false },
];

const S_WB: &[ToolSliderSpec] = &[
    ToolSliderSpec { label: "色温", idx: 0, min: -100.0, max: 100.0, def: 0.0, decimals: 0, left: [0.22, 0.56, 0.96], right: [0.96, 0.58, 0.22], is_hue: false },
    ToolSliderSpec { label: "色调", idx: 1, min: -100.0, max: 100.0, def: 0.0, decimals: 0, left: [0.24, 0.82, 0.44], right: [0.92, 0.30, 0.72], is_hue: false },
    ToolSliderSpec { label: "饱和度", idx: 2, min: 0.0, max: 200.0, def: 100.0, decimals: 0, left: [0.34, 0.36, 0.40], right: [0.96, 0.76, 0.26], is_hue: false },
];

const S_MOJO: &[ToolSliderSpec] = &[
    ToolSliderSpec { label: "青橙强度", idx: 0, min: 0.0, max: 100.0, def: 45.0, decimals: 0, left: [0.18, 0.56, 0.66], right: [0.96, 0.60, 0.28], is_hue: false },
];

const S_SPLIT: &[ToolSliderSpec] = &[
    ToolSliderSpec { label: "染色强度", idx: 0, min: 0.0, max: 100.0, def: 45.0, decimals: 0, left: [0.20, 0.22, 0.28], right: [0.95, 0.76, 0.38], is_hue: false },
    ToolSliderSpec { label: "冷暖平衡", idx: 1, min: -100.0, max: 100.0, def: 0.0, decimals: 0, left: [0.16, 0.46, 0.64], right: [0.96, 0.64, 0.28], is_hue: false },
    ToolSliderSpec { label: "暗部色相", idx: 2, min: 0.0, max: 360.0, def: 195.0, decimals: 0, left: [0.9, 0.2, 0.2], right: [0.9, 0.2, 0.2], is_hue: true },
    ToolSliderSpec { label: "高光色相", idx: 3, min: 0.0, max: 360.0, def: 32.0, decimals: 0, left: [0.9, 0.2, 0.2], right: [0.9, 0.2, 0.2], is_hue: true },
];

const S_POP: &[ToolSliderSpec] = &[
    ToolSliderSpec { label: "清晰度", idx: 0, min: -100.0, max: 100.0, def: 25.0, decimals: 0, left: [0.28, 0.30, 0.34], right: [0.92, 0.94, 0.98], is_hue: false },
    ToolSliderSpec { label: "暗部饱和", idx: 1, min: -100.0, max: 100.0, def: 0.0, decimals: 0, left: [0.14, 0.16, 0.20], right: [0.28, 0.72, 0.80], is_hue: false },
    ToolSliderSpec { label: "高光饱和", idx: 2, min: -100.0, max: 100.0, def: 0.0, decimals: 0, left: [0.42, 0.42, 0.46], right: [0.98, 0.78, 0.34], is_hue: false },
];

const S_DIFF: &[ToolSliderSpec] = &[
    ToolSliderSpec { label: "扩散强度", idx: 0, min: 0.0, max: 100.0, def: 30.0, decimals: 0, left: [0.18, 0.19, 0.23], right: [0.98, 0.92, 0.78], is_hue: false },
    ToolSliderSpec { label: "触发阈值", idx: 1, min: 0.0, max: 100.0, def: 62.0, decimals: 0, left: [0.12, 0.14, 0.18], right: [0.88, 0.90, 0.94], is_hue: false },
    ToolSliderSpec { label: "扩散半径", idx: 2, min: 2.0, max: 100.0, def: 28.0, decimals: 0, left: [0.18, 0.20, 0.24], right: [0.76, 0.80, 0.88], is_hue: false },
];

const S_VIG: &[ToolSliderSpec] = &[
    ToolSliderSpec { label: "暗角强度", idx: 0, min: 0.0, max: 100.0, def: 40.0, decimals: 0, left: [0.34, 0.36, 0.42], right: [0.06, 0.06, 0.08], is_hue: false },
    ToolSliderSpec { label: "暗角中点", idx: 1, min: 0.0, max: 100.0, def: 50.0, decimals: 0, left: [0.10, 0.11, 0.14], right: [0.84, 0.86, 0.92], is_hue: false },
    ToolSliderSpec { label: "羽化范围", idx: 2, min: 2.0, max: 100.0, def: 55.0, decimals: 0, left: [0.22, 0.24, 0.28], right: [0.78, 0.80, 0.86], is_hue: false },
    ToolSliderSpec { label: "圆度", idx: 3, min: -100.0, max: 100.0, def: 0.0, decimals: 0, left: [0.24, 0.28, 0.36], right: [0.72, 0.56, 0.98], is_hue: false },
];

const S_CA: &[ToolSliderSpec] = &[
    ToolSliderSpec { label: "色差偏移", idx: 0, min: -100.0, max: 100.0, def: 18.0, decimals: 0, left: [0.26, 0.56, 0.96], right: [0.96, 0.34, 0.36], is_hue: false },
];

const S_FLARE: &[ToolSliderSpec] = &[
    ToolSliderSpec { label: "拉丝强度", idx: 0, min: 0.0, max: 100.0, def: 45.0, decimals: 0, left: [0.14, 0.18, 0.26], right: [0.30, 0.72, 1.00], is_hue: false },
    ToolSliderSpec { label: "拉丝色相", idx: 1, min: 0.0, max: 360.0, def: 210.0, decimals: 0, left: [0.9, 0.2, 0.2], right: [0.9, 0.2, 0.2], is_hue: true },
];

const S_HAZE: &[ToolSliderSpec] = &[
    ToolSliderSpec { label: "雾化浓度", idx: 0, min: 0.0, max: 100.0, def: 28.0, decimals: 0, left: [0.14, 0.15, 0.18], right: [0.80, 0.78, 0.74], is_hue: false },
];

const S_CURVE: &[ToolSliderSpec] = &[
    ToolSliderSpec { label: "S 曲线", idx: 3, min: 0.0, max: 100.0, def: 35.0, decimals: 0, left: [0.20, 0.22, 0.26], right: [0.95, 0.76, 0.38], is_hue: false },
    ToolSliderSpec { label: "压黑程度", idx: 4, min: 0.0, max: 100.0, def: 0.0, decimals: 0, left: [0.28, 0.30, 0.34], right: [0.04, 0.04, 0.06], is_hue: false },
    ToolSliderSpec { label: "胶片抬黑", idx: 5, min: 0.0, max: 100.0, def: 0.0, decimals: 0, left: [0.05, 0.06, 0.08], right: [0.48, 0.50, 0.54], is_hue: false },
];

const S_HAL: &[ToolSliderSpec] = &[
    ToolSliderSpec { label: "红晕强度", idx: 0, min: 0.0, max: 100.0, def: 28.0, decimals: 0, left: [0.20, 0.14, 0.14], right: [0.98, 0.34, 0.18], is_hue: false },
    ToolSliderSpec { label: "触发阈值", idx: 1, min: 0.0, max: 100.0, def: 68.0, decimals: 0, left: [0.12, 0.14, 0.18], right: [0.92, 0.86, 0.74], is_hue: false },
    ToolSliderSpec { label: "晕散半径", idx: 2, min: 2.0, max: 100.0, def: 22.0, decimals: 0, left: [0.20, 0.16, 0.16], right: [0.94, 0.56, 0.34], is_hue: false },
];

const S_GRAIN: &[ToolSliderSpec] = &[
    ToolSliderSpec { label: "颗粒强度", idx: 0, min: 0.0, max: 100.0, def: 22.0, decimals: 0, left: [0.18, 0.20, 0.24], right: [0.78, 0.76, 0.72], is_hue: false },
    ToolSliderSpec { label: "颗粒大小", idx: 1, min: 0.5, max: 4.0, def: 1.3, decimals: 2, left: [0.18, 0.20, 0.24], right: [0.72, 0.76, 0.84], is_hue: false },
    ToolSliderSpec { label: "彩色比例", idx: 2, min: 0.0, max: 100.0, def: 25.0, decimals: 0, left: [0.34, 0.36, 0.40], right: [0.92, 0.56, 0.34], is_hue: false },
    ToolSliderSpec { label: "随机种子", idx: 3, min: 0.0, max: 999.0, def: 0.0, decimals: 0, left: [0.18, 0.20, 0.24], right: [0.64, 0.70, 0.80], is_hue: false },
];

pub fn tool_sliders(kind: ToolKind) -> &'static [ToolSliderSpec] {
    match kind {
        ToolKind::Exposure => S_EXPOSURE,
        ToolKind::WhiteBalance => S_WB,
        ToolKind::Colorista3Way => &[],
        ToolKind::Mojo => S_MOJO,
        ToolKind::SplitTone => S_SPLIT,
        ToolKind::PopClarity => S_POP,
        ToolKind::Diffusion => S_DIFF,
        ToolKind::Vignette => S_VIG,
        ToolKind::ChromaticAberration => S_CA,
        ToolKind::AnamorphicFlare => S_FLARE,
        ToolKind::Haze => S_HAZE,
        ToolKind::FilmCurve => S_CURVE,
        ToolKind::Halation => S_HAL,
        ToolKind::FilmGrain => S_GRAIN,
    }
}

pub fn default_curve_pts() -> Vec<[f32; 2]> {
    vec![[0.0, 0.0], [0.5, 0.5], [1.0, 1.0]]
}

/// Returns strictly X-sorted, clamped `[0, 1]` control points for a `FilmCurve` tool.
/// Backward-compatible: migrates legacy `tone_black / tone_mid / tone_white` when `curve_pts` is empty.
pub fn effective_curve_pts(tool: &ToolInstance) -> Vec<[f32; 2]> {
    if tool.curve_pts.len() >= 2 {
        let mut pts: Vec<[f32; 2]> = tool
            .curve_pts
            .iter()
            .filter(|p| p[0].is_finite() && p[1].is_finite())
            .map(|p| [p[0].clamp(0.0, 1.0), p[1].clamp(0.0, 1.0)])
            .collect();
        pts.sort_by(|a, b| a[0].total_cmp(&b[0]));
        if pts.len() >= 2 {
            // Ensure strictly increasing X spacing
            for i in 1..pts.len() {
                if pts[i][0] <= pts[i - 1][0] + 1e-4 {
                    pts[i][0] = (pts[i - 1][0] + 1e-4).min(1.0);
                }
            }
            return pts;
        }
    }
    let tb = tool.val(0) / 50.0;
    let tm = tool.val(1) / 50.0;
    let tw = tool.val(2) / 50.0;
    if tb.abs() > 1e-3 || tm.abs() > 1e-3 || tw.abs() > 1e-3 {
        vec![
            [0.0, engine::apply_weighted_tone(0.0, tb, tm, tw).clamp(0.0, 1.0)],
            [0.5, engine::apply_weighted_tone(0.5, tb, tm, tw).clamp(0.0, 1.0)],
            [1.0, engine::apply_weighted_tone(1.0, tb, tm, tw).clamp(0.0, 1.0)],
        ]
    } else {
        default_curve_pts()
    }
}

fn is_identity_curve(pts: &[[f32; 2]]) -> bool {
    pts.iter().all(|p| (p[0] - p[1]).abs() < 1e-3)
}

/// Fritsch-Carlson monotone cubic Hermite spline evaluation.
/// Guaranteed C1-smooth, strictly free of overshoot, and safe on arbitrary X-sorted points.
pub fn eval_monotone_spline(pts: &[[f32; 2]], x: f32) -> f32 {
    if pts.is_empty() {
        return x.clamp(0.0, 1.0);
    }
    if pts.len() == 1 {
        return pts[0][1].clamp(0.0, 1.0);
    }
    let n = pts.len();
    if x <= pts[0][0] {
        return pts[0][1].clamp(0.0, 1.0);
    }
    if x >= pts[n - 1][0] {
        return pts[n - 1][1].clamp(0.0, 1.0);
    }

    // Secant slopes & interval widths
    let mut dx = vec![0.0_f32; n - 1];
    let mut m = vec![0.0_f32; n - 1];
    for i in 0..(n - 1) {
        let h = (pts[i + 1][0] - pts[i][0]).max(1e-5);
        dx[i] = h;
        m[i] = (pts[i + 1][1] - pts[i][1]) / h;
    }

    // Initial tangents
    let mut tang = vec![0.0_f32; n];
    tang[0] = m[0];
    tang[n - 1] = m[n - 2];
    for i in 1..(n - 1) {
        if m[i - 1] * m[i] <= 0.0 {
            tang[i] = 0.0;
        } else {
            tang[i] = (m[i - 1] + m[i]) * 0.5;
        }
    }

    // Fritsch-Carlson monotonicity clamp
    for i in 0..(n - 1) {
        if m[i].abs() < 1e-6 {
            tang[i] = 0.0;
            tang[i + 1] = 0.0;
        } else {
            let a = tang[i] / m[i];
            let b = tang[i + 1] / m[i];
            let s = a * a + b * b;
            if s > 9.0 {
                let tau = 3.0 / s.sqrt();
                tang[i] = tau * a * m[i];
                tang[i + 1] = tau * b * m[i];
            }
        }
    }

    // Find active segment
    let mut seg = 0usize;
    for i in 0..(n - 1) {
        if x >= pts[i][0] && x <= pts[i + 1][0] {
            seg = i;
            break;
        }
    }

    let h = dx[seg];
    let t = ((x - pts[seg][0]) / h).clamp(0.0, 1.0);
    let t2 = t * t;
    let t3 = t2 * t;
    let h00 = 2.0 * t3 - 3.0 * t2 + 1.0;
    let h10 = t3 - 2.0 * t2 + t;
    let h01 = -2.0 * t3 + 3.0 * t2;
    let h11 = t3 - t2;
    (h00 * pts[seg][1] + h10 * h * tang[seg] + h01 * pts[seg + 1][1] + h11 * h * tang[seg + 1])
        .clamp(0.0, 1.0)
}

pub fn bake_monotone_curve_lut(pts: &[[f32; 2]]) -> [f32; 256] {
    let mut lut = [0.0_f32; 256];
    for (i, slot) in lut.iter_mut().enumerate() {
        let x = i as f32 / 255.0;
        *slot = eval_monotone_spline(pts, x);
    }
    lut
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ToolInstance {
    pub uid: u32,
    pub kind: ToolKind,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub values: Vec<f32>,
    #[serde(default)]
    pub curve_pts: Vec<[f32; 2]>,
}

fn default_true() -> bool {
    true
}

impl ToolInstance {
    pub fn new(uid: u32, kind: ToolKind) -> Self {
        Self {
            uid,
            kind,
            enabled: true,
            values: kind.default_values(),
            curve_pts: if kind == ToolKind::FilmCurve { default_curve_pts() } else { Vec::new() },
        }
    }

    pub fn val(&self, idx: usize) -> f32 {
        let defs = self.kind.default_values();
        self.values
            .get(idx)
            .copied()
            .filter(|v| v.is_finite())
            .unwrap_or_else(|| defs.get(idx).copied().unwrap_or(0.0))
    }

    pub fn set_val(&mut self, idx: usize, v: f32) {
        let defs = self.kind.default_values();
        if self.values.len() < defs.len() {
            self.values.resize(defs.len(), 0.0);
        }
        if idx < self.values.len() {
            self.values[idx] = if v.is_finite() { v } else { 0.0 };
        }
    }

    pub fn reset(&mut self) {
        self.values = self.kind.default_values();
        self.curve_pts = if self.kind == ToolKind::FilmCurve { default_curve_pts() } else { Vec::new() };
    }

    pub fn to_look_config(&self) -> LookConfig {
        let mut cfg = LookConfig::neutral();
        match self.kind {
            ToolKind::Exposure => {
                cfg.subject = SubjectParams {
                    enabled: true,
                    exposure_ev: self.val(0).clamp(-5.0, 5.0),
                    contrast: self.val(1).clamp(-100.0, 100.0),
                    shadows: self.val(2).clamp(-100.0, 100.0),
                    highlights: self.val(3).clamp(-100.0, 100.0),
                    ..SubjectParams::neutral()
                };
            }
            ToolKind::WhiteBalance => {
                cfg.subject = SubjectParams {
                    enabled: true,
                    temperature: self.val(0).clamp(-100.0, 100.0),
                    tint: self.val(1).clamp(-100.0, 100.0),
                    saturation: self.val(2).clamp(0.0, 200.0),
                    ..SubjectParams::neutral()
                };
            }
            ToolKind::Colorista3Way => {
                cfg.color = ColorParams {
                    enabled: true,
                    wheel_lift: [self.val(0).clamp(0.0, 1.0), self.val(1).clamp(0.0, 1.0), self.val(2).clamp(0.0, 1.0)],
                    wheel_gamma: [self.val(3).clamp(0.0, 1.0), self.val(4).clamp(0.0, 1.0), self.val(5).clamp(0.0, 1.0)],
                    wheel_gain: [self.val(6).clamp(0.0, 1.0), self.val(7).clamp(0.0, 1.0), self.val(8).clamp(0.0, 1.0)],
                    ..ColorParams::neutral()
                };
            }
            ToolKind::Mojo => {
                cfg.color = ColorParams {
                    enabled: true,
                    mojo_strength: self.val(0).clamp(0.0, 100.0),
                    ..ColorParams::neutral()
                };
            }
            ToolKind::SplitTone => {
                cfg.color = ColorParams {
                    enabled: true,
                    split_strength: self.val(0).clamp(0.0, 100.0),
                    split_balance: self.val(1).clamp(-100.0, 100.0),
                    split_shadow_color: hue_to_rgb(self.val(2), 0.78, 0.62),
                    split_highlight_color: hue_to_rgb(self.val(3), 0.78, 0.96),
                    ..ColorParams::neutral()
                };
            }
            ToolKind::PopClarity => {
                cfg.color = ColorParams {
                    enabled: true,
                    clarity: self.val(0).clamp(-100.0, 100.0),
                    sat_by_lum_shadow: self.val(1).clamp(-100.0, 100.0),
                    sat_by_lum_high: self.val(2).clamp(-100.0, 100.0),
                    ..ColorParams::neutral()
                };
            }
            ToolKind::Diffusion => {
                cfg.lens = LensParams {
                    enabled: true,
                    diffusion_amount: self.val(0).clamp(0.0, 100.0),
                    diffusion_threshold: self.val(1).clamp(0.0, 100.0),
                    diffusion_radius: self.val(2).clamp(2.0, 160.0),
                    ..LensParams::neutral()
                };
            }
            ToolKind::Vignette => {
                cfg.lens = LensParams {
                    enabled: true,
                    vignette_amount: self.val(0).clamp(0.0, 100.0),
                    vignette_midpoint: self.val(1).clamp(0.0, 100.0),
                    vignette_feather: self.val(2).clamp(2.0, 100.0),
                    vignette_roundness: self.val(3).clamp(-100.0, 100.0),
                    ..LensParams::neutral()
                };
            }
            ToolKind::ChromaticAberration => {
                cfg.lens = LensParams {
                    enabled: true,
                    ca_amount: self.val(0).clamp(-100.0, 100.0),
                    ..LensParams::neutral()
                };
            }
            ToolKind::AnamorphicFlare => {
                cfg.lens = LensParams {
                    enabled: true,
                    anamorphic_flare: self.val(0).clamp(0.0, 100.0),
                    anamorphic_color: hue_to_rgb(self.val(1), 0.72, 1.0),
                    ..LensParams::neutral()
                };
            }
            ToolKind::Haze => {
                cfg.lens = LensParams {
                    enabled: true,
                    haze_amount: self.val(0).clamp(0.0, 100.0),
                    ..LensParams::neutral()
                };
            }
            ToolKind::FilmCurve => {
                let pts = effective_curve_pts(self);
                let custom_lut = if !is_identity_curve(&pts) {
                    Some(bake_monotone_curve_lut(&pts))
                } else {
                    None
                };
                cfg.film = FilmParams {
                    enabled: true,
                    tone_black: 0.0,
                    tone_mid: 0.0,
                    tone_white: 0.0,
                    filmic_curve: self.val(3).clamp(0.0, 100.0),
                    crush_blacks: self.val(4).clamp(0.0, 100.0),
                    fade_blacks: self.val(5).clamp(0.0, 100.0),
                    custom_curve_lut: custom_lut,
                    ..FilmParams::neutral()
                };
            }
            ToolKind::Halation => {
                cfg.film = FilmParams {
                    enabled: true,
                    halation_amount: self.val(0).clamp(0.0, 100.0),
                    halation_threshold: self.val(1).clamp(0.0, 100.0),
                    halation_radius: self.val(2).clamp(2.0, 140.0),
                    ..FilmParams::neutral()
                };
            }
            ToolKind::FilmGrain => {
                cfg.film = FilmParams {
                    enabled: true,
                    grain_amount: self.val(0).clamp(0.0, 100.0),
                    grain_size: self.val(1).clamp(0.5, 4.0),
                    grain_color: self.val(2).clamp(0.0, 100.0),
                    grain_seed: self.val(3).round().clamp(0.0, 9999.0) as u32,
                    ..FilmParams::neutral()
                };
            }
        }
        cfg
    }
}

pub fn hue_to_rgb(deg: f32, sat: f32, val: f32) -> [f32; 3] {
    let h6 = (deg / 360.0).rem_euclid(1.0) * 6.0;
    let i = h6.floor() as i32;
    let f = h6 - i as f32;
    let p = val * (1.0 - sat);
    let q = val * (1.0 - sat * f);
    let t = val * (1.0 - sat * (1.0 - f));
    match i.rem_euclid(6) {
        0 => [val, t, p],
        1 => [q, val, p],
        2 => [p, val, t],
        3 => [p, q, val],
        4 => [t, p, val],
        _ => [val, p, q],
    }
}

fn rgb_to_hue_deg(rgb: [f32; 3]) -> f32 {
    let (r, g, b) = (rgb[0].clamp(0.0, 1.0), rgb[1].clamp(0.0, 1.0), rgb[2].clamp(0.0, 1.0));
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    if d < 1e-5 {
        return 0.0;
    }
    let h = if (max - r).abs() < 1e-5 {
        ((g - b) / d).rem_euclid(6.0)
    } else if (max - g).abs() < 1e-5 {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    (h * 60.0).rem_euclid(360.0)
}

/// Decompose a `LookPreset` into a real editable Magic Bullet Looks-style chain of modular tools.
pub fn preset_to_tool_chain(preset: LookPreset, next_uid: &mut u32) -> Vec<ToolInstance> {
    if preset == LookPreset::Custom {
        return Vec::new();
    }
    let cfg = preset.config();
    let mut out = Vec::new();
    let mut push = |kind: ToolKind, values: Vec<f32>| {
        let uid = *next_uid;
        *next_uid = next_uid.saturating_add(1);
        out.push(ToolInstance {
            uid,
            kind,
            enabled: true,
            values,
            curve_pts: if kind == ToolKind::FilmCurve { default_curve_pts() } else { Vec::new() },
        });
    };

    let s = &cfg.subject;
    if s.exposure_ev.abs() > 1e-3 || s.contrast.abs() > 1e-2 || s.shadows.abs() > 1e-2 || s.highlights.abs() > 1e-2 {
        push(ToolKind::Exposure, vec![s.exposure_ev, s.contrast, s.shadows, s.highlights]);
    }
    if s.temperature.abs() > 1e-2 || s.tint.abs() > 1e-2 || (s.saturation - 100.0).abs() > 1e-2 {
        push(ToolKind::WhiteBalance, vec![s.temperature, s.tint, s.saturation]);
    }

    let c = &cfg.color;
    if c.split_strength > 1e-2 {
        push(
            ToolKind::SplitTone,
            vec![
                c.split_strength,
                c.split_balance,
                rgb_to_hue_deg(c.split_shadow_color).round(),
                rgb_to_hue_deg(c.split_highlight_color).round(),
            ],
        );
    }
    if !c.wheels_neutral() {
        push(
            ToolKind::Colorista3Way,
            vec![
                c.wheel_lift[0], c.wheel_lift[1], c.wheel_lift[2],
                c.wheel_gamma[0], c.wheel_gamma[1], c.wheel_gamma[2],
                c.wheel_gain[0], c.wheel_gain[1], c.wheel_gain[2],
            ],
        );
    }
    if c.clarity.abs() > 1e-2 {
        push(ToolKind::PopClarity, vec![c.clarity, c.sat_by_lum_shadow, c.sat_by_lum_high]);
    }

    let l = &cfg.lens;
    if l.diffusion_amount > 1e-2 {
        push(ToolKind::Diffusion, vec![l.diffusion_amount, l.diffusion_threshold, l.diffusion_radius]);
    }
    if l.ca_amount.abs() > 1e-2 {
        push(ToolKind::ChromaticAberration, vec![l.ca_amount]);
    }
    if l.vignette_amount > 1e-2 {
        push(ToolKind::Vignette, vec![l.vignette_amount, l.vignette_midpoint, l.vignette_feather, l.vignette_roundness]);
    }

    let f = &cfg.film;
    if f.filmic_curve > 1e-2 || f.crush_blacks > 1e-2 || f.fade_blacks > 1e-2 {
        push(ToolKind::FilmCurve, vec![0.0, 0.0, 0.0, f.filmic_curve, f.crush_blacks, f.fade_blacks]);
    }
    if f.halation_amount > 1e-2 {
        push(ToolKind::Halation, vec![f.halation_amount, f.halation_threshold, f.halation_radius]);
    }
    if f.grain_amount > 1e-2 {
        push(ToolKind::FilmGrain, vec![f.grain_amount, f.grain_size, f.grain_color, f.grain_seed as f32]);
    }
    out
}

/// Render an ordered `ToolInstance` chain in place onto premultiplied RGBA `f32` pixels (`w*h*4`).
/// Unpremultiplies and re-premultiplies only once regardless of chain length.
pub fn render_chain(
    px: &mut [f32],
    w: usize,
    h: usize,
    tools: &[ToolInstance],
    strength: f32,
    time: f64,
    scale: f32,
    layer_size: [f32; 2],
    lens_center_px: [f32; 2],
) -> Result<(), String> {
    let n = w.checked_mul(h).ok_or_else(|| "frame dimensions overflow".to_owned())?;
    let expected = n.checked_mul(4).ok_or_else(|| "frame buffer size overflow".to_owned())?;
    if px.len() < expected {
        return Err(format!("buffer too small: got {}, expected {expected}", px.len()));
    }
    let eff = strength.clamp(0.0, 1.0);
    if n == 0 || eff <= 0.0 || !tools.iter().any(|t| t.enabled) {
        return Ok(());
    }

    let orig_snap = if eff < 0.9999 { Some(px[..expected].to_vec()) } else { None };
    let mut rgb = vec![0.0_f32; n * 3];
    let mut alpha = vec![0.0_f32; n];
    for i in 0..n {
        let pi = i * 4;
        let a = px[pi + 3].clamp(0.0, 1.0);
        let a = if a.is_finite() { a } else { 0.0 };
        alpha[i] = a;
        if a > 1e-6 {
            let inv = 1.0 / a;
            rgb[i * 3] = (px[pi] * inv).max(0.0);
            rgb[i * 3 + 1] = (px[pi + 1] * inv).max(0.0);
            rgb[i * 3 + 2] = (px[pi + 2] * inv).max(0.0);
        }
    }

    let safe_scale = if scale.is_finite() && scale > 0.0 { scale } else { 1.0 };
    for tool in tools {
        if !tool.enabled {
            continue;
        }
        let cfg = tool.to_look_config();
        if cfg.is_neutral() {
            continue;
        }
        let params = Params {
            preset: LookPreset::Custom,
            strength: 1.0,
            mix: 1.0,
            time,
            scale: safe_scale,
            origin: [0.0, 0.0],
            layer_size,
            lens_center_px,
            look: cfg,
        };
        engine::apply_look_rgb(&mut rgb, &alpha, w, h, &params, safe_scale, &params.look);
    }

    for i in 0..n {
        let a = alpha[i];
        let oi = i * 4;
        if a <= 1e-6 {
            px[oi] = 0.0;
            px[oi + 1] = 0.0;
            px[oi + 2] = 0.0;
            px[oi + 3] = 0.0;
            continue;
        }
        let pr = rgb[i * 3].max(0.0) * a;
        let pg = rgb[i * 3 + 1].max(0.0) * a;
        let pb = rgb[i * 3 + 2].max(0.0) * a;
        if let Some(orig) = orig_snap.as_deref() {
            let inv = 1.0 - eff;
            px[oi] = orig[oi] * inv + pr * eff;
            px[oi + 1] = orig[oi + 1] * inv + pg * eff;
            px[oi + 2] = orig[oi + 2] * inv + pb * eff;
            px[oi + 3] = orig[oi + 3];
        } else {
            px[oi] = pr;
            px[oi + 1] = pg;
            px[oi + 2] = pb;
            px[oi + 3] = a;
        }
    }
    let _ = TAU;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_chain_is_identity_and_preset_decomposes_to_editable_tools() {
        let src: Vec<f32> = (0..64 * 36).flat_map(|_| [0.4, 0.5, 0.6, 1.0]).collect();
        let mut out = src.clone();
        render_chain(&mut out, 64, 36, &[], 1.0, 0.0, 1.0, [64.0, 36.0], [32.0, 18.0]).unwrap();
        assert_eq!(out, src);

        let mut uid = 1u32;
        let tools = preset_to_tool_chain(LookPreset::BlockbusterTealOrange, &mut uid);
        assert!(tools.len() >= 4, "preset should decompose into multiple editable tools");
        assert!(tools.iter().any(|t| t.kind == ToolKind::Vignette));
        assert!(tools.iter().any(|t| t.kind == ToolKind::SplitTone || t.kind == ToolKind::Colorista3Way));

        let mut graded = src.clone();
        render_chain(&mut graded, 64, 36, &tools, 1.0, 0.0, 1.0, [64.0, 36.0], [32.0, 18.0]).unwrap();
        assert!(graded != src);
    }

    #[test]
    fn monotone_spline_is_monotonic_bounded_and_matches_engine() {
        let pts = vec![[0.0, 0.05], [0.25, 0.12], [0.60, 0.72], [1.0, 0.96]];
        let lut = bake_monotone_curve_lut(&pts);
        for i in 0..255 {
            assert!(lut[i] >= 0.0 && lut[i] <= 1.0, "out of bounds at {i}: {}", lut[i]);
            assert!(lut[i + 1] + 1e-5 >= lut[i], "non-monotonic at {i}: {} -> {}", lut[i], lut[i + 1]);
        }
        // Control points hit exactly
        for &[x, y] in &pts {
            let v = eval_monotone_spline(&pts, x);
            assert!((v - y).abs() < 1e-4, "mismatch at {x}: got {v}, expected {y}");
        }
        // Engine parity check for neutral filmic/crush/fade
        let mut tool = ToolInstance::new(1, ToolKind::FilmCurve);
        tool.curve_pts = pts.clone();
        tool.set_val(3, 0.0);
        tool.set_val(4, 0.0);
        tool.set_val(5, 0.0);
        let mut px = vec![0.25, 0.60, 0.0, 1.0];
        render_chain(&mut px, 1, 1, &[tool], 1.0, 0.0, 1.0, [1.0, 1.0], [0.5, 0.5]).unwrap();
        assert!((px[0] - eval_monotone_spline(&pts, 0.25)).abs() < 0.005);
        assert!((px[1] - eval_monotone_spline(&pts, 0.60)).abs() < 0.005);
        assert!((px[2] - eval_monotone_spline(&pts, 0.0)).abs() < 0.005);
    }
}
