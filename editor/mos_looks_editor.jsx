// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 MOSSLS
//
// mos_looks_editor.jsx - Companion dockable ScriptUI editor panel for mos_looks (mos.looks).
// Install into EffectCraft's Scripts/ScriptUI Panels/ folder, or run via File > Scripts.
// Uses only ES3-safe syntax and EffectCraft-supported ScriptUI controls:
//   panel, group, dropdownlist, checkbox, slider, edittext, button, statictext, tabbedpanel/tab.

(function (thisObj) {
    var EFFECT_ID = "mos.looks";
    var EFFECT_NAME = "mos_looks";
    var SCHEMA_VERSION = 1;

    var PRESET_LABELS = [
        "0: Custom",
        "1: Blockbuster Teal-Orange",
        "2: Cyberpunk Neon",
        "3: Bleach Bypass",
        "4: Warm Film",
        "5: Moody Dark",
        "6: Anime Vibrant",
        "7: High-Contrast Impact"
    ];

    var PRESET_SLUGS = [
        "custom",
        "blockbuster_teal_orange",
        "cyberpunk_neon",
        "bleach_bypass",
        "warm_film",
        "moody_dark",
        "anime_vibrant",
        "high_contrast_impact"
    ];

    function cloneArr(a) {
        var out = [];
        for (var i = 0; i < a.length; i++) {
            out.push(a[i]);
        }
        return out;
    }

    function cloneConfig(c) {
        return {
            subject: {
                enabled: !!c.subject.enabled,
                exposure_ev: c.subject.exposure_ev,
                contrast: c.subject.contrast,
                temperature: c.subject.temperature,
                tint: c.subject.tint,
                saturation: c.subject.saturation,
                shadows: c.subject.shadows,
                highlights: c.subject.highlights
            },
            color: {
                enabled: !!c.color.enabled,
                split_strength: c.color.split_strength,
                split_balance: c.color.split_balance,
                split_shadow_color: cloneArr(c.color.split_shadow_color),
                split_highlight_color: cloneArr(c.color.split_highlight_color),
                wheel_lift: cloneArr(c.color.wheel_lift),
                wheel_gamma: cloneArr(c.color.wheel_gamma),
                wheel_gain: cloneArr(c.color.wheel_gain),
                clarity: c.color.clarity,
                clarity_radius: c.color.clarity_radius
            },
            lens: {
                enabled: !!c.lens.enabled,
                diffusion_amount: c.lens.diffusion_amount,
                diffusion_threshold: c.lens.diffusion_threshold,
                diffusion_radius: c.lens.diffusion_radius,
                ca_amount: c.lens.ca_amount,
                vignette_amount: c.lens.vignette_amount,
                vignette_midpoint: c.lens.vignette_midpoint,
                vignette_feather: c.lens.vignette_feather,
                vignette_roundness: c.lens.vignette_roundness,
                center: cloneArr(c.lens.center)
            },
            film: {
                enabled: !!c.film.enabled,
                filmic_curve: c.film.filmic_curve,
                crush_blacks: c.film.crush_blacks,
                fade_blacks: c.film.fade_blacks,
                halation_amount: c.film.halation_amount,
                halation_threshold: c.film.halation_threshold,
                halation_radius: c.film.halation_radius,
                grain_amount: c.film.grain_amount,
                grain_size: c.film.grain_size,
                grain_color: c.film.grain_color,
                grain_seed: c.film.grain_seed
            }
        };
    }

    // Exact preset definitions matching helper/src/engine.rs LookPreset::config().
    var PRESETS = [
        // 0: Custom (neutral)
        {
            subject: { enabled: true, exposure_ev: 0.0, contrast: 0.0, temperature: 0.0, tint: 0.0, saturation: 100.0, shadows: 0.0, highlights: 0.0 },
            color: { enabled: true, split_strength: 0.0, split_balance: 0.0, split_shadow_color: [0.12, 0.48, 0.56], split_highlight_color: [0.98, 0.62, 0.28], wheel_lift: [0.5, 0.5, 0.5], wheel_gamma: [0.5, 0.5, 0.5], wheel_gain: [0.5, 0.5, 0.5], clarity: 0.0, clarity_radius: 24.0 },
            lens: { enabled: true, diffusion_amount: 0.0, diffusion_threshold: 62.0, diffusion_radius: 28.0, ca_amount: 0.0, vignette_amount: 0.0, vignette_midpoint: 50.0, vignette_feather: 55.0, vignette_roundness: 0.0, center: [0.5, 0.5] },
            film: { enabled: true, filmic_curve: 0.0, crush_blacks: 0.0, fade_blacks: 0.0, halation_amount: 0.0, halation_threshold: 72.0, halation_radius: 22.0, grain_amount: 0.0, grain_size: 1.3, grain_color: 25.0, grain_seed: 0 }
        },
        // 1: Blockbuster Teal-Orange
        {
            subject: { enabled: true, exposure_ev: 0.05, contrast: 18.0, temperature: 8.0, tint: -2.0, saturation: 106.0, shadows: -8.0, highlights: 6.0 },
            color: { enabled: true, split_strength: 52.0, split_balance: -6.0, split_shadow_color: [0.08, 0.46, 0.60], split_highlight_color: [1.00, 0.58, 0.22], wheel_lift: [0.46, 0.50, 0.53], wheel_gamma: [0.50, 0.50, 0.50], wheel_gain: [0.55, 0.51, 0.45], clarity: 18.0, clarity_radius: 26.0 },
            lens: { enabled: true, diffusion_amount: 14.0, diffusion_threshold: 65.0, diffusion_radius: 30.0, ca_amount: 4.0, vignette_amount: 28.0, vignette_midpoint: 48.0, vignette_feather: 58.0, vignette_roundness: 0.0, center: [0.5, 0.5] },
            film: { enabled: true, filmic_curve: 42.0, crush_blacks: 14.0, fade_blacks: 3.0, halation_amount: 12.0, halation_threshold: 74.0, halation_radius: 22.0, grain_amount: 10.0, grain_size: 1.25, grain_color: 20.0, grain_seed: 0 }
        },
        // 2: Cyberpunk Neon
        {
            subject: { enabled: true, exposure_ev: 0.05, contrast: 26.0, temperature: -22.0, tint: 16.0, saturation: 124.0, shadows: -12.0, highlights: 14.0 },
            color: { enabled: true, split_strength: 66.0, split_balance: 4.0, split_shadow_color: [0.04, 0.72, 0.94], split_highlight_color: [0.98, 0.18, 0.74], wheel_lift: [0.43, 0.51, 0.57], wheel_gamma: [0.50, 0.48, 0.54], wheel_gain: [0.57, 0.47, 0.58], clarity: 28.0, clarity_radius: 22.0 },
            lens: { enabled: true, diffusion_amount: 38.0, diffusion_threshold: 46.0, diffusion_radius: 34.0, ca_amount: 24.0, vignette_amount: 38.0, vignette_midpoint: 44.0, vignette_feather: 54.0, vignette_roundness: 0.0, center: [0.5, 0.5] },
            film: { enabled: true, filmic_curve: 48.0, crush_blacks: 22.0, fade_blacks: 0.0, halation_amount: 30.0, halation_threshold: 58.0, halation_radius: 26.0, grain_amount: 14.0, grain_size: 1.2, grain_color: 40.0, grain_seed: 0 }
        },
        // 3: Bleach Bypass
        {
            subject: { enabled: true, exposure_ev: -0.05, contrast: 36.0, temperature: -6.0, tint: -2.0, saturation: 48.0, shadows: -22.0, highlights: -10.0 },
            color: { enabled: true, split_strength: 20.0, split_balance: -8.0, split_shadow_color: [0.24, 0.34, 0.42], split_highlight_color: [0.76, 0.74, 0.68], wheel_lift: [0.47, 0.49, 0.51], wheel_gamma: [0.49, 0.50, 0.50], wheel_gain: [0.53, 0.53, 0.51], clarity: 40.0, clarity_radius: 20.0 },
            lens: { enabled: true, diffusion_amount: 8.0, diffusion_threshold: 72.0, diffusion_radius: 20.0, ca_amount: 0.0, vignette_amount: 34.0, vignette_midpoint: 46.0, vignette_feather: 52.0, vignette_roundness: 0.0, center: [0.5, 0.5] },
            film: { enabled: true, filmic_curve: 58.0, crush_blacks: 34.0, fade_blacks: 4.0, halation_amount: 8.0, halation_threshold: 78.0, halation_radius: 18.0, grain_amount: 28.0, grain_size: 1.45, grain_color: 10.0, grain_seed: 0 }
        },
        // 4: Warm Film
        {
            subject: { enabled: true, exposure_ev: 0.12, contrast: 8.0, temperature: 26.0, tint: 6.0, saturation: 108.0, shadows: 18.0, highlights: -14.0 },
            color: { enabled: true, split_strength: 30.0, split_balance: 8.0, split_shadow_color: [0.26, 0.20, 0.14], split_highlight_color: [1.00, 0.76, 0.44], wheel_lift: [0.52, 0.50, 0.47], wheel_gamma: [0.53, 0.50, 0.47], wheel_gain: [0.56, 0.51, 0.44], clarity: 6.0, clarity_radius: 28.0 },
            lens: { enabled: true, diffusion_amount: 20.0, diffusion_threshold: 58.0, diffusion_radius: 32.0, ca_amount: 4.0, vignette_amount: 22.0, vignette_midpoint: 54.0, vignette_feather: 64.0, vignette_roundness: 10.0, center: [0.5, 0.5] },
            film: { enabled: true, filmic_curve: 36.0, crush_blacks: 0.0, fade_blacks: 22.0, halation_amount: 34.0, halation_threshold: 60.0, halation_radius: 26.0, grain_amount: 24.0, grain_size: 1.5, grain_color: 36.0, grain_seed: 0 }
        },
        // 5: Moody Dark
        {
            subject: { enabled: true, exposure_ev: -0.45, contrast: 20.0, temperature: -18.0, tint: -5.0, saturation: 74.0, shadows: -18.0, highlights: -26.0 },
            color: { enabled: true, split_strength: 42.0, split_balance: -14.0, split_shadow_color: [0.10, 0.24, 0.36], split_highlight_color: [0.76, 0.66, 0.54], wheel_lift: [0.46, 0.48, 0.52], wheel_gamma: [0.48, 0.49, 0.51], wheel_gain: [0.50, 0.50, 0.52], clarity: 16.0, clarity_radius: 26.0 },
            lens: { enabled: true, diffusion_amount: 12.0, diffusion_threshold: 62.0, diffusion_radius: 30.0, ca_amount: 6.0, vignette_amount: 50.0, vignette_midpoint: 42.0, vignette_feather: 60.0, vignette_roundness: 0.0, center: [0.5, 0.5] },
            film: { enabled: true, filmic_curve: 46.0, crush_blacks: 18.0, fade_blacks: 14.0, halation_amount: 10.0, halation_threshold: 72.0, halation_radius: 22.0, grain_amount: 18.0, grain_size: 1.35, grain_color: 18.0, grain_seed: 0 }
        },
        // 6: Anime Vibrant
        {
            subject: { enabled: true, exposure_ev: 0.16, contrast: 12.0, temperature: -4.0, tint: 8.0, saturation: 134.0, shadows: 24.0, highlights: 12.0 },
            color: { enabled: true, split_strength: 26.0, split_balance: 10.0, split_shadow_color: [0.22, 0.54, 0.96], split_highlight_color: [1.00, 0.78, 0.62], wheel_lift: [0.49, 0.51, 0.54], wheel_gamma: [0.51, 0.51, 0.52], wheel_gain: [0.54, 0.52, 0.50], clarity: 16.0, clarity_radius: 22.0 },
            lens: { enabled: true, diffusion_amount: 42.0, diffusion_threshold: 50.0, diffusion_radius: 34.0, ca_amount: 6.0, vignette_amount: 10.0, vignette_midpoint: 62.0, vignette_feather: 70.0, vignette_roundness: 20.0, center: [0.5, 0.5] },
            film: { enabled: true, filmic_curve: 22.0, crush_blacks: 0.0, fade_blacks: 5.0, halation_amount: 18.0, halation_threshold: 64.0, halation_radius: 24.0, grain_amount: 0.0, grain_size: 1.0, grain_color: 0.0, grain_seed: 0 }
        },
        // 7: High-Contrast Impact
        {
            subject: { enabled: true, exposure_ev: 0.08, contrast: 42.0, temperature: 4.0, tint: 0.0, saturation: 114.0, shadows: -28.0, highlights: 22.0 },
            color: { enabled: true, split_strength: 34.0, split_balance: -4.0, split_shadow_color: [0.10, 0.34, 0.58], split_highlight_color: [1.00, 0.68, 0.30], wheel_lift: [0.46, 0.48, 0.51], wheel_gamma: [0.50, 0.50, 0.50], wheel_gain: [0.56, 0.53, 0.47], clarity: 44.0, clarity_radius: 20.0 },
            lens: { enabled: true, diffusion_amount: 12.0, diffusion_threshold: 68.0, diffusion_radius: 22.0, ca_amount: 12.0, vignette_amount: 42.0, vignette_midpoint: 44.0, vignette_feather: 48.0, vignette_roundness: 0.0, center: [0.5, 0.5] },
            film: { enabled: true, filmic_curve: 68.0, crush_blacks: 38.0, fade_blacks: 0.0, halation_amount: 14.0, halation_threshold: 70.0, halation_radius: 20.0, grain_amount: 12.0, grain_size: 1.2, grain_color: 15.0, grain_seed: 0 }
        }
    ];

    // -------------------------------------------------------------------------
    // ES3-safe JSON serializer & strict recursive-descent parser (no eval)
    // -------------------------------------------------------------------------
    function roundNum(v, decimals) {
        var f = Math.pow(10, decimals);
        var n = Math.round(v * f) / f;
        return isFinite(n) ? n : 0;
    }

    function escapeJsonString(s) {
        var out = "\"";
        var str = String(s);
        for (var i = 0; i < str.length; i++) {
            var ch = str.charAt(i);
            if (ch === "\\") { out += "\\\\"; }
            else if (ch === "\"") { out += "\\\""; }
            else if (ch === "\n") { out += "\\n"; }
            else if (ch === "\r") { out += "\\r"; }
            else if (ch === "\t") { out += "\\t"; }
            else { out += ch; }
        }
        return out + "\"";
    }

    function jsonStringify(val) {
        if (val === null || val === undefined) { return "null"; }
        var t = typeof val;
        if (t === "boolean") { return val ? "true" : "false"; }
        if (t === "number") { return isFinite(val) ? String(roundNum(val, 4)) : "0"; }
        if (t === "string") { return escapeJsonString(val); }
        if (val instanceof Array) {
            var a = [];
            for (var i = 0; i < val.length; i++) {
                a.push(jsonStringify(val[i]));
            }
            return "[" + a.join(",") + "]";
        }
        var pairs = [];
        for (var k in val) {
            if (val.hasOwnProperty(k)) {
                pairs.push(escapeJsonString(k) + ":" + jsonStringify(val[k]));
            }
        }
        return "{" + pairs.join(",") + "}";
    }

    function jsonParse(text) {
        var s = String(text);
        var pos = 0;
        var len = s.length;

        function skipWs() {
            while (pos < len) {
                var c = s.charAt(pos);
                if (c === " " || c === "\t" || c === "\r" || c === "\n") { pos++; }
                else { break; }
            }
        }

        function parseValue() {
            skipWs();
            if (pos >= len) { throw new Error("Unexpected end of JSON"); }
            var c = s.charAt(pos);
            if (c === "{") { return parseObject(); }
            if (c === "[") { return parseArray(); }
            if (c === "\"") { return parseString(); }
            if (c === "t" && s.substr(pos, 4) === "true") { pos += 4; return true; }
            if (c === "f" && s.substr(pos, 5) === "false") { pos += 5; return false; }
            if (c === "n" && s.substr(pos, 4) === "null") { pos += 4; return null; }
            return parseNumber();
        }

        function parseObject() {
            var obj = {};
            pos++; // {
            skipWs();
            if (pos < len && s.charAt(pos) === "}") { pos++; return obj; }
            while (pos < len) {
                skipWs();
                var key = parseString();
                skipWs();
                if (s.charAt(pos) !== ":") { throw new Error("Expected ':' at " + pos); }
                pos++;
                obj[key] = parseValue();
                skipWs();
                var ch = s.charAt(pos);
                if (ch === ",") { pos++; continue; }
                if (ch === "}") { pos++; return obj; }
                throw new Error("Expected ',' or '}' at " + pos);
            }
            throw new Error("Unterminated object");
        }

        function parseArray() {
            var arr = [];
            pos++; // [
            skipWs();
            if (pos < len && s.charAt(pos) === "]") { pos++; return arr; }
            while (pos < len) {
                arr.push(parseValue());
                skipWs();
                var ch = s.charAt(pos);
                if (ch === ",") { pos++; continue; }
                if (ch === "]") { pos++; return arr; }
                throw new Error("Expected ',' or ']' at " + pos);
            }
            throw new Error("Unterminated array");
        }

        function parseString() {
            if (s.charAt(pos) !== "\"") { throw new Error("Expected '\"' at " + pos); }
            pos++;
            var out = "";
            while (pos < len) {
                var ch = s.charAt(pos++);
                if (ch === "\"") { return out; }
                if (ch === "\\") {
                    if (pos >= len) { throw new Error("Unterminated escape"); }
                    var esc = s.charAt(pos++);
                    if (esc === "\"" || esc === "\\" || esc === "/") { out += esc; }
                    else if (esc === "b") { out += "\b"; }
                    else if (esc === "f") { out += "\f"; }
                    else if (esc === "n") { out += "\n"; }
                    else if (esc === "r") { out += "\r"; }
                    else if (esc === "t") { out += "\t"; }
                    else if (esc === "u") {
                        var hex = s.substr(pos, 4);
                        pos += 4;
                        out += String.fromCharCode(parseInt(hex, 16));
                    } else {
                        throw new Error("Bad escape '\\" + esc + "'");
                    }
                } else {
                    out += ch;
                }
            }
            throw new Error("Unterminated string");
        }

        function parseNumber() {
            var start = pos;
            if (s.charAt(pos) === "-") { pos++; }
            while (pos < len && s.charAt(pos) >= "0" && s.charAt(pos) <= "9") { pos++; }
            if (pos < len && s.charAt(pos) === ".") {
                pos++;
                while (pos < len && s.charAt(pos) >= "0" && s.charAt(pos) <= "9") { pos++; }
            }
            if (pos < len && (s.charAt(pos) === "e" || s.charAt(pos) === "E")) {
                pos++;
                if (pos < len && (s.charAt(pos) === "+" || s.charAt(pos) === "-")) { pos++; }
                while (pos < len && s.charAt(pos) >= "0" && s.charAt(pos) <= "9") { pos++; }
            }
            var numStr = s.substring(start, pos);
            var n = parseFloat(numStr);
            if (!isFinite(n)) { throw new Error("Invalid number at " + start); }
            return n;
        }

        var result = parseValue();
        skipWs();
        if (pos !== len) { throw new Error("Trailing characters at " + pos); }
        return result;
    }

    function clamp(v, lo, hi) {
        if (!isFinite(v)) { return lo; }
        if (v < lo) { return lo; }
        if (v > hi) { return hi; }
        return v;
    }

    function presetIndexFromAny(val) {
        if (typeof val === "number" && isFinite(val)) {
            return Math.round(clamp(val, 0, PRESETS.length - 1));
        }
        if (typeof val === "string") {
            var k = val.toLowerCase().replace(/^\s+|\s+$/g, "");
            for (var i = 0; i < PRESET_SLUGS.length; i++) {
                if (PRESET_SLUGS[i] === k || String(i) === k) {
                    return i;
                }
            }
            if (k === "blockbuster" || k === "teal_orange" || k === "teal-orange") { return 1; }
            if (k === "cyberpunk" || k === "neon") { return 2; }
            if (k === "bleach" || k === "bleach-bypass") { return 3; }
            if (k === "warm" || k === "warm-film") { return 4; }
            if (k === "moody" || k === "moody-dark") { return 5; }
            if (k === "anime" || k === "anime-vibrant") { return 6; }
            if (k === "impact" || k === "high_contrast" || k === "high-contrast-impact") { return 7; }
        }
        return -1;
    }

    // -------------------------------------------------------------------------
    // State & UI binding helpers
    // -------------------------------------------------------------------------
    var state = {
        preset: 0,
        strength: 100.0,
        config: cloneConfig(PRESETS[0])
    };
    var bindings = [];
    var stageChecks = {};
    var syncing = false;

    function buildPayload() {
        var c = state.config;
        return {
            version: SCHEMA_VERSION,
            preset: state.preset,
            subject: {
                enabled: !!c.subject.enabled,
                exposure_ev: roundNum(c.subject.exposure_ev, 3),
                contrast: roundNum(c.subject.contrast, 2),
                temperature: roundNum(c.subject.temperature, 2),
                tint: roundNum(c.subject.tint, 2),
                saturation: roundNum(c.subject.saturation, 2),
                shadows: roundNum(c.subject.shadows, 2),
                highlights: roundNum(c.subject.highlights, 2)
            },
            color: {
                enabled: !!c.color.enabled,
                split_strength: roundNum(c.color.split_strength, 2),
                split_balance: roundNum(c.color.split_balance, 2),
                split_shadow_color: [
                    roundNum(c.color.split_shadow_color[0], 3),
                    roundNum(c.color.split_shadow_color[1], 3),
                    roundNum(c.color.split_shadow_color[2], 3)
                ],
                split_highlight_color: [
                    roundNum(c.color.split_highlight_color[0], 3),
                    roundNum(c.color.split_highlight_color[1], 3),
                    roundNum(c.color.split_highlight_color[2], 3)
                ],
                wheel_lift: [
                    roundNum(c.color.wheel_lift[0], 3),
                    roundNum(c.color.wheel_lift[1], 3),
                    roundNum(c.color.wheel_lift[2], 3)
                ],
                wheel_gamma: [
                    roundNum(c.color.wheel_gamma[0], 3),
                    roundNum(c.color.wheel_gamma[1], 3),
                    roundNum(c.color.wheel_gamma[2], 3)
                ],
                wheel_gain: [
                    roundNum(c.color.wheel_gain[0], 3),
                    roundNum(c.color.wheel_gain[1], 3),
                    roundNum(c.color.wheel_gain[2], 3)
                ],
                clarity: roundNum(c.color.clarity, 2),
                clarity_radius: roundNum(c.color.clarity_radius, 2)
            },
            lens: {
                enabled: !!c.lens.enabled,
                diffusion_amount: roundNum(c.lens.diffusion_amount, 2),
                diffusion_threshold: roundNum(c.lens.diffusion_threshold, 2),
                diffusion_radius: roundNum(c.lens.diffusion_radius, 2),
                ca_amount: roundNum(c.lens.ca_amount, 2),
                vignette_amount: roundNum(c.lens.vignette_amount, 2),
                vignette_midpoint: roundNum(c.lens.vignette_midpoint, 2),
                vignette_feather: roundNum(c.lens.vignette_feather, 2),
                vignette_roundness: roundNum(c.lens.vignette_roundness, 2),
                center: [
                    roundNum(c.lens.center[0], 3),
                    roundNum(c.lens.center[1], 3)
                ]
            },
            film: {
                enabled: !!c.film.enabled,
                filmic_curve: roundNum(c.film.filmic_curve, 2),
                crush_blacks: roundNum(c.film.crush_blacks, 2),
                fade_blacks: roundNum(c.film.fade_blacks, 2),
                halation_amount: roundNum(c.film.halation_amount, 2),
                halation_threshold: roundNum(c.film.halation_threshold, 2),
                halation_radius: roundNum(c.film.halation_radius, 2),
                grain_amount: roundNum(c.film.grain_amount, 2),
                grain_size: roundNum(c.film.grain_size, 2),
                grain_color: roundNum(c.film.grain_color, 2),
                grain_seed: Math.round(clamp(c.film.grain_seed, 0, 9999))
            }
        };
    }

    function mergeParsedObject(obj) {
        if (!obj || typeof obj !== "object") {
            throw new Error("Root JSON value must be an object");
        }
        var pIdx = presetIndexFromAny(obj.preset);
        if (pIdx >= 0) {
            state.preset = pIdx;
            state.config = cloneConfig(PRESETS[pIdx]);
        }
        if (typeof obj.strength === "number" && isFinite(obj.strength)) {
            state.strength = obj.strength <= 1.0 && obj.strength >= 0.0 && obj.strength_unit === "norm"
                ? obj.strength * 100.0
                : clamp(obj.strength, 0.0, 100.0);
        }

        function copyNum(src, keys, dst, key, lo, hi, isInt) {
            if (!src) { return; }
            for (var i = 0; i < keys.length; i++) {
                var v = src[keys[i]];
                if (typeof v === "number" && isFinite(v)) {
                    dst[key] = isInt ? Math.round(clamp(v, lo, hi)) : clamp(v, lo, hi);
                    return;
                }
            }
        }

        function copyRgb(src, key, dst) {
            if (!src || !(src[key] instanceof Array) || src[key].length < 3) { return; }
            var r = src[key][0], g = src[key][1], b = src[key][2];
            if (isFinite(r) && isFinite(g) && isFinite(b)) {
                dst[key] = [clamp(r, 0.0, 1.0), clamp(g, 0.0, 1.0), clamp(b, 0.0, 1.0)];
            }
        }

        if (obj.subject && typeof obj.subject === "object") {
            if (typeof obj.subject.enabled === "boolean") { state.config.subject.enabled = obj.subject.enabled; }
            copyNum(obj.subject, ["exposure_ev", "exposure"], state.config.subject, "exposure_ev", -5, 5, false);
            copyNum(obj.subject, ["contrast"], state.config.subject, "contrast", -100, 100, false);
            copyNum(obj.subject, ["temperature"], state.config.subject, "temperature", -100, 100, false);
            copyNum(obj.subject, ["tint"], state.config.subject, "tint", -100, 100, false);
            copyNum(obj.subject, ["saturation"], state.config.subject, "saturation", 0, 200, false);
            copyNum(obj.subject, ["shadows"], state.config.subject, "shadows", -100, 100, false);
            copyNum(obj.subject, ["highlights"], state.config.subject, "highlights", -100, 100, false);
        }

        if (obj.color && typeof obj.color === "object") {
            if (typeof obj.color.enabled === "boolean") { state.config.color.enabled = obj.color.enabled; }
            copyNum(obj.color, ["split_strength"], state.config.color, "split_strength", 0, 100, false);
            copyNum(obj.color, ["split_balance"], state.config.color, "split_balance", -100, 100, false);
            copyRgb(obj.color, "split_shadow_color", state.config.color);
            copyRgb(obj.color, "split_highlight_color", state.config.color);
            copyRgb(obj.color, "wheel_lift", state.config.color);
            copyRgb(obj.color, "wheel_gamma", state.config.color);
            copyRgb(obj.color, "wheel_gain", state.config.color);
            copyNum(obj.color, ["clarity"], state.config.color, "clarity", -100, 100, false);
            copyNum(obj.color, ["clarity_radius"], state.config.color, "clarity_radius", 2, 120, false);
        }

        if (obj.lens && typeof obj.lens === "object") {
            if (typeof obj.lens.enabled === "boolean") { state.config.lens.enabled = obj.lens.enabled; }
            copyNum(obj.lens, ["diffusion_amount", "diffusion"], state.config.lens, "diffusion_amount", 0, 100, false);
            copyNum(obj.lens, ["diffusion_threshold"], state.config.lens, "diffusion_threshold", 0, 100, false);
            copyNum(obj.lens, ["diffusion_radius"], state.config.lens, "diffusion_radius", 2, 160, false);
            copyNum(obj.lens, ["ca_amount", "ca"], state.config.lens, "ca_amount", -100, 100, false);
            copyNum(obj.lens, ["vignette_amount", "vignette"], state.config.lens, "vignette_amount", 0, 100, false);
            copyNum(obj.lens, ["vignette_midpoint"], state.config.lens, "vignette_midpoint", 0, 100, false);
            copyNum(obj.lens, ["vignette_feather"], state.config.lens, "vignette_feather", 0, 100, false);
            copyNum(obj.lens, ["vignette_roundness"], state.config.lens, "vignette_roundness", -100, 100, false);
            if (obj.lens.center instanceof Array && obj.lens.center.length >= 2) {
                var cx = obj.lens.center[0], cy = obj.lens.center[1];
                if (isFinite(cx) && isFinite(cy)) {
                    state.config.lens.center = [clamp(cx, -2, 3), clamp(cy, -2, 3)];
                }
            }
        }

        if (obj.film && typeof obj.film === "object") {
            if (typeof obj.film.enabled === "boolean") { state.config.film.enabled = obj.film.enabled; }
            copyNum(obj.film, ["filmic_curve", "filmic"], state.config.film, "filmic_curve", 0, 100, false);
            copyNum(obj.film, ["crush_blacks"], state.config.film, "crush_blacks", 0, 100, false);
            copyNum(obj.film, ["fade_blacks"], state.config.film, "fade_blacks", 0, 100, false);
            copyNum(obj.film, ["halation_amount", "halation"], state.config.film, "halation_amount", 0, 100, false);
            copyNum(obj.film, ["halation_threshold"], state.config.film, "halation_threshold", 0, 100, false);
            copyNum(obj.film, ["halation_radius"], state.config.film, "halation_radius", 2, 140, false);
            copyNum(obj.film, ["grain_amount", "grain"], state.config.film, "grain_amount", 0, 100, false);
            copyNum(obj.film, ["grain_size"], state.config.film, "grain_size", 0.5, 4.0, false);
            copyNum(obj.film, ["grain_color"], state.config.film, "grain_color", 0, 100, false);
            copyNum(obj.film, ["grain_seed"], state.config.film, "grain_seed", 0, 9999, true);
        }
    }

    // -------------------------------------------------------------------------
    // Build UI
    // -------------------------------------------------------------------------
    var ui = (thisObj instanceof Panel)
        ? thisObj
        : new Window("palette", "mos_looks Editor", undefined, { resizeable: true });

    ui.orientation = "column";
    ui.alignChildren = ["fill", "top"];
    ui.margins = 8;
    ui.spacing = 6;

    // Header: Preset selector + Strength
    var header = ui.add("panel", undefined, "Preset & Master");
    header.orientation = "column";
    header.alignChildren = ["fill", "top"];
    header.margins = 8;
    header.spacing = 4;

    var presetRow = header.add("group");
    presetRow.orientation = "row";
    presetRow.alignChildren = ["left", "center"];
    presetRow.add("statictext", undefined, "Preset:").preferredSize = [56, 20];
    var presetDrop = presetRow.add("dropdownlist", undefined, PRESET_LABELS);
    presetDrop.alignment = ["fill", "center"];
    presetDrop.selection = 0;

    var strRow = header.add("group");
    strRow.orientation = "row";
    strRow.alignChildren = ["left", "center"];
    strRow.add("statictext", undefined, "Strength:").preferredSize = [56, 20];
    var strSlider = strRow.add("slider", undefined, 100, 0, 100);
    strSlider.alignment = ["fill", "center"];
    var strBox = strRow.add("edittext", undefined, "100");
    strBox.preferredSize = [52, 22];

    function refreshJsonBox() {
        jsonBox.text = jsonStringify(buildPayload());
    }

    function addSliderRow(parent, label, getFn, setFn, minVal, maxVal, decimals) {
        var row = parent.add("group");
        row.orientation = "row";
        row.alignChildren = ["left", "center"];
        row.spacing = 6;

        var lbl = row.add("statictext", undefined, label);
        lbl.preferredSize = [110, 18];

        var sld = row.add("slider", undefined, getFn(), minVal, maxVal);
        sld.alignment = ["fill", "center"];
        sld.preferredSize = [130, 18];

        var edt = row.add("edittext", undefined, String(roundNum(getFn(), decimals)));
        edt.preferredSize = [52, 20];

        sld.onChanging = function () {
            if (syncing) { return; }
            var v = decimals === 0 ? Math.round(sld.value) : roundNum(sld.value, decimals);
            setFn(v);
            syncing = true;
            edt.text = String(v);
            syncing = false;
            refreshJsonBox();
        };
        sld.onChange = sld.onChanging;

        edt.onChange = function () {
            if (syncing) { return; }
            var parsed = parseFloat(edt.text);
            if (!isFinite(parsed)) {
                syncing = true;
                edt.text = String(roundNum(getFn(), decimals));
                syncing = false;
                return;
            }
            var v = clamp(parsed, minVal, maxVal);
            if (decimals === 0) { v = Math.round(v); }
            setFn(v);
            syncing = true;
            sld.value = v;
            edt.text = String(roundNum(v, decimals));
            syncing = false;
            refreshJsonBox();
        };

        bindings.push(function () {
            var v = clamp(getFn(), minVal, maxVal);
            sld.value = v;
            edt.text = String(roundNum(v, decimals));
        });
    }

    function addRgbRow(parent, label, getArrFn, setArrFn) {
        var row = parent.add("group");
        row.orientation = "row";
        row.alignChildren = ["left", "center"];
        row.spacing = 4;

        var lbl = row.add("statictext", undefined, label);
        lbl.preferredSize = [110, 18];

        var tags = ["R", "G", "B"];
        var boxes = [];
        for (var i = 0; i < 3; i++) {
            (function (idx) {
                row.add("statictext", undefined, tags[idx]).preferredSize = [11, 18];
                var b = row.add("edittext", undefined, String(roundNum(getArrFn()[idx], 3)));
                b.preferredSize = [48, 20];
                b.onChange = function () {
                    if (syncing) { return; }
                    var cur = cloneArr(getArrFn());
                    var parsed = parseFloat(b.text);
                    if (isFinite(parsed)) {
                        cur[idx] = clamp(parsed, 0.0, 1.0);
                        setArrFn(cur);
                        refreshJsonBox();
                    }
                    syncing = true;
                    b.text = String(roundNum(cur[idx], 3));
                    syncing = false;
                };
                boxes.push(b);
            })(i);
        }

        bindings.push(function () {
            var arr = getArrFn();
            for (var j = 0; j < 3; j++) {
                boxes[j].text = String(roundNum(arr[j], 3));
            }
        });
    }

    function addCenterRow(parent, label, getArrFn, setArrFn) {
        var row = parent.add("group");
        row.orientation = "row";
        row.alignChildren = ["left", "center"];
        row.spacing = 6;

        var lbl = row.add("statictext", undefined, label);
        lbl.preferredSize = [110, 18];

        row.add("statictext", undefined, "X").preferredSize = [12, 18];
        var bx = row.add("edittext", undefined, String(roundNum(getArrFn()[0], 3)));
        bx.preferredSize = [56, 20];

        row.add("statictext", undefined, "Y").preferredSize = [12, 18];
        var by = row.add("edittext", undefined, String(roundNum(getArrFn()[1], 3)));
        by.preferredSize = [56, 20];

        function commit() {
            if (syncing) { return; }
            var cur = cloneArr(getArrFn());
            var px = parseFloat(bx.text);
            var py = parseFloat(by.text);
            if (isFinite(px)) { cur[0] = clamp(px, -2.0, 3.0); }
            if (isFinite(py)) { cur[1] = clamp(py, -2.0, 3.0); }
            setArrFn(cur);
            syncing = true;
            bx.text = String(roundNum(cur[0], 3));
            by.text = String(roundNum(cur[1], 3));
            syncing = false;
            refreshJsonBox();
        }
        bx.onChange = commit;
        by.onChange = commit;

        bindings.push(function () {
            var arr = getArrFn();
            bx.text = String(roundNum(arr[0], 3));
            by.text = String(roundNum(arr[1], 3));
        });
    }

    // 4-Stage tabbed editor
    var tabs = ui.add("tabbedpanel");
    tabs.alignment = ["fill", "fill"];

    // Tab 1: Subject
    var tSubject = tabs.add("tab", undefined, "Subject");
    tSubject.orientation = "column";
    tSubject.alignChildren = ["fill", "top"];
    tSubject.margins = 8;
    tSubject.spacing = 4;
    stageChecks.subject = tSubject.add("checkbox", undefined, "Enable Subject Stage");
    stageChecks.subject.value = true;
    stageChecks.subject.onClick = function () { if (!syncing) { state.config.subject.enabled = !!stageChecks.subject.value; refreshJsonBox(); } };
    addSliderRow(tSubject, "Exposure (EV)", function () { return state.config.subject.exposure_ev; }, function (v) { state.config.subject.exposure_ev = v; }, -5, 5, 2);
    addSliderRow(tSubject, "Contrast", function () { return state.config.subject.contrast; }, function (v) { state.config.subject.contrast = v; }, -100, 100, 1);
    addSliderRow(tSubject, "Temperature", function () { return state.config.subject.temperature; }, function (v) { state.config.subject.temperature = v; }, -100, 100, 1);
    addSliderRow(tSubject, "Tint", function () { return state.config.subject.tint; }, function (v) { state.config.subject.tint = v; }, -100, 100, 1);
    addSliderRow(tSubject, "Saturation %", function () { return state.config.subject.saturation; }, function (v) { state.config.subject.saturation = v; }, 0, 200, 1);
    addSliderRow(tSubject, "Shadows", function () { return state.config.subject.shadows; }, function (v) { state.config.subject.shadows = v; }, -100, 100, 1);
    addSliderRow(tSubject, "Highlights", function () { return state.config.subject.highlights; }, function (v) { state.config.subject.highlights = v; }, -100, 100, 1);

    // Tab 2: Color
    var tColor = tabs.add("tab", undefined, "Color");
    tColor.orientation = "column";
    tColor.alignChildren = ["fill", "top"];
    tColor.margins = 8;
    tColor.spacing = 4;
    stageChecks.color = tColor.add("checkbox", undefined, "Enable Matte & Color Stage");
    stageChecks.color.value = true;
    stageChecks.color.onClick = function () { if (!syncing) { state.config.color.enabled = !!stageChecks.color.value; refreshJsonBox(); } };
    addSliderRow(tColor, "Split Strength %", function () { return state.config.color.split_strength; }, function (v) { state.config.color.split_strength = v; }, 0, 100, 1);
    addSliderRow(tColor, "Split Balance", function () { return state.config.color.split_balance; }, function (v) { state.config.color.split_balance = v; }, -100, 100, 1);
    addRgbRow(tColor, "Shadow Tint", function () { return state.config.color.split_shadow_color; }, function (v) { state.config.color.split_shadow_color = v; });
    addRgbRow(tColor, "Highlight Tint", function () { return state.config.color.split_highlight_color; }, function (v) { state.config.color.split_highlight_color = v; });
    addRgbRow(tColor, "Lift (Shadows)", function () { return state.config.color.wheel_lift; }, function (v) { state.config.color.wheel_lift = v; });
    addRgbRow(tColor, "Gamma (Mids)", function () { return state.config.color.wheel_gamma; }, function (v) { state.config.color.wheel_gamma = v; });
    addRgbRow(tColor, "Gain (Highs)", function () { return state.config.color.wheel_gain; }, function (v) { state.config.color.wheel_gain = v; });
    addSliderRow(tColor, "Clarity / Pop", function () { return state.config.color.clarity; }, function (v) { state.config.color.clarity = v; }, -100, 100, 1);
    addSliderRow(tColor, "Clarity Radius", function () { return state.config.color.clarity_radius; }, function (v) { state.config.color.clarity_radius = v; }, 2, 120, 1);

    // Tab 3: Lens
    var tLens = tabs.add("tab", undefined, "Lens");
    tLens.orientation = "column";
    tLens.alignChildren = ["fill", "top"];
    tLens.margins = 8;
    tLens.spacing = 4;
    stageChecks.lens = tLens.add("checkbox", undefined, "Enable Lens Stage");
    stageChecks.lens.value = true;
    stageChecks.lens.onClick = function () { if (!syncing) { state.config.lens.enabled = !!stageChecks.lens.value; refreshJsonBox(); } };
    addSliderRow(tLens, "Diffusion %", function () { return state.config.lens.diffusion_amount; }, function (v) { state.config.lens.diffusion_amount = v; }, 0, 100, 1);
    addSliderRow(tLens, "Diff Threshold %", function () { return state.config.lens.diffusion_threshold; }, function (v) { state.config.lens.diffusion_threshold = v; }, 0, 100, 1);
    addSliderRow(tLens, "Diff Radius px", function () { return state.config.lens.diffusion_radius; }, function (v) { state.config.lens.diffusion_radius = v; }, 2, 160, 1);
    addSliderRow(tLens, "Chromatic Aberr.", function () { return state.config.lens.ca_amount; }, function (v) { state.config.lens.ca_amount = v; }, -100, 100, 1);
    addSliderRow(tLens, "Vignette %", function () { return state.config.lens.vignette_amount; }, function (v) { state.config.lens.vignette_amount = v; }, 0, 100, 1);
    addSliderRow(tLens, "Vig Midpoint %", function () { return state.config.lens.vignette_midpoint; }, function (v) { state.config.lens.vignette_midpoint = v; }, 0, 100, 1);
    addSliderRow(tLens, "Vig Feather %", function () { return state.config.lens.vignette_feather; }, function (v) { state.config.lens.vignette_feather = v; }, 0, 100, 1);
    addSliderRow(tLens, "Vig Roundness", function () { return state.config.lens.vignette_roundness; }, function (v) { state.config.lens.vignette_roundness = v; }, -100, 100, 1);
    addCenterRow(tLens, "Lens Center", function () { return state.config.lens.center; }, function (v) { state.config.lens.center = v; });

    // Tab 4: Film
    var tFilm = tabs.add("tab", undefined, "Film");
    tFilm.orientation = "column";
    tFilm.alignChildren = ["fill", "top"];
    tFilm.margins = 8;
    tFilm.spacing = 4;
    stageChecks.film = tFilm.add("checkbox", undefined, "Enable Film Stage");
    stageChecks.film.value = true;
    stageChecks.film.onClick = function () { if (!syncing) { state.config.film.enabled = !!stageChecks.film.value; refreshJsonBox(); } };
    addSliderRow(tFilm, "Filmic Curve %", function () { return state.config.film.filmic_curve; }, function (v) { state.config.film.filmic_curve = v; }, 0, 100, 1);
    addSliderRow(tFilm, "Crush Blacks %", function () { return state.config.film.crush_blacks; }, function (v) { state.config.film.crush_blacks = v; }, 0, 100, 1);
    addSliderRow(tFilm, "Fade Blacks %", function () { return state.config.film.fade_blacks; }, function (v) { state.config.film.fade_blacks = v; }, 0, 100, 1);
    addSliderRow(tFilm, "Halation %", function () { return state.config.film.halation_amount; }, function (v) { state.config.film.halation_amount = v; }, 0, 100, 1);
    addSliderRow(tFilm, "Hal Threshold %", function () { return state.config.film.halation_threshold; }, function (v) { state.config.film.halation_threshold = v; }, 0, 100, 1);
    addSliderRow(tFilm, "Hal Radius px", function () { return state.config.film.halation_radius; }, function (v) { state.config.film.halation_radius = v; }, 2, 140, 1);
    addSliderRow(tFilm, "Film Grain %", function () { return state.config.film.grain_amount; }, function (v) { state.config.film.grain_amount = v; }, 0, 100, 1);
    addSliderRow(tFilm, "Grain Size", function () { return state.config.film.grain_size; }, function (v) { state.config.film.grain_size = v; }, 0.5, 4.0, 2);
    addSliderRow(tFilm, "Grain Color %", function () { return state.config.film.grain_color; }, function (v) { state.config.film.grain_color = v; }, 0, 100, 1);
    addSliderRow(tFilm, "Grain Seed", function () { return state.config.film.grain_seed; }, function (v) { state.config.film.grain_seed = v; }, 0, 9999, 0);

    tabs.selection = tSubject;

    // JSON Preset Exchange panel (supports file dialog + direct copy/paste fallback)
    var jsonPanel = ui.add("panel", undefined, "Preset JSON");
    jsonPanel.orientation = "column";
    jsonPanel.alignChildren = ["fill", "top"];
    jsonPanel.margins = 8;
    jsonPanel.spacing = 4;

    var jsonBox = jsonPanel.add("edittext", undefined, "", { multiline: false });
    jsonBox.alignment = ["fill", "center"];

    var jsonBtns = jsonPanel.add("group");
    jsonBtns.orientation = "row";
    jsonBtns.alignChildren = ["fill", "center"];
    var btnLoadFile = jsonBtns.add("button", undefined, "Load JSON...");
    var btnSaveFile = jsonBtns.add("button", undefined, "Save JSON...");
    var btnImportText = jsonBtns.add("button", undefined, "Import Text");
    var btnReset = jsonBtns.add("button", undefined, "Reset");

    // Layer Action bar
    var actionRow = ui.add("group");
    actionRow.orientation = "row";
    actionRow.alignChildren = ["fill", "center"];
    var btnReadLayer = actionRow.add("button", undefined, "Read Layer");
    var btnApply = actionRow.add("button", undefined, "Apply to Selected Layer");

    var statusText = ui.add("statictext", undefined, "Ready. Pick a preset or edit stages, then click Apply.");

    function setStatus(msg) {
        statusText.text = String(msg);
    }

    function syncUiFromState() {
        syncing = true;
        presetDrop.selection = clamp(state.preset, 0, PRESETS.length - 1);
        strSlider.value = clamp(state.strength, 0, 100);
        strBox.text = String(roundNum(state.strength, 1));
        stageChecks.subject.value = !!state.config.subject.enabled;
        stageChecks.color.value = !!state.config.color.enabled;
        stageChecks.lens.value = !!state.config.lens.enabled;
        stageChecks.film.value = !!state.config.film.enabled;
        for (var i = 0; i < bindings.length; i++) {
            bindings[i]();
        }
        syncing = false;
        refreshJsonBox();
    }

    // Header events
    presetDrop.onChange = function () {
        if (syncing || !presetDrop.selection) { return; }
        var idx = presetDrop.selection.index;
        if (idx >= 0 && idx < PRESETS.length) {
            state.preset = idx;
            state.config = cloneConfig(PRESETS[idx]);
            syncUiFromState();
            setStatus("Loaded preset: " + PRESET_LABELS[idx]);
        }
    };

    strSlider.onChanging = function () {
        if (syncing) { return; }
        state.strength = roundNum(strSlider.value, 1);
        syncing = true;
        strBox.text = String(state.strength);
        syncing = false;
    };
    strSlider.onChange = strSlider.onChanging;

    strBox.onChange = function () {
        if (syncing) { return; }
        var v = parseFloat(strBox.text);
        if (isFinite(v)) {
            state.strength = clamp(v, 0, 100);
        }
        syncing = true;
        strSlider.value = state.strength;
        strBox.text = String(roundNum(state.strength, 1));
        syncing = false;
    };

    // JSON Load / Save with graceful fallback when file access is disabled
    btnLoadFile.onClick = function () {
        try {
            if (typeof File === "undefined" || typeof File.openDialog !== "function") {
                setStatus("File dialog unavailable; paste JSON above and click Import Text.");
                return;
            }
            var f = File.openDialog("Load mos_looks Preset JSON", "*.json");
            if (!f) { return; }
            f.encoding = "UTF-8";
            if (!f.open("r")) {
                setStatus("Cannot read file (check Allow Scripts to Write Files). Use Import Text.");
                return;
            }
            var content = f.read();
            f.close();
            var parsed = jsonParse(content);
            mergeParsedObject(parsed);
            syncUiFromState();
            setStatus("Loaded JSON preset from " + f.name);
        } catch (err) {
            setStatus("File load blocked/failed: " + err + " (paste JSON & click Import Text)");
        }
    };

    btnSaveFile.onClick = function () {
        var payload = jsonStringify(buildPayload());
        jsonBox.text = payload;
        try {
            if (typeof File === "undefined" || typeof File.saveDialog !== "function") {
                setStatus("File dialog unavailable; JSON placed in text box above for copying.");
                return;
            }
            var f = File.saveDialog("Save mos_looks Preset JSON", "*.json");
            if (!f) { return; }
            f.encoding = "UTF-8";
            if (!f.open("w")) {
                setStatus("File write blocked (enable Allow Scripts to Write Files); copy from JSON box.");
                return;
            }
            f.write(payload);
            f.close();
            setStatus("Saved JSON preset to " + f.name);
        } catch (err) {
            setStatus("File save blocked/failed: " + err + " (copy from JSON box above)");
        }
    };

    btnImportText.onClick = function () {
        try {
            var parsed = jsonParse(jsonBox.text);
            mergeParsedObject(parsed);
            syncUiFromState();
            setStatus("Imported JSON from text box.");
        } catch (err) {
            setStatus("Invalid JSON: " + err);
        }
    };

    btnReset.onClick = function () {
        state.config = cloneConfig(PRESETS[state.preset]);
        state.strength = 100.0;
        syncUiFromState();
        setStatus("Reset stage values to " + PRESET_LABELS[state.preset]);
    };

    // Effect helpers
    function findEffectOnLayer(layer) {
        var parade = layer.property("ADBE Effect Parade");
        if (!parade) { return null; }
        for (var i = 1; i <= parade.numProperties; i++) {
            var fx = parade.property(i);
            if (fx && (fx.matchName === EFFECT_ID || fx.name === EFFECT_NAME)) {
                return fx;
            }
        }
        return null;
    }

    function findParam(fx, ids) {
        for (var i = 0; i < ids.length; i++) {
            var p = null;
            try { p = fx.property(ids[i]); } catch (e) { p = null; }
            if (p) { return p; }
        }
        return null;
    }

    function getSelectedLayerOrReport() {
        var comp = app.project ? app.project.activeItem : null;
        if (!(comp instanceof CompItem)) {
            setStatus("Open or select a composition first.");
            return null;
        }
        var layers = comp.selectedLayers;
        if (!layers || layers.length === 0) {
            setStatus("Select a layer in the active composition.");
            return null;
        }
        return layers;
    }

    btnReadLayer.onClick = function () {
        var layers = getSelectedLayerOrReport();
        if (!layers) { return; }
        var fx = findEffectOnLayer(layers[0]);
        if (!fx) {
            setStatus("Selected layer has no mos_looks effect applied.");
            return;
        }
        try {
            var pPreset = findParam(fx, ["preset", "Preset", "预设"]);
            if (pPreset && typeof pPreset.value === "number") {
                // EffectCraft/AE ExtendScript popups may return 1-based (1..8) or 0-based (0..7).
                var raw = Math.round(pPreset.value);
                var idx = raw > 0 ? raw - 1 : 0;
                if (idx >= 0 && idx < PRESETS.length) {
                    state.preset = idx;
                    state.config = cloneConfig(PRESETS[idx]);
                }
            }
            var pStr = findParam(fx, ["strength", "Look Strength %", "风格强度 %"]);
            if (pStr && typeof pStr.value === "number") {
                state.strength = clamp(pStr.value, 0, 100);
            }
            var pJson = findParam(fx, ["preset_json", "Preset JSON Override", "预设 JSON 覆盖"]);
            if (pJson && typeof pJson.value === "string" && pJson.value.replace(/^\s+|\s+$/g, "") !== "") {
                mergeParsedObject(jsonParse(pJson.value));
            }
            syncUiFromState();
            setStatus("Loaded settings from layer: " + layers[0].name);
        } catch (err) {
            setStatus("Failed reading layer effect: " + err);
        }
    };

    btnApply.onClick = function () {
        var layers = getSelectedLayerOrReport();
        if (!layers) { return; }
        var payload = jsonStringify(buildPayload());
        jsonBox.text = payload;

        app.beginUndoGroup("Apply mos_looks");
        var applied = 0;
        var lastErr = "";
        try {
            for (var i = 0; i < layers.length; i++) {
                var layer = layers[i];
                var fx = findEffectOnLayer(layer);
                if (!fx) {
                    var parade = layer.property("ADBE Effect Parade");
                    try {
                        fx = parade.addProperty(EFFECT_ID);
                    } catch (e1) {
                        fx = parade.addProperty(EFFECT_NAME);
                    }
                }
                if (!fx) {
                    lastErr = "Could not add " + EFFECT_ID + " (is helper running?)";
                    continue;
                }

                // Set preset popup (AE ExtendScript uses 1-based index; try 1-based first, fallback to 0-based).
                var pPreset = findParam(fx, ["preset", "Preset", "预设"]);
                if (pPreset) {
                    try {
                        pPreset.setValue(state.preset + 1);
                    } catch (ep) {
                        try { pPreset.setValue(state.preset); } catch (ep2) { lastErr = String(ep2); }
                    }
                }

                var pStr = findParam(fx, ["strength", "Look Strength %", "风格强度 %"]);
                if (pStr) {
                    try { pStr.setValue(roundNum(state.strength, 1)); } catch (es) { lastErr = String(es); }
                }

                var pJson = findParam(fx, ["preset_json", "Preset JSON Override", "预设 JSON 覆盖"]);
                if (pJson) {
                    try { pJson.setValue(payload); } catch (ej) { lastErr = String(ej); }
                }

                applied++;
            }
        } catch (err) {
            lastErr = String(err);
        } finally {
            app.endUndoGroup();
        }

        if (applied > 0 && lastErr === "") {
            setStatus("Applied mos_looks to " + applied + " layer(s).");
        } else if (applied > 0) {
            setStatus("Applied to " + applied + " layer(s) with warning: " + lastErr);
        } else {
            setStatus("Apply failed: " + lastErr);
        }
    };

    syncUiFromState();

    if (ui instanceof Window) {
        ui.center();
        ui.show();
    } else {
        ui.layout.layout(true);
    }
})(this);
