// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 MOSSLS

//! Pure-Rust multi-stage cinematic grading engine for `mos_looks` (`mos.looks`).
//!
//! Strictly decoupled from EffectCraft's Helper protocol, `serde_json`, `std::io`, and `lang`
//! so it can migrate cleanly to `storytold/craft-extensions` or WebAssembly/native plug-in APIs.
//!
//! Pipeline (Magic Bullet Looks-inspired 4-stage optical order):
//! 1. Subject        - Linear-light EV exposure, WB temp/tint, shadows/highlights, contrast, saturation
//! 2. Matte / Color  - Teal & Orange split-tone, 3-way Lift/Gamma/Gain wheels, local Clarity / Pop
//! 3. Lens           - Radial chromatic aberration, bright-pass diffusion haze, radial vignette
//! 4. Film           - Red-orange halation, filmic S-curve, crush/fade blacks, deterministic grain

use crate::blur;
use std::thread;

#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum LookPreset {
    Custom = 0,
    BlockbusterTealOrange = 1,
    CyberpunkNeon = 2,
    BleachBypass = 3,
    WarmFilm = 4,
    MoodyDark = 5,
    AnimeVibrant = 6,
    HighContrastImpact = 7,
    Kodak2383 = 8,
    FujiEterna = 9,
    JapaneseAiry = 10,
    HongKongNeon = 11,
    NoirBW = 12,
    GoldenHour = 13,
    SciFiAnamorphic = 14,
    RetroVintage = 15,
}

impl LookPreset {
    #[allow(dead_code)]
    pub const COUNT: usize = 16;

    pub fn from_index(idx: i32) -> Self {
        match idx {
            1 => Self::BlockbusterTealOrange,
            2 => Self::CyberpunkNeon,
            3 => Self::BleachBypass,
            4 => Self::WarmFilm,
            5 => Self::MoodyDark,
            6 => Self::AnimeVibrant,
            7 => Self::HighContrastImpact,
            8 => Self::Kodak2383,
            9 => Self::FujiEterna,
            10 => Self::JapaneseAiry,
            11 => Self::HongKongNeon,
            12 => Self::NoirBW,
            13 => Self::GoldenHour,
            14 => Self::SciFiAnamorphic,
            15 => Self::RetroVintage,
            _ => Self::Custom,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Custom => "自定义",
            Self::BlockbusterTealOrange => "大片青橙",
            Self::CyberpunkNeon => "赛博霓虹",
            Self::BleachBypass => "跳漂白银",
            Self::WarmFilm => "暖调胶片",
            Self::MoodyDark => "冷峻暗调",
            Self::AnimeVibrant => "鲜亮动漫",
            Self::HighContrastImpact => "高对比冲击",
            Self::Kodak2383 => "柯达 2383",
            Self::FujiEterna => "富士 Eterna",
            Self::JapaneseAiry => "日系清透",
            Self::HongKongNeon => "港风霓虹",
            Self::NoirBW => "黑白诺瓦",
            Self::GoldenHour => "黄金时刻",
            Self::SciFiAnamorphic => "科幻宽银幕",
            Self::RetroVintage => "复古怀旧",
        }
    }

    pub fn config(self) -> LookConfig {
        match self {
            Self::Custom => LookConfig::neutral(),
            Self::BlockbusterTealOrange => LookConfig {
                subject: SubjectParams {
                    enabled: true,
                    exposure_ev: 0.05,
                    contrast: 18.0,
                    temperature: 8.0,
                    tint: -2.0,
                    saturation: 106.0,
                    shadows: -8.0,
                    highlights: 6.0,
                },
                color: ColorParams {
                    enabled: true,
                    split_strength: 52.0,
                    split_balance: -6.0,
                    split_shadow_color: [0.08, 0.46, 0.60],
                    split_highlight_color: [1.00, 0.58, 0.22],
                    wheel_lift: [0.46, 0.50, 0.53],
                    wheel_gamma: [0.50, 0.50, 0.50],
                    wheel_gain: [0.55, 0.51, 0.45],
                    clarity: 18.0,
                    clarity_radius: 26.0,
                    ..ColorParams::neutral()
                },
                lens: LensParams {
                    enabled: true,
                    diffusion_amount: 14.0,
                    diffusion_threshold: 65.0,
                    diffusion_radius: 30.0,
                    ca_amount: 4.0,
                    vignette_amount: 28.0,
                    vignette_midpoint: 48.0,
                    vignette_feather: 58.0,
                    vignette_roundness: 0.0,
                    center: [0.5, 0.5],
                    ..LensParams::neutral()
                },
                film: FilmParams {
                    enabled: true,
                    filmic_curve: 42.0,
                    crush_blacks: 14.0,
                    fade_blacks: 3.0,
                    halation_amount: 12.0,
                    halation_threshold: 74.0,
                    halation_radius: 22.0,
                    grain_amount: 10.0,
                    grain_size: 1.25,
                    grain_color: 20.0,
                    grain_seed: 0,
                    ..FilmParams::neutral()
                },
            },
            Self::CyberpunkNeon => LookConfig {
                subject: SubjectParams {
                    enabled: true,
                    exposure_ev: 0.05,
                    contrast: 26.0,
                    temperature: -22.0,
                    tint: 16.0,
                    saturation: 124.0,
                    shadows: -12.0,
                    highlights: 14.0,
                },
                color: ColorParams {
                    enabled: true,
                    split_strength: 66.0,
                    split_balance: 4.0,
                    split_shadow_color: [0.04, 0.72, 0.94],
                    split_highlight_color: [0.98, 0.18, 0.74],
                    wheel_lift: [0.43, 0.51, 0.57],
                    wheel_gamma: [0.50, 0.48, 0.54],
                    wheel_gain: [0.57, 0.47, 0.58],
                    clarity: 28.0,
                    clarity_radius: 22.0,
                    ..ColorParams::neutral()
                },
                lens: LensParams {
                    enabled: true,
                    diffusion_amount: 38.0,
                    diffusion_threshold: 46.0,
                    diffusion_radius: 34.0,
                    ca_amount: 24.0,
                    vignette_amount: 38.0,
                    vignette_midpoint: 44.0,
                    vignette_feather: 54.0,
                    vignette_roundness: 0.0,
                    center: [0.5, 0.5],
                    ..LensParams::neutral()
                },
                film: FilmParams {
                    enabled: true,
                    filmic_curve: 48.0,
                    crush_blacks: 22.0,
                    fade_blacks: 0.0,
                    halation_amount: 30.0,
                    halation_threshold: 58.0,
                    halation_radius: 26.0,
                    grain_amount: 14.0,
                    grain_size: 1.2,
                    grain_color: 40.0,
                    grain_seed: 0,
                    ..FilmParams::neutral()
                },
            },
            Self::BleachBypass => LookConfig {
                subject: SubjectParams {
                    enabled: true,
                    exposure_ev: -0.05,
                    contrast: 36.0,
                    temperature: -6.0,
                    tint: -2.0,
                    saturation: 48.0,
                    shadows: -22.0,
                    highlights: -10.0,
                },
                color: ColorParams {
                    enabled: true,
                    split_strength: 20.0,
                    split_balance: -8.0,
                    split_shadow_color: [0.24, 0.34, 0.42],
                    split_highlight_color: [0.76, 0.74, 0.68],
                    wheel_lift: [0.47, 0.49, 0.51],
                    wheel_gamma: [0.49, 0.50, 0.50],
                    wheel_gain: [0.53, 0.53, 0.51],
                    clarity: 40.0,
                    clarity_radius: 20.0,
                    ..ColorParams::neutral()
                },
                lens: LensParams {
                    enabled: true,
                    diffusion_amount: 8.0,
                    diffusion_threshold: 72.0,
                    diffusion_radius: 20.0,
                    ca_amount: 0.0,
                    vignette_amount: 34.0,
                    vignette_midpoint: 46.0,
                    vignette_feather: 52.0,
                    vignette_roundness: 0.0,
                    center: [0.5, 0.5],
                    ..LensParams::neutral()
                },
                film: FilmParams {
                    enabled: true,
                    filmic_curve: 58.0,
                    crush_blacks: 34.0,
                    fade_blacks: 4.0,
                    halation_amount: 8.0,
                    halation_threshold: 78.0,
                    halation_radius: 18.0,
                    grain_amount: 28.0,
                    grain_size: 1.45,
                    grain_color: 10.0,
                    grain_seed: 0,
                    ..FilmParams::neutral()
                },
            },
            Self::WarmFilm => LookConfig {
                subject: SubjectParams {
                    enabled: true,
                    exposure_ev: 0.12,
                    contrast: 8.0,
                    temperature: 26.0,
                    tint: 6.0,
                    saturation: 108.0,
                    shadows: 18.0,
                    highlights: -14.0,
                },
                color: ColorParams {
                    enabled: true,
                    split_strength: 30.0,
                    split_balance: 8.0,
                    split_shadow_color: [0.26, 0.20, 0.14],
                    split_highlight_color: [1.00, 0.76, 0.44],
                    wheel_lift: [0.52, 0.50, 0.47],
                    wheel_gamma: [0.53, 0.50, 0.47],
                    wheel_gain: [0.56, 0.51, 0.44],
                    clarity: 6.0,
                    clarity_radius: 28.0,
                    ..ColorParams::neutral()
                },
                lens: LensParams {
                    enabled: true,
                    diffusion_amount: 20.0,
                    diffusion_threshold: 58.0,
                    diffusion_radius: 32.0,
                    ca_amount: 4.0,
                    vignette_amount: 22.0,
                    vignette_midpoint: 54.0,
                    vignette_feather: 64.0,
                    vignette_roundness: 10.0,
                    center: [0.5, 0.5],
                    ..LensParams::neutral()
                },
                film: FilmParams {
                    enabled: true,
                    filmic_curve: 36.0,
                    crush_blacks: 0.0,
                    fade_blacks: 22.0,
                    halation_amount: 34.0,
                    halation_threshold: 60.0,
                    halation_radius: 26.0,
                    grain_amount: 24.0,
                    grain_size: 1.5,
                    grain_color: 36.0,
                    grain_seed: 0,
                    ..FilmParams::neutral()
                },
            },
            Self::MoodyDark => LookConfig {
                subject: SubjectParams {
                    enabled: true,
                    exposure_ev: -0.45,
                    contrast: 20.0,
                    temperature: -18.0,
                    tint: -5.0,
                    saturation: 74.0,
                    shadows: -18.0,
                    highlights: -26.0,
                },
                color: ColorParams {
                    enabled: true,
                    split_strength: 42.0,
                    split_balance: -14.0,
                    split_shadow_color: [0.10, 0.24, 0.36],
                    split_highlight_color: [0.76, 0.66, 0.54],
                    wheel_lift: [0.46, 0.48, 0.52],
                    wheel_gamma: [0.48, 0.49, 0.51],
                    wheel_gain: [0.50, 0.50, 0.52],
                    clarity: 16.0,
                    clarity_radius: 26.0,
                    ..ColorParams::neutral()
                },
                lens: LensParams {
                    enabled: true,
                    diffusion_amount: 12.0,
                    diffusion_threshold: 62.0,
                    diffusion_radius: 30.0,
                    ca_amount: 6.0,
                    vignette_amount: 50.0,
                    vignette_midpoint: 42.0,
                    vignette_feather: 60.0,
                    vignette_roundness: 0.0,
                    center: [0.5, 0.5],
                    ..LensParams::neutral()
                },
                film: FilmParams {
                    enabled: true,
                    filmic_curve: 46.0,
                    crush_blacks: 18.0,
                    fade_blacks: 14.0,
                    halation_amount: 10.0,
                    halation_threshold: 72.0,
                    halation_radius: 22.0,
                    grain_amount: 18.0,
                    grain_size: 1.35,
                    grain_color: 18.0,
                    grain_seed: 0,
                    ..FilmParams::neutral()
                },
            },
            Self::AnimeVibrant => LookConfig {
                subject: SubjectParams {
                    enabled: true,
                    exposure_ev: 0.16,
                    contrast: 12.0,
                    temperature: -4.0,
                    tint: 8.0,
                    saturation: 134.0,
                    shadows: 24.0,
                    highlights: 12.0,
                },
                color: ColorParams {
                    enabled: true,
                    split_strength: 26.0,
                    split_balance: 10.0,
                    split_shadow_color: [0.22, 0.54, 0.96],
                    split_highlight_color: [1.00, 0.78, 0.62],
                    wheel_lift: [0.49, 0.51, 0.54],
                    wheel_gamma: [0.51, 0.51, 0.52],
                    wheel_gain: [0.54, 0.52, 0.50],
                    clarity: 16.0,
                    clarity_radius: 22.0,
                    ..ColorParams::neutral()
                },
                lens: LensParams {
                    enabled: true,
                    diffusion_amount: 42.0,
                    diffusion_threshold: 50.0,
                    diffusion_radius: 34.0,
                    ca_amount: 6.0,
                    vignette_amount: 10.0,
                    vignette_midpoint: 62.0,
                    vignette_feather: 70.0,
                    vignette_roundness: 20.0,
                    center: [0.5, 0.5],
                    ..LensParams::neutral()
                },
                film: FilmParams {
                    enabled: true,
                    filmic_curve: 22.0,
                    crush_blacks: 0.0,
                    fade_blacks: 5.0,
                    halation_amount: 18.0,
                    halation_threshold: 64.0,
                    halation_radius: 24.0,
                    grain_amount: 0.0,
                    grain_size: 1.0,
                    grain_color: 0.0,
                    grain_seed: 0,
                    ..FilmParams::neutral()
                },
            },
            Self::HighContrastImpact => LookConfig {
                subject: SubjectParams {
                    enabled: true,
                    exposure_ev: 0.08,
                    contrast: 42.0,
                    temperature: 4.0,
                    tint: 0.0,
                    saturation: 114.0,
                    shadows: -28.0,
                    highlights: 22.0,
                },
                color: ColorParams {
                    enabled: true,
                    split_strength: 34.0,
                    split_balance: -4.0,
                    split_shadow_color: [0.10, 0.34, 0.58],
                    split_highlight_color: [1.00, 0.68, 0.30],
                    wheel_lift: [0.46, 0.48, 0.51],
                    wheel_gamma: [0.50, 0.50, 0.50],
                    wheel_gain: [0.56, 0.53, 0.47],
                    clarity: 44.0,
                    clarity_radius: 20.0,
                    ..ColorParams::neutral()
                },
                lens: LensParams {
                    enabled: true,
                    diffusion_amount: 12.0,
                    diffusion_threshold: 68.0,
                    diffusion_radius: 22.0,
                    ca_amount: 12.0,
                    vignette_amount: 42.0,
                    vignette_midpoint: 44.0,
                    vignette_feather: 48.0,
                    vignette_roundness: 0.0,
                    center: [0.5, 0.5],
                    ..LensParams::neutral()
                },
                film: FilmParams {
                    enabled: true,
                    filmic_curve: 68.0,
                    crush_blacks: 38.0,
                    fade_blacks: 0.0,
                    halation_amount: 14.0,
                    halation_threshold: 70.0,
                    halation_radius: 20.0,
                    grain_amount: 12.0,
                    grain_size: 1.2,
                    grain_color: 15.0,
                    grain_seed: 0,
                    ..FilmParams::neutral()
                },
            },
            Self::Kodak2383 => LookConfig {
                subject: SubjectParams {
                    exposure_ev: -0.05, contrast: 22.0, temperature: 6.0, tint: -3.0,
                    saturation: 112.0, shadows: -14.0, highlights: -8.0, ..SubjectParams::neutral()
                },
                color: ColorParams {
                    split_strength: 38.0, split_balance: -8.0,
                    split_shadow_color: [0.06, 0.36, 0.44], split_highlight_color: [0.98, 0.72, 0.38],
                    wheel_lift: [0.46, 0.50, 0.52], wheel_gain: [0.56, 0.52, 0.46],
                    mojo_strength: 45.0, sat_by_lum_shadow: -28.0, sat_by_lum_high: -16.0, clarity: 14.0,
                    ..ColorParams::neutral()
                },
                lens: LensParams {
                    diffusion_amount: 10.0, haze_amount: 12.0, vignette_amount: 26.0,
                    ..LensParams::neutral()
                },
                film: FilmParams {
                    filmic_curve: 64.0, crush_blacks: 16.0, fade_blacks: 8.0,
                    halation_amount: 26.0, halation_threshold: 66.0, grain_amount: 18.0,
                    tone_black: -8.0, tone_mid: 4.0, tone_white: -6.0,
                    ..FilmParams::neutral()
                },
            },
            Self::FujiEterna => LookConfig {
                subject: SubjectParams {
                    exposure_ev: 0.08, contrast: -14.0, temperature: -10.0, tint: -6.0,
                    saturation: 84.0, shadows: 22.0, highlights: -16.0, ..SubjectParams::neutral()
                },
                color: ColorParams {
                    split_strength: 28.0, split_balance: 4.0,
                    split_shadow_color: [0.16, 0.42, 0.40], split_highlight_color: [0.88, 0.84, 0.72],
                    wheel_lift: [0.49, 0.52, 0.51], wheel_gamma: [0.50, 0.52, 0.51],
                    sat_by_lum_shadow: -22.0, clarity: -8.0, ..ColorParams::neutral()
                },
                lens: LensParams {
                    diffusion_amount: 16.0, haze_amount: 26.0, vignette_amount: 14.0,
                    ..LensParams::neutral()
                },
                film: FilmParams {
                    filmic_curve: 34.0, fade_blacks: 24.0, halation_amount: 14.0,
                    grain_amount: 16.0, tone_black: 10.0, tone_white: -10.0,
                    ..FilmParams::neutral()
                },
            },
            Self::JapaneseAiry => LookConfig {
                subject: SubjectParams {
                    exposure_ev: 0.42, contrast: -18.0, temperature: -16.0, tint: 4.0,
                    saturation: 92.0, shadows: 34.0, highlights: 10.0, ..SubjectParams::neutral()
                },
                color: ColorParams {
                    split_strength: 32.0, split_balance: 14.0,
                    split_shadow_color: [0.24, 0.58, 0.76], split_highlight_color: [0.96, 0.88, 0.80],
                    wheel_lift: [0.50, 0.53, 0.56], wheel_gain: [0.52, 0.53, 0.54],
                    sat_by_lum_high: -24.0, ..ColorParams::neutral()
                },
                lens: LensParams {
                    diffusion_amount: 32.0, haze_amount: 34.0, vignette_amount: 8.0,
                    ..LensParams::neutral()
                },
                film: FilmParams {
                    filmic_curve: 18.0, fade_blacks: 26.0, grain_amount: 6.0,
                    tone_black: 14.0, tone_mid: 10.0, ..FilmParams::neutral()
                },
            },
            Self::HongKongNeon => LookConfig {
                subject: SubjectParams {
                    exposure_ev: -0.18, contrast: 28.0, temperature: -8.0, tint: -16.0,
                    saturation: 122.0, shadows: -20.0, highlights: 16.0, ..SubjectParams::neutral()
                },
                color: ColorParams {
                    split_strength: 58.0, split_balance: -4.0,
                    split_shadow_color: [0.04, 0.50, 0.42], split_highlight_color: [0.98, 0.34, 0.42],
                    wheel_lift: [0.43, 0.52, 0.50], wheel_gain: [0.60, 0.48, 0.44],
                    mojo_strength: 32.0, clarity: 22.0, ..ColorParams::neutral()
                },
                lens: LensParams {
                    diffusion_amount: 28.0, anamorphic_flare: 48.0, anamorphic_color: [0.96, 0.42, 0.28],
                    ca_amount: 14.0, vignette_amount: 40.0, ..LensParams::neutral()
                },
                film: FilmParams {
                    filmic_curve: 54.0, crush_blacks: 20.0, fade_blacks: 10.0,
                    halation_amount: 46.0, halation_threshold: 56.0, grain_amount: 24.0, grain_color: 48.0,
                    ..FilmParams::neutral()
                },
            },
            Self::NoirBW => LookConfig {
                subject: SubjectParams {
                    exposure_ev: -0.10, contrast: 48.0, saturation: 0.0,
                    shadows: -30.0, highlights: 24.0, ..SubjectParams::neutral()
                },
                color: ColorParams {
                    clarity: 46.0, ..ColorParams::neutral()
                },
                lens: LensParams {
                    diffusion_amount: 14.0, haze_amount: 12.0, vignette_amount: 54.0,
                    ..LensParams::neutral()
                },
                film: FilmParams {
                    filmic_curve: 74.0, crush_blacks: 42.0, fade_blacks: 6.0,
                    grain_amount: 34.0, grain_size: 1.5, grain_color: 0.0,
                    tone_black: -18.0, tone_white: 14.0, ..FilmParams::neutral()
                },
            },
            Self::GoldenHour => LookConfig {
                subject: SubjectParams {
                    exposure_ev: 0.18, contrast: 12.0, temperature: 44.0, tint: 8.0,
                    saturation: 118.0, shadows: 14.0, highlights: -10.0, ..SubjectParams::neutral()
                },
                color: ColorParams {
                    split_strength: 46.0, split_balance: 18.0,
                    split_shadow_color: [0.32, 0.18, 0.28], split_highlight_color: [1.0, 0.72, 0.28],
                    wheel_gamma: [0.54, 0.50, 0.44], wheel_gain: [0.60, 0.52, 0.40],
                    mojo_strength: 28.0, ..ColorParams::neutral()
                },
                lens: LensParams {
                    diffusion_amount: 34.0, anamorphic_flare: 30.0, anamorphic_color: [1.0, 0.68, 0.26],
                    haze_amount: 30.0, vignette_amount: 20.0, ..LensParams::neutral()
                },
                film: FilmParams {
                    filmic_curve: 38.0, fade_blacks: 16.0, halation_amount: 42.0, halation_threshold: 58.0,
                    grain_amount: 12.0, tone_mid: 8.0, ..FilmParams::neutral()
                },
            },
            Self::SciFiAnamorphic => LookConfig {
                subject: SubjectParams {
                    exposure_ev: -0.12, contrast: 28.0, temperature: -36.0, tint: -4.0,
                    saturation: 88.0, shadows: -16.0, highlights: 14.0, ..SubjectParams::neutral()
                },
                color: ColorParams {
                    split_strength: 52.0, split_balance: -16.0,
                    split_shadow_color: [0.06, 0.34, 0.58], split_highlight_color: [0.56, 0.84, 1.0],
                    wheel_lift: [0.43, 0.48, 0.56], wheel_gain: [0.48, 0.52, 0.58],
                    sat_by_lum_shadow: -20.0, clarity: 32.0, ..ColorParams::neutral()
                },
                lens: LensParams {
                    diffusion_amount: 18.0, anamorphic_flare: 74.0, anamorphic_color: [0.22, 0.62, 1.0],
                    ca_amount: 18.0, vignette_amount: 36.0, ..LensParams::neutral()
                },
                film: FilmParams {
                    filmic_curve: 56.0, crush_blacks: 22.0, grain_amount: 8.0,
                    tone_black: -10.0, tone_white: 10.0, ..FilmParams::neutral()
                },
            },
            Self::RetroVintage => LookConfig {
                subject: SubjectParams {
                    exposure_ev: 0.04, contrast: -12.0, temperature: 30.0, tint: 12.0,
                    saturation: 74.0, shadows: 26.0, highlights: -24.0, ..SubjectParams::neutral()
                },
                color: ColorParams {
                    split_strength: 44.0, split_balance: 10.0,
                    split_shadow_color: [0.28, 0.24, 0.16], split_highlight_color: [0.96, 0.80, 0.52],
                    wheel_lift: [0.54, 0.51, 0.44], wheel_gain: [0.54, 0.50, 0.43],
                    clarity: -10.0, ..ColorParams::neutral()
                },
                lens: LensParams {
                    diffusion_amount: 24.0, haze_amount: 36.0, ca_amount: 16.0, vignette_amount: 46.0,
                    ..LensParams::neutral()
                },
                film: FilmParams {
                    filmic_curve: 28.0, fade_blacks: 36.0, halation_amount: 22.0,
                    grain_amount: 42.0, grain_size: 1.75, grain_color: 42.0,
                    tone_black: 18.0, tone_white: -14.0, ..FilmParams::neutral()
                },
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SubjectParams {
    pub enabled: bool,
    pub exposure_ev: f32, // -5..5
    pub contrast: f32,    // -100..100
    pub temperature: f32, // -100..100
    pub tint: f32,        // -100..100
    pub saturation: f32,  // 0..200 (100 = neutral)
    pub shadows: f32,     // -100..100
    pub highlights: f32,  // -100..100
}

impl SubjectParams {
    pub const fn neutral() -> Self {
        Self {
            enabled: true,
            exposure_ev: 0.0,
            contrast: 0.0,
            temperature: 0.0,
            tint: 0.0,
            saturation: 100.0,
            shadows: 0.0,
            highlights: 0.0,
        }
    }

    pub fn is_neutral(&self) -> bool {
        !self.enabled
            || (self.exposure_ev.abs() < 1e-4
                && self.contrast.abs() < 1e-4
                && self.temperature.abs() < 1e-4
                && self.tint.abs() < 1e-4
                && (self.saturation - 100.0).abs() < 1e-4
                && self.shadows.abs() < 1e-4
                && self.highlights.abs() < 1e-4)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ColorParams {
    pub enabled: bool,
    pub split_strength: f32,            // 0..100
    pub split_balance: f32,             // -100..100
    pub split_shadow_color: [f32; 3],   // RGB 0..1
    pub split_highlight_color: [f32; 3], // RGB 0..1
    pub wheel_lift: [f32; 3],           // 0.5 = neutral
    pub wheel_gamma: [f32; 3],          // 0.5 = neutral
    pub wheel_gain: [f32; 3],           // 0.5 = neutral
    pub clarity: f32,                   // -100..100
    pub clarity_radius: f32,            // layer px
    pub mojo_strength: f32,             // 0..100 skin-preserving teal-orange
    pub sat_by_lum_shadow: f32,         // -100..100
    pub sat_by_lum_high: f32,           // -100..100
}

impl ColorParams {
    pub const DEFAULT_SHADOW: [f32; 3] = [0.12, 0.48, 0.56];
    pub const DEFAULT_HIGHLIGHT: [f32; 3] = [0.98, 0.62, 0.28];

    pub const fn neutral() -> Self {
        Self {
            enabled: true,
            split_strength: 0.0,
            split_balance: 0.0,
            split_shadow_color: Self::DEFAULT_SHADOW,
            split_highlight_color: Self::DEFAULT_HIGHLIGHT,
            wheel_lift: [0.5, 0.5, 0.5],
            wheel_gamma: [0.5, 0.5, 0.5],
            wheel_gain: [0.5, 0.5, 0.5],
            clarity: 0.0,
            clarity_radius: 24.0,
            mojo_strength: 0.0,
            sat_by_lum_shadow: 0.0,
            sat_by_lum_high: 0.0,
        }
    }

    pub fn wheels_neutral(&self) -> bool {
        (0..3).all(|i| {
            (self.wheel_lift[i] - 0.5).abs() < 1e-4
                && (self.wheel_gamma[i] - 0.5).abs() < 1e-4
                && (self.wheel_gain[i] - 0.5).abs() < 1e-4
        })
    }

    pub fn is_neutral(&self) -> bool {
        !self.enabled
            || (self.split_strength <= 1e-4
                && self.wheels_neutral()
                && self.clarity.abs() < 1e-4
                && self.mojo_strength <= 1e-4
                && self.sat_by_lum_shadow.abs() < 1e-4
                && self.sat_by_lum_high.abs() < 1e-4)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LensParams {
    pub enabled: bool,
    pub diffusion_amount: f32,    // 0..100
    pub diffusion_threshold: f32, // 0..100
    pub diffusion_radius: f32,    // layer px
    pub ca_amount: f32,           // -100..100
    pub vignette_amount: f32,     // 0..100
    pub vignette_midpoint: f32,   // 0..100
    pub vignette_feather: f32,    // 0..100
    pub vignette_roundness: f32,  // -100..100
    pub center: [f32; 2],         // normalized [0..1] fraction (for LookConfig / JSON)
    pub anamorphic_flare: f32,    // 0..100 horizontal bright streak
    pub anamorphic_color: [f32; 3],
    pub haze_amount: f32,         // 0..100 atmospheric veil
}

impl LensParams {
    pub const DEFAULT_FLARE_COLOR: [f32; 3] = [0.28, 0.64, 1.0];

    pub const fn neutral() -> Self {
        Self {
            enabled: true,
            diffusion_amount: 0.0,
            diffusion_threshold: 62.0,
            diffusion_radius: 28.0,
            ca_amount: 0.0,
            vignette_amount: 0.0,
            vignette_midpoint: 50.0,
            vignette_feather: 55.0,
            vignette_roundness: 0.0,
            center: [0.5, 0.5],
            anamorphic_flare: 0.0,
            anamorphic_color: Self::DEFAULT_FLARE_COLOR,
            haze_amount: 0.0,
        }
    }

    pub fn is_neutral(&self) -> bool {
        !self.enabled
            || (self.diffusion_amount <= 1e-4
                && self.ca_amount.abs() < 1e-4
                && self.vignette_amount <= 1e-4
                && self.anamorphic_flare <= 1e-4
                && self.haze_amount <= 1e-4)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FilmParams {
    pub enabled: bool,
    pub filmic_curve: f32,       // 0..100
    pub crush_blacks: f32,       // 0..100
    pub fade_blacks: f32,        // 0..100
    pub halation_amount: f32,    // 0..100
    pub halation_threshold: f32, // 0..100
    pub halation_radius: f32,    // layer px
    pub grain_amount: f32,       // 0..100
    pub grain_size: f32,         // 0.5..4.0
    pub grain_color: f32,        // 0..100
    pub grain_seed: u32,
    pub tone_black: f32,         // -50..50 weighted shadow curve anchor
    pub tone_mid: f32,           // -50..50 weighted midtone curve anchor
    pub tone_white: f32,         // -50..50 weighted highlight curve anchor
    pub custom_curve_lut: Option<[f32; 256]>,
}

impl FilmParams {
    pub const fn neutral() -> Self {
        Self {
            enabled: true,
            filmic_curve: 0.0,
            crush_blacks: 0.0,
            fade_blacks: 0.0,
            halation_amount: 0.0,
            halation_threshold: 72.0,
            halation_radius: 22.0,
            grain_amount: 0.0,
            grain_size: 1.3,
            grain_color: 25.0,
            grain_seed: 0,
            tone_black: 0.0,
            tone_mid: 0.0,
            tone_white: 0.0,
            custom_curve_lut: None,
        }
    }

    pub fn is_neutral(&self) -> bool {
        !self.enabled
            || (self.filmic_curve <= 1e-4
                && self.crush_blacks <= 1e-4
                && self.fade_blacks <= 1e-4
                && self.halation_amount <= 1e-4
                && self.grain_amount <= 1e-4
                && self.tone_black.abs() < 1e-4
                && self.tone_mid.abs() < 1e-4
                && self.tone_white.abs() < 1e-4
                && self.custom_curve_lut.is_none())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LookConfig {
    pub subject: SubjectParams,
    pub color: ColorParams,
    pub lens: LensParams,
    pub film: FilmParams,
}

impl LookConfig {
    pub const fn neutral() -> Self {
        Self {
            subject: SubjectParams::neutral(),
            color: ColorParams::neutral(),
            lens: LensParams::neutral(),
            film: FilmParams::neutral(),
        }
    }

    pub fn is_neutral(&self) -> bool {
        self.subject.is_neutral()
            && self.color.is_neutral()
            && self.lens.is_neutral()
            && self.film.is_neutral()
    }

    /// Combines a preset base configuration with slider deltas (where neutral sliders produce 0 change).
    pub fn apply_slider_deltas(&mut self, slider: &LookConfig) {
        let neut = Self::neutral();

        // Stage enable switches act as master gates.
        self.subject.enabled = self.subject.enabled && slider.subject.enabled;
        self.color.enabled = self.color.enabled && slider.color.enabled;
        self.lens.enabled = self.lens.enabled && slider.lens.enabled;
        self.film.enabled = self.film.enabled && slider.film.enabled;

        // Subject deltas
        self.subject.exposure_ev =
            (self.subject.exposure_ev + slider.subject.exposure_ev).clamp(-5.0, 5.0);
        self.subject.contrast =
            (self.subject.contrast + slider.subject.contrast).clamp(-100.0, 100.0);
        self.subject.temperature =
            (self.subject.temperature + slider.subject.temperature).clamp(-100.0, 100.0);
        self.subject.tint = (self.subject.tint + slider.subject.tint).clamp(-100.0, 100.0);
        self.subject.saturation =
            (self.subject.saturation + (slider.subject.saturation - neut.subject.saturation))
                .clamp(0.0, 200.0);
        self.subject.shadows = (self.subject.shadows + slider.subject.shadows).clamp(-100.0, 100.0);
        self.subject.highlights =
            (self.subject.highlights + slider.subject.highlights).clamp(-100.0, 100.0);

        // Color deltas
        self.color.split_strength =
            (self.color.split_strength + slider.color.split_strength).clamp(0.0, 100.0);
        self.color.split_balance =
            (self.color.split_balance + slider.color.split_balance).clamp(-100.0, 100.0);
        if !approx_rgb(slider.color.split_shadow_color, ColorParams::DEFAULT_SHADOW) {
            self.color.split_shadow_color = slider.color.split_shadow_color;
        }
        if !approx_rgb(
            slider.color.split_highlight_color,
            ColorParams::DEFAULT_HIGHLIGHT,
        ) {
            self.color.split_highlight_color = slider.color.split_highlight_color;
        }
        for i in 0..3 {
            self.color.wheel_lift[i] =
                (self.color.wheel_lift[i] + (slider.color.wheel_lift[i] - 0.5)).clamp(0.0, 1.0);
            self.color.wheel_gamma[i] =
                (self.color.wheel_gamma[i] + (slider.color.wheel_gamma[i] - 0.5)).clamp(0.0, 1.0);
            self.color.wheel_gain[i] =
                (self.color.wheel_gain[i] + (slider.color.wheel_gain[i] - 0.5)).clamp(0.0, 1.0);
        }
        self.color.clarity = (self.color.clarity + slider.color.clarity).clamp(-100.0, 100.0);
        if (slider.color.clarity_radius - neut.color.clarity_radius).abs() > 1e-3 {
            self.color.clarity_radius = slider.color.clarity_radius.clamp(2.0, 120.0);
        }
        self.color.mojo_strength =
            (self.color.mojo_strength + slider.color.mojo_strength).clamp(0.0, 100.0);
        self.color.sat_by_lum_shadow =
            (self.color.sat_by_lum_shadow + slider.color.sat_by_lum_shadow).clamp(-100.0, 100.0);
        self.color.sat_by_lum_high =
            (self.color.sat_by_lum_high + slider.color.sat_by_lum_high).clamp(-100.0, 100.0);

        // Lens deltas
        self.lens.diffusion_amount =
            (self.lens.diffusion_amount + slider.lens.diffusion_amount).clamp(0.0, 100.0);
        if (slider.lens.diffusion_threshold - neut.lens.diffusion_threshold).abs() > 1e-3 {
            self.lens.diffusion_threshold = slider.lens.diffusion_threshold.clamp(0.0, 100.0);
        }
        if (slider.lens.diffusion_radius - neut.lens.diffusion_radius).abs() > 1e-3 {
            self.lens.diffusion_radius = slider.lens.diffusion_radius.clamp(2.0, 160.0);
        }
        self.lens.ca_amount = (self.lens.ca_amount + slider.lens.ca_amount).clamp(-100.0, 100.0);
        self.lens.vignette_amount =
            (self.lens.vignette_amount + slider.lens.vignette_amount).clamp(0.0, 100.0);
        if (slider.lens.vignette_midpoint - neut.lens.vignette_midpoint).abs() > 1e-3 {
            self.lens.vignette_midpoint = slider.lens.vignette_midpoint.clamp(0.0, 100.0);
        }
        if (slider.lens.vignette_feather - neut.lens.vignette_feather).abs() > 1e-3 {
            self.lens.vignette_feather = slider.lens.vignette_feather.clamp(0.0, 100.0);
        }
        if (slider.lens.vignette_roundness - neut.lens.vignette_roundness).abs() > 1e-3 {
            self.lens.vignette_roundness = slider.lens.vignette_roundness.clamp(-100.0, 100.0);
        }
        self.lens.anamorphic_flare =
            (self.lens.anamorphic_flare + slider.lens.anamorphic_flare).clamp(0.0, 100.0);
        if !approx_rgb(slider.lens.anamorphic_color, LensParams::DEFAULT_FLARE_COLOR) {
            self.lens.anamorphic_color = slider.lens.anamorphic_color;
        }
        self.lens.haze_amount =
            (self.lens.haze_amount + slider.lens.haze_amount).clamp(0.0, 100.0);

        // Film deltas
        self.film.filmic_curve =
            (self.film.filmic_curve + slider.film.filmic_curve).clamp(0.0, 100.0);
        self.film.crush_blacks =
            (self.film.crush_blacks + slider.film.crush_blacks).clamp(0.0, 100.0);
        self.film.fade_blacks = (self.film.fade_blacks + slider.film.fade_blacks).clamp(0.0, 100.0);
        self.film.halation_amount =
            (self.film.halation_amount + slider.film.halation_amount).clamp(0.0, 100.0);
        if (slider.film.halation_threshold - neut.film.halation_threshold).abs() > 1e-3 {
            self.film.halation_threshold = slider.film.halation_threshold.clamp(0.0, 100.0);
        }
        if (slider.film.halation_radius - neut.film.halation_radius).abs() > 1e-3 {
            self.film.halation_radius = slider.film.halation_radius.clamp(2.0, 140.0);
        }
        self.film.grain_amount =
            (self.film.grain_amount + slider.film.grain_amount).clamp(0.0, 100.0);
        if (slider.film.grain_size - neut.film.grain_size).abs() > 1e-3 {
            self.film.grain_size = slider.film.grain_size.clamp(0.5, 4.0);
        }
        if (slider.film.grain_color - neut.film.grain_color).abs() > 1e-3 {
            self.film.grain_color = slider.film.grain_color.clamp(0.0, 100.0);
        }
        self.film.grain_seed = slider.film.grain_seed;
        self.film.tone_black = (self.film.tone_black + slider.film.tone_black).clamp(-50.0, 50.0);
        self.film.tone_mid = (self.film.tone_mid + slider.film.tone_mid).clamp(-50.0, 50.0);
        self.film.tone_white = (self.film.tone_white + slider.film.tone_white).clamp(-50.0, 50.0);
    }
}

#[derive(Clone, Debug)]
pub struct Params {
    #[allow(dead_code)]
    pub preset: LookPreset,
    pub strength: f32, // 0..1
    pub mix: f32,      // 0..1
    pub time: f64,
    pub scale: f32,
    #[allow(dead_code)]
    pub origin: [f32; 2],      // buffer pixels of layer (0, 0)
    pub layer_size: [f32; 2],  // layer pixels
    pub lens_center_px: [f32; 2], // resolved in buffer pixels
    pub look: LookConfig,
}

impl Default for Params {
    fn default() -> Self {
        Self {
            preset: LookPreset::Custom,
            strength: 1.0,
            mix: 1.0,
            time: 0.0,
            scale: 1.0,
            origin: [0.0, 0.0],
            layer_size: [1920.0, 1080.0],
            lens_center_px: [960.0, 540.0],
            look: LookConfig::neutral(),
        }
    }
}

/// Padding in buffer pixels. `mos_looks` grades in-place inside layer bounds.
pub fn padding(_params: &Params, _scale: f64) -> u32 {
    0
}

#[inline]
fn approx_rgb(a: [f32; 3], b: [f32; 3]) -> bool {
    (a[0] - b[0]).abs() < 1e-3 && (a[1] - b[1]).abs() < 1e-3 && (a[2] - b[2]).abs() < 1e-3
}

#[inline]
fn sanitize(v: f32) -> f32 {
    if v.is_finite() {
        v
    } else {
        0.0
    }
}

#[inline]
fn luma709(r: f32, g: f32, b: f32) -> f32 {
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

#[inline]
fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let denom = (edge1 - edge0).max(1e-6);
    let t = ((x - edge0) / denom).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
fn srgb_to_linear(v: f32) -> f32 {
    let x = v.max(0.0);
    if x <= 0.04045 {
        x / 12.92
    } else {
        ((x + 0.055) / 1.055).powf(2.4)
    }
}

#[inline]
fn linear_to_srgb(v: f32) -> f32 {
    let x = v.max(0.0);
    if x <= 0.0031308 {
        x * 12.92
    } else {
        1.055 * x.powf(1.0 / 2.4) - 0.055
    }
}

#[inline]
fn soft_light_channel(base: f32, blend: f32) -> f32 {
    let b = base.clamp(0.0, 1.0);
    let s = blend.clamp(0.0, 1.0);
    let res = if s <= 0.5 {
        b - (1.0 - 2.0 * s) * b * (1.0 - b)
    } else {
        let d = if b <= 0.25 {
            ((16.0 * b - 12.0) * b + 4.0) * b
        } else {
            b.sqrt()
        };
        b + (2.0 * s - 1.0) * (d - b)
    };
    if base > 1.0 {
        base + (res - b)
    } else {
        res
    }
}

fn threads_for(h: usize) -> usize {
    let n = thread::available_parallelism()
        .map(|t| t.get())
        .unwrap_or(1);
    n.min(h.max(1)).max(1)
}

/// Deterministic integer hash returning `[0, 1)`.
#[inline]
fn hash_u32(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    x
}

#[inline]
fn lattice_noise(ix: i32, iy: i32, frame_hash: u32, channel: u32) -> f32 {
    let h = hash_u32(
        (ix as u32).wrapping_mul(0x9e37_79b1)
            ^ (iy as u32).wrapping_mul(0x85eb_ca77)
            ^ frame_hash
            ^ channel.wrapping_mul(0xc2b2_ae3d),
    );
    (h as f32) * (1.0 / 4294967296.0) - 0.5
}

/// Smooth bilinear value noise centered around `0.0` (range approx `[-0.5, 0.5]`).
#[inline]
fn smooth_grain(x: f32, y: f32, frame_hash: u32, channel: u32) -> f32 {
    let ix = x.floor() as i32;
    let iy = y.floor() as i32;
    let fx = x - ix as f32;
    let fy = y - iy as f32;
    let sx = fx * fx * (3.0 - 2.0 * fx);
    let sy = fy * fy * (3.0 - 2.0 * fy);
    let n00 = lattice_noise(ix, iy, frame_hash, channel);
    let n10 = lattice_noise(ix + 1, iy, frame_hash, channel);
    let n01 = lattice_noise(ix, iy + 1, frame_hash, channel);
    let n11 = lattice_noise(ix + 1, iy + 1, frame_hash, channel);
    let nx0 = n00 + (n10 - n00) * sx;
    let nx1 = n01 + (n11 - n01) * sx;
    nx0 + (nx1 - nx0) * sy
}

/// Sample an interleaved RGB buffer (`w x h x 3`) with bilinear clamping,
/// ignoring fully transparent samples via fallback `(fr, fg, fb)`.
#[inline]
fn sample_rgb_bilinear(
    rgb: &[f32],
    alpha: &[f32],
    w: usize,
    h: usize,
    fx: f32,
    fy: f32,
    channel: usize,
    fallback: f32,
) -> f32 {
    let cx = fx.clamp(0.0, (w - 1) as f32);
    let cy = fy.clamp(0.0, (h - 1) as f32);
    let x0 = cx.floor() as usize;
    let y0 = cy.floor() as usize;
    let x1 = (x0 + 1).min(w - 1);
    let y1 = (y0 + 1).min(h - 1);
    let wx = cx - x0 as f32;
    let wy = cy - y0 as f32;

    let i00 = y0 * w + x0;
    let i10 = y0 * w + x1;
    let i01 = y1 * w + x0;
    let i11 = y1 * w + x1;

    let w00 = (1.0 - wx) * (1.0 - wy) * alpha[i00];
    let w10 = wx * (1.0 - wy) * alpha[i10];
    let w01 = (1.0 - wx) * wy * alpha[i01];
    let w11 = wx * wy * alpha[i11];
    let wsum = w00 + w10 + w01 + w11;
    if wsum <= 1e-6 {
        return fallback;
    }
    (rgb[i00 * 3 + channel] * w00
        + rgb[i10 * 3 + channel] * w10
        + rgb[i01 * 3 + channel] * w01
        + rgb[i11 * 3 + channel] * w11)
        / wsum
}

/// Render `mos_looks` in place on premultiplied RGBA `f32` pixels (`w * h * 4`).
pub fn render(px: &mut [f32], w: usize, h: usize, params: &Params) -> Result<(), String> {
    let n = w
        .checked_mul(h)
        .ok_or_else(|| "frame dimensions overflow".to_owned())?;
    let expected = n
        .checked_mul(4)
        .ok_or_else(|| "frame buffer size overflow".to_owned())?;
    if px.len() < expected {
        return Err(format!(
            "buffer too small: got {} floats, expected {expected}",
            px.len()
        ));
    }
    if n == 0 {
        return Ok(());
    }

    let mix = sanitize(params.mix).clamp(0.0, 1.0);
    let strength = sanitize(params.strength).clamp(0.0, 1.0);
    let eff = (mix * strength).clamp(0.0, 1.0);
    // Bit-exact identity when mix=0, strength=0, or all stages are neutral.
    if eff <= 0.0 || params.look.is_neutral() {
        return Ok(());
    }

    let orig_snap = if eff < 0.9999 {
        Some(px[..expected].to_vec())
    } else {
        None
    };

    let scale = sanitize(params.scale).max(0.01);
    let look = &params.look;

    // Unpremultiply & sanitize into working straight RGB + alpha arrays.
    let mut rgb = vec![0.0f32; n * 3];
    let mut alpha = vec![0.0f32; n];

    let threads = if n <= 45_000 { 1 } else { threads_for(h) };
    let chunk_rows = h.div_ceil(threads);
    {
        let px_ref = &px[..expected];
        if threads <= 1 {
            for i in 0..n {
                let pi = i * 4;
                let a = sanitize(px_ref[pi + 3]).clamp(0.0, 1.0);
                alpha[i] = a;
                if a > 1e-6 {
                    let inv = 1.0 / a;
                    rgb[i * 3] = sanitize(px_ref[pi] * inv).max(0.0);
                    rgb[i * 3 + 1] = sanitize(px_ref[pi + 1] * inv).max(0.0);
                    rgb[i * 3 + 2] = sanitize(px_ref[pi + 2] * inv).max(0.0);
                }
            }
        } else {
            thread::scope(|scope| {
                for (ci, (rc, ac)) in rgb
                    .chunks_mut(chunk_rows * w * 3)
                    .zip(alpha.chunks_mut(chunk_rows * w))
                    .enumerate()
                {
                    let y0 = ci * chunk_rows;
                    scope.spawn(move || {
                        let count = ac.len();
                        for i in 0..count {
                            let pi = (y0 * w + i) * 4;
                            let a = sanitize(px_ref[pi + 3]).clamp(0.0, 1.0);
                            ac[i] = a;
                            if a > 1e-6 {
                                let inv = 1.0 / a;
                                rc[i * 3] = sanitize(px_ref[pi] * inv).max(0.0);
                                rc[i * 3 + 1] = sanitize(px_ref[pi + 1] * inv).max(0.0);
                                rc[i * 3 + 2] = sanitize(px_ref[pi + 2] * inv).max(0.0);
                            }
                        }
                    });
                }
            });
        }
    }

    apply_look_rgb(&mut rgb, &alpha, w, h, params, scale, look);

    // Re-premultiply and blend with original according to `eff = strength * mix`.
    let rgb_ref = &rgb;
    let alpha_ref = &alpha;
    let orig_ref = orig_snap.as_deref();
    if threads <= 1 {
        for gi in 0..n {
            let a = alpha_ref[gi];
            let oi = gi * 4;
            if a <= 1e-6 {
                px[oi] = 0.0;
                px[oi + 1] = 0.0;
                px[oi + 2] = 0.0;
                px[oi + 3] = 0.0;
                continue;
            }
            let pr = sanitize(rgb_ref[gi * 3]).max(0.0) * a;
            let pg = sanitize(rgb_ref[gi * 3 + 1]).max(0.0) * a;
            let pb = sanitize(rgb_ref[gi * 3 + 2]).max(0.0) * a;
            if let Some(orig) = orig_ref {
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
    } else {
        thread::scope(|scope| {
            for (ci, out_chunk) in px[..expected]
                .chunks_mut(chunk_rows * w * 4)
                .enumerate()
            {
                let y0 = ci * chunk_rows;
                let count = out_chunk.len() / 4;
                let off = y0 * w;
                scope.spawn(move || {
                    for i in 0..count {
                        let gi = off + i;
                        let a = alpha_ref[gi];
                        let oi = i * 4;
                        if a <= 1e-6 {
                            out_chunk[oi] = 0.0;
                            out_chunk[oi + 1] = 0.0;
                            out_chunk[oi + 2] = 0.0;
                            out_chunk[oi + 3] = 0.0;
                            continue;
                        }
                        let pr = sanitize(rgb_ref[gi * 3]).max(0.0) * a;
                        let pg = sanitize(rgb_ref[gi * 3 + 1]).max(0.0) * a;
                        let pb = sanitize(rgb_ref[gi * 3 + 2]).max(0.0) * a;
                        if let Some(orig) = orig_ref {
                            let pi = gi * 4;
                            let inv = 1.0 - eff;
                            out_chunk[oi] = orig[pi] * inv + pr * eff;
                            out_chunk[oi + 1] = orig[pi + 1] * inv + pg * eff;
                            out_chunk[oi + 2] = orig[pi + 2] * inv + pb * eff;
                            out_chunk[oi + 3] = orig[pi + 3];
                        } else {
                            out_chunk[oi] = pr;
                            out_chunk[oi + 1] = pg;
                            out_chunk[oi + 2] = pb;
                            out_chunk[oi + 3] = a;
                        }
                    }
                });
            }
        });
    }

    Ok(())
}

/// Apply a single `LookConfig` pass in place onto straight RGB (`w*h*3`) + alpha (`w*h`).
/// Uses a single-threaded fast path when `w*h <= 120_000` to avoid thread-spawn overhead during
/// interactive studio drags.
pub(crate) fn apply_look_rgb(
    rgb: &mut [f32],
    alpha: &[f32],
    w: usize,
    h: usize,
    params: &Params,
    scale: f32,
    look: &LookConfig,
) {
    let n = w * h;
    if n == 0 || look.is_neutral() {
        return;
    }
    let threads = if n <= 120_000 { 1 } else { threads_for(h) };
    let chunk_rows = h.div_ceil(threads);

    // -------------------------------------------------------------------------
    // Stage 1: Subject (exposure, temp/tint, shadows/highlights, contrast, sat)
    // -------------------------------------------------------------------------
    if !look.subject.is_neutral() {
        let subj = &look.subject;
        let ev_gain = 2.0f32.powf(sanitize(subj.exposure_ev).clamp(-5.0, 5.0));
        let do_ev = (subj.exposure_ev).abs() > 1e-4;
        let temp = (sanitize(subj.temperature) / 100.0).clamp(-1.0, 1.0);
        let tint = (sanitize(subj.tint) / 100.0).clamp(-1.0, 1.0);
        let wb_r = (1.0 + temp * 0.24 + tint * 0.08).max(0.2);
        let wb_g = (1.0 + temp * 0.03 - tint * 0.20).max(0.2);
        let wb_b = (1.0 - temp * 0.26 + tint * 0.10).max(0.2);
        // Normalize white-balance gains so neutral grey preserves Rec.709 luminance.
        let wb_lum = luma709(wb_r, wb_g, wb_b).max(1e-4);
        let (wb_r, wb_g, wb_b) = (wb_r / wb_lum, wb_g / wb_lum, wb_b / wb_lum);
        let do_wb = temp.abs() > 1e-4 || tint.abs() > 1e-4;

        let shadows = (sanitize(subj.shadows) / 100.0).clamp(-1.0, 1.0);
        let highlights = (sanitize(subj.highlights) / 100.0).clamp(-1.0, 1.0);
        let contrast = (sanitize(subj.contrast) / 100.0).clamp(-1.0, 1.0);
        let sat = (sanitize(subj.saturation) / 100.0).clamp(0.0, 2.5);

        let alpha_ref = alpha;
        let run_stage1 = |rc: &mut [f32], ac: &[f32]| {
            let count = rc.len() / 3;
            for i in 0..count {
                if ac[i] <= 1e-6 {
                    continue;
                }
                let mut r = rc[i * 3];
                let mut g = rc[i * 3 + 1];
                let mut b = rc[i * 3 + 2];

                // Linear-light exposure (EV stops).
                if do_ev {
                    r = linear_to_srgb(srgb_to_linear(r) * ev_gain);
                    g = linear_to_srgb(srgb_to_linear(g) * ev_gain);
                    b = linear_to_srgb(srgb_to_linear(b) * ev_gain);
                }

                // White balance (temperature & tint), luminance-preserving.
                if do_wb {
                    r = (r * wb_r).max(0.0);
                    g = (g * wb_g).max(0.0);
                    b = (b * wb_b).max(0.0);
                }

                // Shadows & highlights recovery / boost.
                if shadows.abs() > 1e-4 || highlights.abs() > 1e-4 {
                    let y = luma709(r, g, b);
                    let yn = y.clamp(0.0, 1.0);
                    let sw = (1.0 - yn) * (1.0 - yn) * (1.0 - smoothstep(0.55, 0.98, yn));
                    let hw = smoothstep(0.28, 0.96, yn);
                    let delta = shadows * 0.28 * sw + highlights * 0.26 * hw;
                    r = (r + delta).max(0.0);
                    g = (g + delta).max(0.0);
                    b = (b + delta).max(0.0);
                }

                // Smooth contrast around perceptual midtones (HDR-safe continuation).
                if contrast.abs() > 1e-4 {
                    r = apply_contrast(r, contrast);
                    g = apply_contrast(g, contrast);
                    b = apply_contrast(b, contrast);
                }

                // Saturation around Rec.709 luminance.
                if (sat - 1.0).abs() > 1e-4 {
                    let y = luma709(r, g, b);
                    r = (y + (r - y) * sat).max(0.0);
                    g = (y + (g - y) * sat).max(0.0);
                    b = (y + (b - y) * sat).max(0.0);
                }

                rc[i * 3] = r;
                rc[i * 3 + 1] = g;
                rc[i * 3 + 2] = b;
            }
        };
        if threads <= 1 {
            run_stage1(rgb, alpha_ref);
        } else {
            thread::scope(|scope| {
                for (ci, rc) in rgb.chunks_mut(chunk_rows * w * 3).enumerate() {
                    let y0 = ci * chunk_rows;
                    let count = rc.len() / 3;
                    let ac = &alpha_ref[y0 * w..y0 * w + count];
                    scope.spawn(move || run_stage1(rc, ac));
                }
            });
        }
    }

    // -------------------------------------------------------------------------
    // Stage 2: Matte / Color (split-tone, 3-way wheels, Clarity / Pop)
    // -------------------------------------------------------------------------
    if !look.color.is_neutral() {
        let col = &look.color;
        let split_amt = (sanitize(col.split_strength) / 100.0).clamp(0.0, 1.0);
        let split_bal = (sanitize(col.split_balance) / 100.0).clamp(-1.0, 1.0);
        let sh_col = [
            sanitize(col.split_shadow_color[0]).clamp(0.0, 1.0),
            sanitize(col.split_shadow_color[1]).clamp(0.0, 1.0),
            sanitize(col.split_shadow_color[2]).clamp(0.0, 1.0),
        ];
        let hi_col = [
            sanitize(col.split_highlight_color[0]).clamp(0.0, 1.0),
            sanitize(col.split_highlight_color[1]).clamp(0.0, 1.0),
            sanitize(col.split_highlight_color[2]).clamp(0.0, 1.0),
        ];
        let do_split = split_amt > 1e-4;
        let do_wheels = !col.wheels_neutral();
        let lift = [
            (sanitize(col.wheel_lift[0]) - 0.5) * 0.45,
            (sanitize(col.wheel_lift[1]) - 0.5) * 0.45,
            (sanitize(col.wheel_lift[2]) - 0.5) * 0.45,
        ];
        let gamma_p = [
            (1.0 / (1.0 + (sanitize(col.wheel_gamma[0]) - 0.5) * 1.15)).clamp(0.35, 2.5),
            (1.0 / (1.0 + (sanitize(col.wheel_gamma[1]) - 0.5) * 1.15)).clamp(0.35, 2.5),
            (1.0 / (1.0 + (sanitize(col.wheel_gamma[2]) - 0.5) * 1.15)).clamp(0.35, 2.5),
        ];
        let gain = [
            (1.0 + (sanitize(col.wheel_gain[0]) - 0.5) * 1.15).max(0.0),
            (1.0 + (sanitize(col.wheel_gain[1]) - 0.5) * 1.15).max(0.0),
            (1.0 + (sanitize(col.wheel_gain[2]) - 0.5) * 1.15).max(0.0),
        ];

        let do_mojo = col.mojo_strength > 1e-4;
        let mojo_amt = (sanitize(col.mojo_strength) / 100.0).clamp(0.0, 1.0);
        let sat_sh = (sanitize(col.sat_by_lum_shadow) / 100.0).clamp(-1.0, 1.0);
        let sat_hi = (sanitize(col.sat_by_lum_high) / 100.0).clamp(-1.0, 1.0);
        let do_sat_lum = sat_sh.abs() > 1e-4 || sat_hi.abs() > 1e-4;

        if do_split || do_wheels || do_mojo || do_sat_lum {
            let alpha_ref = alpha;
            let run_stage2 = |rc: &mut [f32], ac: &[f32]| {
                let count = rc.len() / 3;
                for i in 0..count {
                    if ac[i] <= 1e-6 {
                        continue;
                    }
                    let mut r = rc[i * 3];
                    let mut g = rc[i * 3 + 1];
                    let mut b = rc[i * 3 + 2];

                    if do_split {
                        let y = luma709(r, g, b);
                        let ys = (y - split_bal * 0.35).clamp(0.0, 1.0);
                        let sw = (1.0 - ys).powf(1.55) * split_amt;
                        let hw = ys.powf(1.55) * split_amt;

                        let sh_lum = luma709(sh_col[0], sh_col[1], sh_col[2]);
                        let hi_lum = luma709(hi_col[0], hi_col[1], hi_col[2]);
                        let tr_s = 0.65 * soft_light_channel(r, sh_col[0])
                            + 0.35 * (r + (sh_col[0] - sh_lum) * 0.55);
                        let tg_s = 0.65 * soft_light_channel(g, sh_col[1])
                            + 0.35 * (g + (sh_col[1] - sh_lum) * 0.55);
                        let tb_s = 0.65 * soft_light_channel(b, sh_col[2])
                            + 0.35 * (b + (sh_col[2] - sh_lum) * 0.55);

                        r = (r + (tr_s - r) * sw).max(0.0);
                        g = (g + (tg_s - g) * sw).max(0.0);
                        b = (b + (tb_s - b) * sw).max(0.0);

                        let tr_h = 0.65 * soft_light_channel(r, hi_col[0])
                            + 0.35 * (r + (hi_col[0] - hi_lum) * 0.55);
                        let tg_h = 0.65 * soft_light_channel(g, hi_col[1])
                            + 0.35 * (g + (hi_col[1] - hi_lum) * 0.55);
                        let tb_h = 0.65 * soft_light_channel(b, hi_col[2])
                            + 0.35 * (b + (hi_col[2] - hi_lum) * 0.55);

                        r = (r + (tr_h - r) * hw).max(0.0);
                        g = (g + (tg_h - g) * hw).max(0.0);
                        b = (b + (tb_h - b) * hw).max(0.0);
                    }

                    if do_wheels {
                        let yn = luma709(r, g, b).clamp(0.0, 1.0);
                        let lw = (1.0 - yn).powf(1.3);
                        let vals = [r, g, b];
                        let mut out = [0.0f32; 3];
                        for c in 0..3 {
                            let mut v = (vals[c] + lift[c] * lw).max(0.0);
                            v = if v <= 1.0 {
                                v.powf(gamma_p[c])
                            } else {
                                1.0 + (v - 1.0) * gamma_p[c]
                            };
                            out[c] = (v * gain[c]).max(0.0);
                        }
                        r = out[0];
                        g = out[1];
                        b = out[2];
                    }

                    if do_mojo {
                        let y = luma709(r, g, b).clamp(0.0, 1.0);
                        let warmth = ((r - b).max(0.0) * 2.2).min(1.0);
                        let rg_ok = ((r - g + 0.08) * 3.5).clamp(0.0, 1.0);
                        let skin_mask = (warmth * rg_ok * (1.0 - (y - 0.58).abs() * 1.4).clamp(0.0, 1.0)).clamp(0.0, 1.0);
                        let cool_w = (1.0 - skin_mask) * (1.0 - y * 0.55) * mojo_amt * 0.22;
                        let warm_w = skin_mask * mojo_amt * 0.14;
                        r = (r - cool_w * 0.55 + warm_w * 0.85).max(0.0);
                        g = (g + cool_w * 0.15 + warm_w * 0.22).max(0.0);
                        b = (b + cool_w * 0.55 - warm_w * 0.50).max(0.0);
                    }

                    if do_sat_lum {
                        let y = luma709(r, g, b);
                        let yn = y.clamp(0.0, 1.0);
                        let sh_w = (1.0 - yn) * (1.0 - yn);
                        let hi_w = yn * yn;
                        let mul = (1.0 + sat_sh * sh_w + sat_hi * hi_w).clamp(0.0, 2.5);
                        r = (y + (r - y) * mul).max(0.0);
                        g = (y + (g - y) * mul).max(0.0);
                        b = (y + (b - y) * mul).max(0.0);
                    }

                    rc[i * 3] = r;
                    rc[i * 3 + 1] = g;
                    rc[i * 3 + 2] = b;
                }
            };
            if threads <= 1 {
                run_stage2(rgb, alpha_ref);
            } else {
                thread::scope(|scope| {
                    for (ci, rc) in rgb.chunks_mut(chunk_rows * w * 3).enumerate() {
                        let y0 = ci * chunk_rows;
                        let count = rc.len() / 3;
                        let ac = &alpha_ref[y0 * w..y0 * w + count];
                        scope.spawn(move || run_stage2(rc, ac));
                    }
                });
            }
        }

        // Clarity / Pop (local luminance unsharp contrast, midtone-weighted).
        let clarity = (sanitize(col.clarity) / 100.0).clamp(-1.0, 1.0);
        let clarity_rad = (sanitize(col.clarity_radius) * scale).max(0.5);
        if clarity.abs() > 1e-4 && w > 2 && h > 2 {
            let mut luma_plane = vec![0.0f32; n];
            for i in 0..n {
                if alpha[i] > 1e-6 {
                    luma_plane[i] = luma709(rgb[i * 3], rgb[i * 3 + 1], rgb[i * 3 + 2]);
                }
            }
            let blurred = blur::blur_plane_downsampled(&luma_plane, w, h, clarity_rad * 0.45, 2);
            let gain_c = clarity * 0.85;
            let alpha_ref = alpha;
            let lp_ref = &luma_plane;
            let bl_ref = &blurred;
            let run_clarity = |rc: &mut [f32], ac: &[f32], lc: &[f32], bc: &[f32]| {
                let count = rc.len() / 3;
                for i in 0..count {
                    if ac[i] <= 1e-6 {
                        continue;
                    }
                    let yn = lc[i].clamp(0.0, 1.0);
                    let mid_mask = 0.2 + 0.8 * (4.0 * yn * (1.0 - yn));
                    let delta = (lc[i] - bc[i]) * gain_c * mid_mask;
                    rc[i * 3] = (rc[i * 3] + delta).max(0.0);
                    rc[i * 3 + 1] = (rc[i * 3 + 1] + delta).max(0.0);
                    rc[i * 3 + 2] = (rc[i * 3 + 2] + delta).max(0.0);
                }
            };
            if threads <= 1 {
                run_clarity(rgb, alpha_ref, lp_ref, bl_ref);
            } else {
                thread::scope(|scope| {
                    for (ci, rc) in rgb.chunks_mut(chunk_rows * w * 3).enumerate() {
                        let y0 = ci * chunk_rows;
                        let count = rc.len() / 3;
                        let off = y0 * w;
                        let ac = &alpha_ref[off..off + count];
                        let lc = &lp_ref[off..off + count];
                        let bc = &bl_ref[off..off + count];
                        scope.spawn(move || run_clarity(rc, ac, lc, bc));
                    }
                });
            }
        }
    }

    // -------------------------------------------------------------------------
    // Stage 3: Lens (radial chromatic aberration, diffusion haze, vignette)
    // -------------------------------------------------------------------------
    if !look.lens.is_neutral() {
        let lens = &look.lens;
        let cx = sanitize(params.lens_center_px[0]);
        let cy = sanitize(params.lens_center_px[1]);
        let lw = (params.layer_size[0] * scale).max(1.0);
        let lh = (params.layer_size[1] * scale).max(1.0);
        let max_r = (0.5 * lw).hypot(0.5 * lh).max(1.0);

        // 3a. Radial Chromatic Aberration (shift R outward, B inward; G stays sharp).
        let ca = (sanitize(lens.ca_amount) / 100.0).clamp(-1.0, 1.0);
        if ca.abs() > 1e-4 && w > 2 && h > 2 {
            let src_rgb = rgb.to_vec();
            let alpha_ref = alpha;
            let src_ref = &src_rgb;
            let k_shift = ca * 0.024;
            let run_ca = |y0: usize, rc: &mut [f32]| {
                let rows = rc.len() / (w * 3);
                for ry in 0..rows {
                    let y = y0 + ry;
                    let dy = y as f32 + 0.5 - cy;
                    for x in 0..w {
                        let idx = y * w + x;
                        if alpha_ref[idx] <= 1e-6 {
                            continue;
                        }
                        let dx = x as f32 + 0.5 - cx;
                        let r_norm = dx.hypot(dy) / max_r;
                        let s = k_shift * r_norm * r_norm;
                        let rx = x as f32 - dx * s;
                        let ry_s = y as f32 - dy * s;
                        let bx = x as f32 + dx * s;
                        let by = y as f32 + dy * s;
                        let out_i = (ry * w + x) * 3;
                        rc[out_i] = sample_rgb_bilinear(src_ref, alpha_ref, w, h, rx, ry_s, 0, src_ref[idx * 3]);
                        rc[out_i + 2] = sample_rgb_bilinear(src_ref, alpha_ref, w, h, bx, by, 2, src_ref[idx * 3 + 2]);
                    }
                }
            };
            if threads <= 1 {
                run_ca(0, rgb);
            } else {
                thread::scope(|scope| {
                    for (ci, rc) in rgb.chunks_mut(chunk_rows * w * 3).enumerate() {
                        let y0 = ci * chunk_rows;
                        scope.spawn(move || run_ca(y0, rc));
                    }
                });
            }
        }

        // 3b. Diffusion / Haze Bloom (soft bright-pass dual-layer Gaussian bloom).
        let diff_amt = (sanitize(lens.diffusion_amount) / 100.0).clamp(0.0, 1.0);
        let diff_thresh = (sanitize(lens.diffusion_threshold) / 100.0).clamp(0.0, 1.0);
        let diff_rad = (sanitize(lens.diffusion_radius) * scale).max(0.0);
        if diff_amt > 1e-4 && diff_rad > 0.1 {
            let mut br = vec![0.0f32; n];
            let mut bg = vec![0.0f32; n];
            let mut bb = vec![0.0f32; n];
            let knee = 0.22;
            for i in 0..n {
                let a = alpha[i];
                if a <= 1e-6 {
                    continue;
                }
                let r = rgb[i * 3];
                let g = rgb[i * 3 + 1];
                let b = rgb[i * 3 + 2];
                let y = luma709(r, g, b);
                let wt = smoothstep(diff_thresh - knee, diff_thresh + knee * 0.5, y) * a;
                if wt > 1e-4 {
                    br[i] = r * wt;
                    bg[i] = g * wt;
                    bb[i] = b * wt;
                }
            }
            let (hr, hg, hb) = blur::bloom_planar_rgb(&br, &bg, &bb, w, h, diff_rad);
            let gain_d = diff_amt * 0.72;
            for i in 0..n {
                if alpha[i] <= 1e-6 {
                    continue;
                }
                let o = i * 3;
                // Screen-softened additive haze preserves highlights cleanly.
                rgb[o] = (rgb[o] + hr[i] * gain_d * (1.0 - rgb[o].clamp(0.0, 0.85) * 0.35)).max(0.0);
                rgb[o + 1] = (rgb[o + 1]
                    + hg[i] * gain_d * (1.0 - rgb[o + 1].clamp(0.0, 0.85) * 0.35))
                    .max(0.0);
                rgb[o + 2] = (rgb[o + 2]
                    + hb[i] * gain_d * (1.0 - rgb[o + 2].clamp(0.0, 0.85) * 0.35))
                    .max(0.0);
            }
        }

        // 3b-2. Anamorphic Horizontal Streak Flare.
        let flare_amt = (sanitize(lens.anamorphic_flare) / 100.0).clamp(0.0, 1.0);
        if flare_amt > 1e-4 && w > 4 {
            let fc = [
                sanitize(lens.anamorphic_color[0]).clamp(0.0, 1.0),
                sanitize(lens.anamorphic_color[1]).clamp(0.0, 1.0),
                sanitize(lens.anamorphic_color[2]).clamp(0.0, 1.0),
            ];
            let mut bp = vec![0.0f32; n];
            for i in 0..n {
                if alpha[i] > 1e-6 {
                    let y = luma709(rgb[i * 3], rgb[i * 3 + 1], rgb[i * 3 + 2]);
                    let wt = smoothstep(0.66, 0.96, y) * alpha[i];
                    bp[i] = y * wt;
                }
            }
            let streak_r = ((w as f32 * 0.14).round() as usize).clamp(4, 160);
            let streak = blur::blur_horizontal_plane(&bp, w, h, streak_r);
            let gain_f = flare_amt * 1.15;
            for i in 0..n {
                if alpha[i] > 1e-6 && streak[i] > 1e-4 {
                    let sv = streak[i] * gain_f;
                    let o = i * 3;
                    rgb[o] = (rgb[o] + sv * fc[0]).max(0.0);
                    rgb[o + 1] = (rgb[o + 1] + sv * fc[1]).max(0.0);
                    rgb[o + 2] = (rgb[o + 2] + sv * fc[2]).max(0.0);
                }
            }
        }

        // 3b-3. Atmospheric Optical Haze Veil.
        let haze_amt = (sanitize(lens.haze_amount) / 100.0).clamp(0.0, 1.0);
        if haze_amt > 1e-4 && w > 2 && h > 2 {
            let mut luma_p = vec![0.0f32; n];
            for i in 0..n {
                if alpha[i] > 1e-6 {
                    luma_p[i] = luma709(rgb[i * 3], rgb[i * 3 + 1], rgb[i * 3 + 2]);
                }
            }
            let veil_rad = (24.0 * scale).max(6.0);
            let veil = blur::blur_plane_downsampled(&luma_p, w, h, veil_rad, 2);
            let hv = haze_amt * 0.34;
            let lift_f = haze_amt * 0.045;
            for i in 0..n {
                if alpha[i] > 1e-6 {
                    let v = veil[i] * hv + lift_f;
                    let o = i * 3;
                    rgb[o] = (rgb[o] * (1.0 - hv * 0.35) + v * 1.02).max(0.0);
                    rgb[o + 1] = (rgb[o + 1] * (1.0 - hv * 0.35) + v * 1.00).max(0.0);
                    rgb[o + 2] = (rgb[o + 2] * (1.0 - hv * 0.35) + v * 0.96).max(0.0);
                }
            }
        }

        // 3c. Radial Vignette.
        let vig_amt = (sanitize(lens.vignette_amount) / 100.0).clamp(0.0, 1.0);
        if vig_amt > 1e-4 {
            let mid = (sanitize(lens.vignette_midpoint) / 100.0).clamp(0.0, 1.0);
            let feather = (sanitize(lens.vignette_feather) / 100.0).clamp(0.02, 1.0);
            let roundness = (sanitize(lens.vignette_roundness) / 100.0).clamp(-1.0, 1.0);
            let rx_e = (0.5 * lw).max(1.0);
            let ry_e = (0.5 * lh).max(1.0);
            let r_c = 0.5 * (rx_e + ry_e);
            let round_t = (roundness + 1.0) * 0.5;
            // Optical vignette: keep central area clean and roll off smoothly toward corners.
            let mid_r = 0.25 + mid * 1.15;
            let half_f = 0.12 + feather * 0.65;
            let edge0 = (mid_r - half_f * 0.55).max(0.05);
            let edge1 = (mid_r + half_f * 0.85).max(edge0 + 0.12);
            let alpha_ref = alpha;

            let run_vig = |y0: usize, rc: &mut [f32]| {
                let rows = rc.len() / (w * 3);
                for ry in 0..rows {
                    let y = y0 + ry;
                    let dy = y as f32 + 0.5 - cy;
                    for x in 0..w {
                        let idx = y * w + x;
                        if alpha_ref[idx] <= 1e-6 {
                            continue;
                        }
                        let dx = x as f32 + 0.5 - cx;
                        let d_ell = ((dx / rx_e).powi(2) + (dy / ry_e).powi(2)).sqrt();
                        let d_cir = (dx * dx + dy * dy).sqrt() / r_c;
                        let dist = d_ell + (d_cir - d_ell) * round_t;
                        let v = smoothstep(edge0, edge1, dist);
                        let mul = 2.0_f32.powf(-v * vig_amt * 2.4);
                        let o = (ry * w + x) * 3;
                        rc[o] *= mul;
                        rc[o + 1] *= mul;
                        rc[o + 2] *= mul;
                    }
                }
            };
            if threads <= 1 {
                run_vig(0, rgb);
            } else {
                thread::scope(|scope| {
                    for (ci, rc) in rgb.chunks_mut(chunk_rows * w * 3).enumerate() {
                        let y0 = ci * chunk_rows;
                        scope.spawn(move || run_vig(y0, rc));
                    }
                });
            }
        }
    }

    // -------------------------------------------------------------------------
    // Stage 4: Film (halation, filmic S-curve, crush/fade blacks, grain)
    // -------------------------------------------------------------------------
    if !look.film.is_neutral() {
        let film = &look.film;

        // 4a. Halation (warm red-orange emulsion glow bleeding around bright edges).
        let hal_amt = (sanitize(film.halation_amount) / 100.0).clamp(0.0, 1.0);
        let hal_thresh = (sanitize(film.halation_threshold) / 100.0).clamp(0.0, 1.0);
        let hal_rad = (sanitize(film.halation_radius) * scale).max(0.0);
        if hal_amt > 1e-4 && hal_rad > 0.1 {
            let mut hp = vec![0.0f32; n];
            let knee = 0.18;
            for i in 0..n {
                let a = alpha[i];
                if a <= 1e-6 {
                    continue;
                }
                let r = rgb[i * 3];
                let y = luma709(r, rgb[i * 3 + 1], rgb[i * 3 + 2]);
                let energy = 0.65 * y + 0.35 * r;
                let wt = smoothstep(hal_thresh - knee, hal_thresh + knee * 0.4, energy);
                if wt > 1e-4 {
                    hp[i] = energy * wt * a;
                }
            }
            let sigma_core = (hal_rad * 0.25).max(0.6);
            let sigma_wide = (hal_rad * 0.72).max(1.4);
            let h_core = blur::blur_plane_downsampled(&hp, w, h, sigma_core, 2);
            let h_wide = blur::blur_plane_downsampled(&hp, w, h, sigma_wide, 2);
            let gain_h = hal_amt * 0.95;
            for i in 0..n {
                if alpha[i] <= 1e-6 {
                    continue;
                }
                let g_val = (h_core[i] * 0.45 + h_wide[i] * 0.55) * gain_h;
                let o = i * 3;
                rgb[o] = (rgb[o] + g_val * 1.00).max(0.0);
                rgb[o + 1] = (rgb[o + 1] + g_val * 0.28).max(0.0);
                rgb[o + 2] = (rgb[o + 2] + g_val * 0.07).max(0.0);
            }
        }

        // 4b. Filmic S-curve, Crush Blacks, Fade Blacks, and Film Grain.
        let filmic = (sanitize(film.filmic_curve) / 100.0).clamp(0.0, 1.0);
        let crush = (sanitize(film.crush_blacks) / 100.0).clamp(0.0, 1.0);
        let fade = (sanitize(film.fade_blacks) / 100.0).clamp(0.0, 1.0);
        let t_blk = (sanitize(film.tone_black) / 50.0).clamp(-1.0, 1.0);
        let t_mid = (sanitize(film.tone_mid) / 50.0).clamp(-1.0, 1.0);
        let t_wht = (sanitize(film.tone_white) / 50.0).clamp(-1.0, 1.0);
        let do_lut = film.custom_curve_lut.is_some();
        let lut_ref = film.custom_curve_lut.as_ref();
        let do_tone = !do_lut && (t_blk.abs() > 1e-4 || t_mid.abs() > 1e-4 || t_wht.abs() > 1e-4);
        let grain_amt = (sanitize(film.grain_amount) / 100.0).clamp(0.0, 1.0);
        let grain_size = (sanitize(film.grain_size).clamp(0.5, 4.0) * scale).max(0.5);
        let grain_color = (sanitize(film.grain_color) / 100.0).clamp(0.0, 1.0);
        let frame_bucket = (sanitize(params.time as f32) * 1000.0).round() as i32 as u32;
        let frame_hash = hash_u32(frame_bucket ^ film.grain_seed.wrapping_mul(0x27d4_eb2d));
        let inv_grain_size = 1.0 / grain_size;

        if do_lut || filmic > 1e-4 || crush > 1e-4 || fade > 1e-4 || do_tone || grain_amt > 1e-4 {
            let alpha_ref = alpha;
            let run_stage4 = |y0: usize, rc: &mut [f32]| {
                let rows = rc.len() / (w * 3);
                for ry in 0..rows {
                    let y = y0 + ry;
                    for x in 0..w {
                        let idx = y * w + x;
                        if alpha_ref[idx] <= 1e-6 {
                            continue;
                        }
                        let o = (ry * w + x) * 3;
                        let mut r = rc[o];
                        let mut g = rc[o + 1];
                        let mut b = rc[o + 2];

                        if let Some(lut) = lut_ref {
                            r = sample_curve_lut(lut, r);
                            g = sample_curve_lut(lut, g);
                            b = sample_curve_lut(lut, b);
                        }

                        if filmic > 1e-4 {
                            r = apply_filmic(r, filmic);
                            g = apply_filmic(g, filmic);
                            b = apply_filmic(b, filmic);
                        }

                        if crush > 1e-4 {
                            r = apply_crush(r, crush);
                            g = apply_crush(g, crush);
                            b = apply_crush(b, crush);
                        }

                        if fade > 1e-4 {
                            let floor = fade * 0.14;
                            let scale_f = 1.0 - floor * 0.60;
                            r = floor + r * scale_f;
                            g = floor + g * scale_f;
                            b = floor + b * scale_f;
                        }

                        if do_tone {
                            r = apply_weighted_tone(r, t_blk, t_mid, t_wht);
                            g = apply_weighted_tone(g, t_blk, t_mid, t_wht);
                            b = apply_weighted_tone(b, t_blk, t_mid, t_wht);
                        }

                        if grain_amt > 1e-4 {
                            let yn = luma709(r, g, b).clamp(0.0, 1.0);
                            let env = 0.28 + 0.92 * (4.0 * yn * (1.0 - yn));
                            let amp = grain_amt * 0.14 * env;
                            let gx = x as f32 * inv_grain_size;
                            let gy = y as f32 * inv_grain_size;
                            let n_mono = smooth_grain(gx, gy, frame_hash, 0);
                            if grain_color > 1e-4 {
                                let nr = n_mono + (smooth_grain(gx, gy, frame_hash, 1) - n_mono) * grain_color;
                                let ng = n_mono + (smooth_grain(gx, gy, frame_hash, 2) - n_mono) * grain_color;
                                let nb = n_mono + (smooth_grain(gx, gy, frame_hash, 3) - n_mono) * grain_color;
                                r = (r + nr * amp).max(0.0);
                                g = (g + ng * amp).max(0.0);
                                b = (b + nb * amp).max(0.0);
                            } else {
                                let d = n_mono * amp;
                                r = (r + d).max(0.0);
                                g = (g + d).max(0.0);
                                b = (b + d).max(0.0);
                            }
                        }

                        rc[o] = r;
                        rc[o + 1] = g;
                        rc[o + 2] = b;
                    }
                }
            };
            if threads <= 1 {
                run_stage4(0, rgb);
            } else {
                thread::scope(|scope| {
                    for (ci, rc) in rgb.chunks_mut(chunk_rows * w * 3).enumerate() {
                        let y0 = ci * chunk_rows;
                        scope.spawn(move || run_stage4(y0, rc));
                    }
                });
            }
        }
    }

}

#[inline]
fn apply_contrast(v: f32, contrast: f32) -> f32 {
    let x = v.max(0.0);
    if contrast >= 0.0 {
        if x <= 1.0 {
            let s = x * x * (3.0 - 2.0 * x);
            let punch = 0.5 + (s - 0.5) * (1.0 + contrast * 0.25);
            (x + (punch - x) * contrast).max(0.0)
        } else {
            // Smooth HDR continuation preserving super-white slope.
            let slope = 1.0 + contrast * 0.30;
            1.0 + (x - 1.0) * slope
        }
    } else {
        let t = (-contrast) * 0.65;
        x + (0.5 - x) * t
    }
}

#[inline]
pub fn sample_curve_lut(lut: &[f32; 256], v: f32) -> f32 {
    if v <= 0.0 {
        return lut[0];
    }
    if v >= 1.0 {
        // Preserve HDR headroom smoothly above 1.0 with unit-ish slope
        return lut[255] + (v - 1.0);
    }
    let f = v * 255.0;
    let i = f.floor() as usize;
    let i1 = (i + 1).min(255);
    let frac = f - i as f32;
    lut[i] + (lut[i1] - lut[i]) * frac
}

#[inline]
pub fn apply_filmic(v: f32, amount: f32) -> f32 {
    let x = v.max(0.0);
    let curved = if x <= 1.0 {
        // Gentle filmic toe & shoulder S-curve anchored at 0 and 1.
        let s = x * x * (3.0 - 2.0 * x);
        let toe = x * (0.85 + 0.15 * x);
        0.72 * s + 0.28 * toe
    } else {
        // Smooth logarithmic-like shoulder compression for HDR highlights.
        1.0 + (1.0 - (-(x - 1.0) * 1.15).exp()) * 0.42
    };
    (x + (curved - x) * amount).max(0.0)
}

#[inline]
pub fn apply_crush(v: f32, amount: f32) -> f32 {
    let x = v.max(0.0);
    let w = 1.0 - smoothstep(0.0, 0.48, x);
    (x - amount * 0.14 * w).max(0.0)
}

#[inline]
pub fn apply_weighted_tone(v: f32, blk: f32, mid: f32, wht: f32) -> f32 {
    let x = v.max(0.0);
    let u = x.clamp(0.0, 1.0);
    let inv = 1.0 - u;
    let delta = blk * 0.22 * inv * inv + mid * 0.24 * 2.0 * u * inv + wht * 0.22 * u * u;
    (x + delta).max(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_gradient(w: usize, h: usize) -> Vec<f32> {
        let mut buf = vec![0.0f32; w * h * 4];
        for y in 0..h {
            for x in 0..w {
                let u = x as f32 / (w - 1).max(1) as f32;
                let v = y as f32 / (h - 1).max(1) as f32;
                let i = (y * w + x) * 4;
                let r = (u * 0.95 + 0.03).clamp(0.0, 1.0);
                let g = (v * 0.85 + (1.0 - u) * 0.15).clamp(0.0, 1.0);
                let b = ((1.0 - v) * 0.90 + 0.05).clamp(0.0, 1.0);
                let a = if x < 4 && y < 4 { 0.0 } else { 1.0 };
                buf[i] = r * a;
                buf[i + 1] = g * a;
                buf[i + 2] = b * a;
                buf[i + 3] = a;
            }
        }
        buf
    }

    fn max_abs_diff(a: &[f32], b: &[f32]) -> f32 {
        a.iter()
            .zip(b.iter())
            .map(|(x, y)| (x - y).abs())
            .fold(0.0f32, f32::max)
    }

    fn mean_abs_diff(a: &[f32], b: &[f32]) -> f32 {
        let sum: f32 = a.iter().zip(b.iter()).map(|(x, y)| (x - y).abs()).sum();
        sum / a.len().max(1) as f32
    }

    #[test]
    fn neutral_and_mix_zero_are_bit_exact_identity() {
        let src = test_gradient(64, 48);
        let mut out_neutral = src.clone();
        let params_neutral = Params {
            layer_size: [64.0, 48.0],
            lens_center_px: [32.0, 24.0],
            ..Params::default()
        };
        render(&mut out_neutral, 64, 48, &params_neutral).unwrap();
        assert_eq!(out_neutral, src);

        let mut out_mix0 = src.clone();
        let params_mix0 = Params {
            preset: LookPreset::CyberpunkNeon,
            mix: 0.0,
            strength: 1.0,
            layer_size: [64.0, 48.0],
            lens_center_px: [32.0, 24.0],
            look: LookPreset::CyberpunkNeon.config(),
            ..Params::default()
        };
        render(&mut out_mix0, 64, 48, &params_mix0).unwrap();
        assert_eq!(out_mix0, src);

        let mut out_str0 = src.clone();
        let params_str0 = Params {
            preset: LookPreset::HighContrastImpact,
            mix: 1.0,
            strength: 0.0,
            layer_size: [64.0, 48.0],
            lens_center_px: [32.0, 24.0],
            look: LookPreset::HighContrastImpact.config(),
            ..Params::default()
        };
        render(&mut out_str0, 64, 48, &params_str0).unwrap();
        assert_eq!(out_str0, src);
    }

    #[test]
    fn all_eight_presets_render_finite_and_distinct() {
        let src = test_gradient(96, 64);
        let mut rendered = Vec::new();
        for idx in 0..LookPreset::COUNT as i32 {
            let preset = LookPreset::from_index(idx);
            let mut buf = src.clone();
            let params = Params {
                preset,
                strength: 1.0,
                mix: 1.0,
                time: 1.25,
                scale: 1.0,
                origin: [0.0, 0.0],
                layer_size: [96.0, 64.0],
                lens_center_px: [48.0, 32.0],
                look: preset.config(),
            };
            render(&mut buf, 96, 64, &params).unwrap();
            assert!(buf.iter().all(|v| v.is_finite()), "preset {idx} produced NaN/Inf");
            // Transparent corner must stay transparent zero.
            assert_eq!(&buf[0..4], &[0.0, 0.0, 0.0, 0.0]);
            if idx == 0 {
                assert_eq!(buf, src);
            } else {
                let d = mean_abs_diff(&buf, &src);
                assert!(d > 0.02, "preset {idx} changed image too little: {d}");
            }
            rendered.push(buf);
        }
        // Ensure every pair of distinct presets produces meaningfully different output.
        for i in 0..rendered.len() {
            for j in (i + 1)..rendered.len() {
                let d = mean_abs_diff(&rendered[i], &rendered[j]);
                assert!(d > 0.015, "presets {i} and {j} are too similar: {d}");
            }
        }
    }

    #[test]
    fn grain_is_deterministic_and_time_varying() {
        let src = vec![0.4f32; 64 * 48 * 4].chunks(4).flat_map(|_| [0.4, 0.4, 0.4, 1.0]).collect::<Vec<_>>();
        let mut look = LookConfig::neutral();
        look.film.grain_amount = 45.0;
        look.film.grain_size = 1.2;

        let p1 = Params {
            time: 0.5,
            layer_size: [64.0, 48.0],
            lens_center_px: [32.0, 24.0],
            look,
            ..Params::default()
        };
        let mut a = src.clone();
        let mut b = src.clone();
        render(&mut a, 64, 48, &p1).unwrap();
        render(&mut b, 64, 48, &p1).unwrap();
        assert_eq!(a, b, "same time must produce bit-identical grain");

        let p2 = Params { time: 1.5, ..p1 };
        let mut c = src.clone();
        render(&mut c, 64, 48, &p2).unwrap();
        assert!(max_abs_diff(&a, &c) > 0.01, "different time must change grain pattern");
    }

    #[test]
    fn exposure_and_premul_alpha_and_hdr_preserved() {
        let mut buf = vec![
            0.25, 0.25, 0.25, 0.5, // premul straight=0.5, a=0.5
            1.6, 1.2, 0.8, 1.0,    // HDR value > 1.0
            0.0, 0.0, 0.0, 0.0,    // transparent
            f32::NAN, f32::INFINITY, -0.5, 1.0, // bad floats
        ];
        let mut look = LookConfig::neutral();
        look.subject.exposure_ev = 1.0; // +1 EV doubles linear luminance
        let params = Params {
            layer_size: [2.0, 2.0],
            lens_center_px: [1.0, 1.0],
            look,
            ..Params::default()
        };
        render(&mut buf, 2, 2, &params).unwrap();
        assert!(buf.iter().all(|v| v.is_finite()));
        assert!((buf[3] - 0.5).abs() < 1e-6);
        // Straight 0.5 at +1 EV should be brighter than 0.5 -> premul > 0.25.
        assert!(buf[0] > 0.30 && buf[0] < 0.5, "got {}", buf[0]);
        // HDR pixel remains > 1.6 after +1 EV.
        assert!(buf[4] > 2.0, "HDR highlight lost: {}", buf[4]);
        // Transparent stays 0.
        assert_eq!(&buf[8..12], &[0.0, 0.0, 0.0, 0.0]);
    }

    #[test]
    fn lens_ca_vignette_diffusion_and_halation_transform_pixels() {
        let w = 80usize;
        let h = 60usize;
        let mut src = vec![0.0f32; w * h * 4];
        for y in 0..h {
            for x in 0..w {
                let i = (y * w + x) * 4;
                // Bright square in center + vertical stripes near edges.
                let v = if (30..50).contains(&x) && (20..40).contains(&y) {
                    1.0
                } else if (x % 8) < 4 {
                    0.55
                } else {
                    0.08
                };
                src[i] = v;
                src[i + 1] = v;
                src[i + 2] = v;
                src[i + 3] = 1.0;
            }
        }

        // Vignette darkens corners vs center.
        let mut vig_buf = src.clone();
        let mut vig_look = LookConfig::neutral();
        vig_look.lens.vignette_amount = 80.0;
        vig_look.lens.vignette_midpoint = 35.0;
        vig_look.lens.vignette_feather = 50.0;
        render(
            &mut vig_buf,
            w,
            h,
            &Params {
                layer_size: [w as f32, h as f32],
                lens_center_px: [w as f32 * 0.5, h as f32 * 0.5],
                look: vig_look,
                ..Params::default()
            },
        )
        .unwrap();
        assert!(vig_buf[0] < src[0] * 0.5, "vignette should darken corner");

        // Halation warms dark pixels adjacent to bright square.
        let mut hal_buf = src.clone();
        let mut hal_look = LookConfig::neutral();
        hal_look.film.halation_amount = 90.0;
        hal_look.film.halation_threshold = 60.0;
        hal_look.film.halation_radius = 18.0;
        render(
            &mut hal_buf,
            w,
            h,
            &Params {
                layer_size: [w as f32, h as f32],
                lens_center_px: [w as f32 * 0.5, h as f32 * 0.5],
                look: hal_look,
                ..Params::default()
            },
        )
        .unwrap();
        let adj = (30 * w + 28) * 4;
        assert!(
            hal_buf[adj] > hal_buf[adj + 2] + 0.02,
            "halation should add warm red > blue glow"
        );

        // Chromatic aberration separates R and B near edge stripes.
        let mut ca_buf = src.clone();
        let mut ca_look = LookConfig::neutral();
        ca_look.lens.ca_amount = 100.0;
        render(
            &mut ca_buf,
            w,
            h,
            &Params {
                layer_size: [w as f32, h as f32],
                lens_center_px: [w as f32 * 0.5, h as f32 * 0.5],
                look: ca_look,
                ..Params::default()
            },
        )
        .unwrap();
        let edge_diff: f32 = (0..w)
            .map(|x| {
                let i = (4 * w + x) * 4;
                (ca_buf[i] - ca_buf[i + 2]).abs()
            })
            .sum();
        assert!(edge_diff > 1.0, "CA should separate R and B along edges");
    }

    #[test]
    fn clarity_increases_local_edge_contrast() {
        let w = 64usize;
        let h = 48usize;
        let mut src = vec![0.0f32; w * h * 4];
        for y in 0..h {
            for x in 0..w {
                let i = (y * w + x) * 4;
                let v = if x < w / 2 { 0.35 } else { 0.65 };
                src[i] = v;
                src[i + 1] = v;
                src[i + 2] = v;
                src[i + 3] = 1.0;
            }
        }
        let mut out = src.clone();
        let mut look = LookConfig::neutral();
        look.color.clarity = 80.0;
        look.color.clarity_radius = 14.0;
        render(
            &mut out,
            w,
            h,
            &Params {
                layer_size: [w as f32, h as f32],
                lens_center_px: [w as f32 * 0.5, h as f32 * 0.5],
                look,
                ..Params::default()
            },
        )
        .unwrap();
        let left_edge = ((h / 2) * w + (w / 2 - 1)) * 4;
        let right_edge = ((h / 2) * w + (w / 2)) * 4;
        assert!(out[left_edge] < src[left_edge], "dark edge side should deepen");
        assert!(out[right_edge] > src[right_edge], "bright edge side should brighten");
    }

    #[test]
    fn vignette_preserves_center_at_full_and_preview_scale() {
        let w = 160usize;
        let h = 90usize;
        let src: Vec<f32> = (0..w * h).flat_map(|_| [0.8, 0.8, 0.8, 1.0]).collect();
        for scale in [1.0_f32, 0.33_f32] {
            let mut out = src.clone();
            let mut look = LookConfig::neutral();
            look.lens.vignette_amount = 100.0;
            look.lens.vignette_midpoint = 50.0;
            look.lens.vignette_feather = 55.0;
            render(
                &mut out,
                w,
                h,
                &Params {
                    scale,
                    layer_size: [w as f32 / scale, h as f32 / scale],
                    lens_center_px: [w as f32 * 0.5, h as f32 * 0.5],
                    look,
                    ..Params::default()
                },
            )
            .unwrap();
            let center_i = ((h / 2) * w + (w / 2)) * 4;
            let corner_i = 0;
            assert!(out[center_i] > 0.78, "scale={scale} center darkened too much: {}", out[center_i]);
            assert!(out[corner_i] < 0.35, "scale={scale} corner not dark enough: {}", out[corner_i]);
        }
    }

    #[test]
    fn stage_enable_flags_and_slider_deltas_work() {
        let mut cfg = LookPreset::BlockbusterTealOrange.config();
        let mut slider = LookConfig::neutral();
        slider.lens.enabled = false;
        slider.film.enabled = false;
        slider.subject.exposure_ev = 0.5;
        cfg.apply_slider_deltas(&slider);
        assert!(!cfg.lens.enabled);
        assert!(!cfg.film.enabled);
        assert!((cfg.subject.exposure_ev - 0.55).abs() < 1e-4);
        assert!((cfg.color.split_strength - 52.0).abs() < 1e-4);
    }
}
