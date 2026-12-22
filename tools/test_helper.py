#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
# Copyright (C) 2026 MOSSLS
"""Automated protocol, numerical, visual-sample, and effectcraft-cli E2E test for mos_looks."""

import json
import math
import os
import struct
import subprocess
import sys
import tempfile
import zlib
from pathlib import Path

MAGIC = "@ec-helper "
REPO_ROOT = Path(__file__).resolve().parent.parent
OUT_DIR = REPO_ROOT / "tests" / "out"
CLI_BIN = Path("/run/media/koggua/43B58C294509EAD9/ruanjian/EffectCraft/effectcraft-cli")
EFFECT_ID = "mos.looks"
EXPECTED_FLAT_LEN = 58
EXPECTED_PRESET_COUNT = 8


def write_png(path: Path, rgba_f32: list[float], w: int, h: int) -> None:
    """Write premultiplied RGBA f32 buffer as 8-bit straight RGBA PNG using stdlib only."""
    raw = bytearray()
    for y in range(h):
        raw.append(0)  # filter type 0 (None)
        base = y * w * 4
        for x in range(w):
            i = base + x * 4
            r, g, b, a = rgba_f32[i], rgba_f32[i + 1], rgba_f32[i + 2], rgba_f32[i + 3]
            a_c = max(0.0, min(1.0, a if math.isfinite(a) else 0.0))
            if a_c > 1e-6:
                r /= a_c
                g /= a_c
                b /= a_c
            else:
                r = g = b = 0.0
            for v in (r, g, b, a_c):
                vc = max(0.0, min(1.0, v if math.isfinite(v) else 0.0))
                raw.append(int(round(vc * 255.0)))

    def chunk(tag: bytes, data: bytes) -> bytes:
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)

    ihdr = struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0)
    png = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr) + chunk(b"IDAT", zlib.compress(bytes(raw), 6)) + chunk(b"IEND", b"")
    path.write_bytes(png)


def make_test_image(w: int, h: int) -> list[float]:
    """Synthetic grading chart: color gradients, bright lamp, dark corner, stripes, alpha band."""
    buf = [0.0] * (w * h * 4)
    for y in range(h):
        v = y / max(1, h - 1)
        for x in range(w):
            u = x / max(1, w - 1)
            i = (y * w + x) * 4

            # Transparent cutout in top-left corner.
            if x < 10 and y < 10:
                continue

            # Semi-transparent strip near top-right.
            a = 0.5 if (x >= w - 18 and y < 16) else 1.0

            # Smooth cinematic backdrop (warm skin-ish to cool shadow).
            r = 0.10 + 0.68 * u + 0.08 * math.sin(v * math.pi)
            g = 0.12 + 0.42 * v + 0.14 * (1.0 - u)
            b = 0.18 + 0.62 * (1.0 - u) * (1.0 - 0.35 * v)

            # High-contrast vertical stripes along left edge for CA / Clarity visibility.
            if w // 12 <= x < w // 5 and h // 3 <= y < (2 * h) // 3:
                stripe = 0.85 if ((x % 6) < 3) else 0.12
                r = g = b = stripe

            # Bright highlight patch for diffusion / halation testing.
            dx = (x - w * 0.68) / (w * 0.09)
            dy = (y - h * 0.34) / (h * 0.12)
            if dx * dx + dy * dy < 1.0:
                r, g, b = 1.15, 1.08, 0.96

            # Dark shadow bar along bottom for crush/fade blacks.
            if y > int(h * 0.82):
                s = 0.03 + 0.22 * u
                r, g, b = s, s * 1.04, s * 1.12

            buf[i] = max(0.0, r) * a
            buf[i + 1] = max(0.0, g) * a
            buf[i + 2] = max(0.0, b) * a
            buf[i + 3] = a
    return buf


def default_flat(manifest: dict, w: int, h: int) -> tuple[list[float], dict[str, int]]:
    flat: list[float] = []
    idx_map: dict[str, int] = {}
    for p in manifest["params"]:
        pid = p["id"]
        ptype = p["type"]
        if ptype in ("text", "hidden"):
            continue
        idx_map[pid] = len(flat)
        if ptype in ("slider", "angle", "popup"):
            flat.append(float(p["default"]))
        elif ptype == "checkbox":
            flat.append(1.0 if p["default"] else 0.0)
        elif ptype == "point":
            flat.append(float(p["default"][0]) * w)
            flat.append(float(p["default"][1]) * h)
        elif ptype == "color":
            flat.extend(float(c) for c in p["default"])
        else:
            raise AssertionError(f"Unsupported param type {ptype} on {pid}")
    return flat, idx_map


class HelperClient:
    def __init__(self, binary: Path, lang: str, frames_path: Path):
        env = os.environ.copy()
        env["MOS_LANG"] = lang
        env.pop("MOS_NAMES_LANG", None)
        env.pop("MOS_PARAMS_LANG", None)
        self.frames_path = frames_path
        self.proc = subprocess.Popen(
            [str(binary), "--effectcraft-helper"],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
            env=env,
        )

    def send(self, obj: dict) -> None:
        assert self.proc.stdin is not None
        self.proc.stdin.write(json.dumps(obj) + "\n")
        self.proc.stdin.flush()

    def recv(self) -> dict:
        assert self.proc.stdout is not None
        while True:
            line = self.proc.stdout.readline()
            if not line:
                err = self.proc.stderr.read() if self.proc.stderr else ""
                raise RuntimeError(f"Helper closed stdout unexpectedly. stderr={err!r}")
            if line.startswith(MAGIC):
                return json.loads(line[len(MAGIC):])

    def hello(self) -> dict:
        self.send({"op": "hello", "version": 1, "frames": str(self.frames_path)})
        reply = self.recv()
        assert reply["op"] == "hello", reply
        assert reply["version"] == 1, reply
        assert reply["loads"] == [], reply
        return reply

    def describe(self) -> dict:
        self.send({"op": "describe"})
        reply = self.recv()
        assert reply["op"] == "effects", reply
        assert reply["errors"] == [], reply
        assert len(reply["effects"]) == 1, reply
        entry = reply["effects"][0]
        assert entry["padding"] is False, f"Expected padding=false, got {entry['padding']}"
        return entry["manifest"]

    def ping(self) -> None:
        self.send({"op": "ping"})
        reply = self.recv()
        assert reply["op"] == "pong", reply

    def render(self, src: list[float], w: int, h: int, flat: list[float], texts: list[str], time: float = 0.0, scale: float = 1.0) -> list[float]:
        raw = struct.pack(f"<{len(src)}f", *src)
        with open(self.frames_path, "r+b") as f:
            f.seek(0)
            f.write(raw)
            f.flush()
        self.send({
            "op": "render",
            "effect": EFFECT_ID,
            "instance": 1,
            "time": time,
            "frame": {"offset": 0, "width": w, "height": h, "origin": [0.0, 0.0], "scale": scale},
            "layer_size": [w / scale, h / scale],
            "flat": flat,
            "texts": texts,
            "frame_rate": 24.0,
            "frame_range": [0.0, 10.0],
        })
        reply = self.recv()
        assert reply["op"] == "done", f"Render failed: {reply}"
        with open(self.frames_path, "rb") as f:
            data = f.read(len(raw))
        return list(struct.unpack(f"<{len(src)}f", data))

    def close(self) -> None:
        try:
            self.send({"op": "shutdown"})
        except OSError:
            pass
        rc = self.proc.wait(timeout=5)
        assert rc == 0, f"Helper exited with code {rc}"


def validate_manifest(m: dict, expected_lang: str) -> None:
    assert m["api"] == 2, m
    assert m["id"] == EFFECT_ID, m
    assert m["name"] == "mos_looks", m
    if expected_lang == "zh":
        assert m["category"] == "MOS 调色", m["category"]
    else:
        assert m["category"] == "MOS Color", m["category"]
    assert isinstance(m.get("description"), str) and len(m["description"]) > 10

    ids = set()
    flat_slots = 0
    text_slots = 0
    for p in m["params"]:
        pid = p["id"]
        assert pid not in ids, f"duplicate param {pid}"
        ids.add(pid)
        ptype = p["type"]
        if ptype == "slider":
            assert p["min"] <= p["default"] <= p["max"], p
            if "sliderMin" in p and "sliderMax" in p:
                assert p["sliderMin"] <= p["sliderMax"], p
            flat_slots += 1
        elif ptype == "popup":
            opts = p["options"]
            assert isinstance(p["default"], int) and 0 <= p["default"] < len(opts), p
            if pid == "preset":
                assert len(opts) == EXPECTED_PRESET_COUNT, opts
            flat_slots += 1
        elif ptype in ("angle", "checkbox", "layer"):
            flat_slots += 1
        elif ptype == "point":
            flat_slots += 2
        elif ptype == "color":
            flat_slots += 4
        elif ptype in ("text", "hidden"):
            text_slots += 1
        else:
            raise AssertionError(f"Unknown param type {ptype}")
    assert flat_slots == EXPECTED_FLAT_LEN, f"flat_slots={flat_slots} != {EXPECTED_FLAT_LEN}"
    assert text_slots == 1, f"text_slots={text_slots}"
    assert "preset_json" in ids


def mean_abs_diff(a: list[float], b: list[float]) -> float:
    return sum(abs(x - y) for x, y in zip(a, b)) / max(1, len(a))


def max_abs_diff(a: list[float], b: list[float]) -> float:
    return max(abs(x - y) for x, y in zip(a, b))


def assert_finite(buf: list[float], label: str) -> None:
    for i, v in enumerate(buf):
        if not math.isfinite(v):
            raise AssertionError(f"{label}: non-finite value {v} at index {i}")


def build_contact_sheet(images: list[list[float]], w: int, h: int, cols: int, rows: int) -> tuple[list[float], int, int]:
    cw, ch = w * cols, h * rows
    sheet = [0.0] * (cw * ch * 4)
    for idx, img in enumerate(images):
        gx = idx % cols
        gy = idx // cols
        for y in range(h):
            src_row = y * w * 4
            dst_row = ((gy * h + y) * cw + gx * w) * 4
            sheet[dst_row:dst_row + w * 4] = img[src_row:src_row + w * 4]
    return sheet, cw, ch


def run_cli_e2e(binary: Path) -> None:
    assert CLI_BIN.is_file(), f"effectcraft-cli not found at {CLI_BIN}"
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    # renderQueue.add with format=png appends _00000 to the filename stem.
    out_stem = OUT_DIR / "e2e_cli.png"
    expected_png = OUT_DIR / "e2e_cli_00000.png"
    for candidate in (out_stem, expected_png):
        if candidate.exists():
            candidate.unlink()

    env = os.environ.copy()
    env["EFFECTCRAFT_HELPERS"] = "1"
    env["EFFECTCRAFT_HELPER_PATH"] = str(binary.resolve())
    env["MOS_LANG"] = "en"

    commands = [
        {"command": "comp.new", "params": {"name": "LooksE2E", "width": 320, "height": 180, "frameRate": 24, "duration": 1.0, "background": [0.1, 0.14, 0.2]}},
        {"command": "layer.newSolid", "params": {"name": "Base", "color": [0.45, 0.52, 0.62], "width": 320, "height": 180}},
        {"command": "effect.apply", "params": {"effect": EFFECT_ID}},
        {"command": "renderQueue.add", "params": {"comp": "LooksE2E", "format": "png", "output": str(out_stem), "timeSpan": "custom", "start": 0.0, "duration": 0.04}},
        {"command": "renderQueue.render", "params": {"wait": True}},
    ]
    res = subprocess.run(
        [str(CLI_BIN), "run", "--commands", "-"],
        input="\n".join(json.dumps(c) for c in commands) + "\n",
        text=True,
        capture_output=True,
        env=env,
        timeout=60,
    )
    if res.returncode != 0:
        raise RuntimeError(f"effectcraft-cli E2E failed (rc={res.returncode}):\nSTDOUT:\n{res.stdout}\nSTDERR:\n{res.stderr}")

    png_path = expected_png if expected_png.is_file() else out_stem
    assert png_path.is_file(), f"E2E PNG missing. stdout={res.stdout} stderr={res.stderr}"
    data = png_path.read_bytes()
    assert len(data) > 200 and data[:8] == b"\x89PNG\r\n\x1a\n", f"Invalid PNG output at {png_path} ({len(data)} bytes)"
    print(f"  [PASS] effectcraft-cli E2E render -> {png_path.name} ({len(data)} bytes)")


def main() -> None:
    if len(sys.argv) != 2:
        print(f"Usage: {sys.argv[0]} <path-to-effectcraft-helper-mos-looks>", file=sys.stderr)
        sys.exit(2)
    binary = Path(sys.argv[1]).resolve()
    assert binary.is_file(), f"Binary not found: {binary}"
    OUT_DIR.mkdir(parents=True, exist_ok=True)

    w, h = 192, 128
    raw_src = make_test_image(w, h)
    src = list(struct.unpack(f"<{len(raw_src)}f", struct.pack(f"<{len(raw_src)}f", *raw_src)))
    write_png(OUT_DIR / "source.png", src, w, h)

    with tempfile.NamedTemporaryFile(prefix="mos_looks_frames_", suffix=".bin", delete=False) as tf:
        frames_path = Path(tf.name)
        tf.write(b"\x00" * (w * h * 4 * 4))

    try:
        # 1. Describe in zh and en
        manifests = {}
        for lang in ("zh", "en"):
            c = HelperClient(binary, lang, frames_path)
            try:
                hello = c.hello()
                assert hello["name"] == "mos_looks"
                m = c.describe()
                validate_manifest(m, lang)
                c.ping()
                manifests[lang] = m
            finally:
                c.close()

        # Verify zh and en popup option lengths match for every popup param
        for pz, pe in zip(manifests["zh"]["params"], manifests["en"]["params"]):
            assert pz["id"] == pe["id"] and pz["type"] == pe["type"]
            if pz["type"] == "popup":
                assert len(pz["options"]) == len(pe["options"])
        print("  [PASS] hello + describe + ping (MOS_LANG=zh & en, padding=false, 43 params, 58 flat + 1 text)")

        # 2. Functional & numerical render checks
        m = manifests["en"]
        base_flat, idx = default_flat(m, w, h)
        preset_slugs = [
            "custom", "blockbuster_teal_orange", "cyberpunk_neon", "bleach_bypass",
            "warm_film", "moody_dark", "anime_vibrant", "high_contrast_impact",
        ]

        c = HelperClient(binary, "en", frames_path)
        try:
            c.hello()
            c.describe()

            # 2a. mix=0 identity (even with Cyberpunk + preset_json)
            flat_mix0 = list(base_flat)
            flat_mix0[idx["preset"]] = 2.0
            flat_mix0[idx["mix"]] = 0.0
            override_json = json.dumps({"subject": {"exposure_ev": 1.2}, "film": {"grain_amount": 60}})
            out_mix0 = c.render(src, w, h, flat_mix0, [override_json], time=0.5)
            assert out_mix0 == src, "mix=0 must be bit-exact identity"

            # 2b. strength=0 identity
            flat_str0 = list(base_flat)
            flat_str0[idx["preset"]] = 7.0
            flat_str0[idx["strength"]] = 0.0
            out_str0 = c.render(src, w, h, flat_str0, [""], time=0.5)
            assert out_str0 == src, "strength=0 must be bit-exact identity"
            print("  [PASS] mix=0 and strength=0 bit-exact identity")

            # 2c. All 8 presets
            preset_imgs = []
            for p_idx in range(EXPECTED_PRESET_COUNT):
                fl = list(base_flat)
                fl[idx["preset"]] = float(p_idx)
                out = c.render(src, w, h, fl, [""], time=1.25)
                assert_finite(out, f"preset {p_idx}")
                # Transparent corner stays zero.
                assert out[0:4] == [0.0, 0.0, 0.0, 0.0], f"preset {p_idx} dirtied transparent corner"
                # Semi-transparent pixel alpha preserved.
                semi_i = (4 * w + (w - 4)) * 4 + 3
                assert abs(out[semi_i] - 0.5) < 1e-6, f"preset {p_idx} changed semi-transparent alpha: {out[semi_i]}"
                if p_idx == 0:
                    assert out == src, "preset 0 (Custom neutral) must match source"
                else:
                    d = mean_abs_diff(out, src)
                    assert d > 0.015, f"preset {p_idx} barely changed source: {d}"
                write_png(OUT_DIR / f"preset_{p_idx}_{preset_slugs[p_idx]}.png", out, w, h)
                preset_imgs.append(out)

            # Pairwise distinctness
            for i in range(len(preset_imgs)):
                for j in range(i + 1, len(preset_imgs)):
                    d = mean_abs_diff(preset_imgs[i], preset_imgs[j])
                    assert d > 0.01, f"presets {i} and {j} too similar: {d}"

            sheet, cw, ch = build_contact_sheet(preset_imgs, w, h, 4, 2)
            write_png(OUT_DIR / "contact_sheet.png", sheet, cw, ch)
            print("  [PASS] all 8 presets finite, alpha-safe, distinct, saved PNGs + contact_sheet.png")

            # 2d. preset_json valid override + invalid fallback
            fl_cyber = list(base_flat)
            fl_cyber[idx["preset"]] = 2.0
            out_bad_json = c.render(src, w, h, fl_cyber, ["{not valid json"], time=1.25)
            out_arr_json = c.render(src, w, h, fl_cyber, ["[1,2,3]"], time=1.25)
            assert out_bad_json == preset_imgs[2], "invalid preset_json must fall back cleanly to preset"
            assert out_arr_json == preset_imgs[2], "non-object preset_json must fall back cleanly to preset"

            custom_json = json.dumps({
                "version": 1,
                "preset": "warm_film",
                "subject": {"exposure_ev": 0.45, "saturation": 135.0},
                "color": {"split_strength": 60.0, "split_shadow_color": [0.05, 0.35, 0.55]},
                "lens": {"vignette_amount": 55.0, "center": [0.35, 0.45]},
                "film": {"halation_amount": 48.0, "grain_amount": 25.0, "grain_seed": 42},
            })
            out_override = c.render(src, w, h, list(base_flat), [custom_json], time=0.75)
            assert_finite(out_override, "preset_json override")
            assert mean_abs_diff(out_override, preset_imgs[4]) > 0.02, "preset_json override must modify base preset"
            write_png(OUT_DIR / "preset_json_override.png", out_override, w, h)
            print("  [PASS] preset_json valid override & invalid/non-object fallback")

            # 2e. time-driven deterministic film grain
            fl_grain = list(base_flat)
            fl_grain[idx["grain_amount"]] = 50.0
            fl_grain[idx["grain_size"]] = 1.25
            g_t1a = c.render(src, w, h, fl_grain, [""], time=0.25)
            g_t1b = c.render(src, w, h, fl_grain, [""], time=0.25)
            g_t2 = c.render(src, w, h, fl_grain, [""], time=1.75)
            assert_finite(g_t1a, "grain t1")
            assert_finite(g_t2, "grain t2")
            assert g_t1a == g_t1b, "film grain must be deterministic for same time"
            assert max_abs_diff(g_t1a, g_t2) > 0.01, "film grain must vary with time"
            print("  [PASS] deterministic time-varying film grain")

            # 2f. HDR + alpha preservation check
            hdr_px = [1.5, 1.2, 0.9, 1.0, 0.25, 0.25, 0.25, 0.5, 0.0, 0.0, 0.0, 0.0, 0.5, 0.4, 0.3, 1.0]
            fl_ev = list(base_flat)
            fl_ev[idx["exposure"]] = 1.0
            hdr_out = c.render(hdr_px, 2, 2, fl_ev, [""], time=0.0)
            assert_finite(hdr_out, "hdr")
            assert hdr_out[0] > 1.8, f"HDR highlight clipped: {hdr_out[0]}"
            assert abs(hdr_out[7] - 0.5) < 1e-6 and hdr_out[4] > 0.30, f"premul broken: {hdr_out[4:8]}"
            assert hdr_out[8:12] == [0.0, 0.0, 0.0, 0.0]
            print("  [PASS] HDR super-white & premultiplied alpha preservation")
        finally:
            c.close()

        # 3. Real effectcraft-cli E2E test
        run_cli_e2e(binary)
    finally:
        frames_path.unlink(missing_ok=True)

    print("ALL mos_looks TESTS PASSED")


if __name__ == "__main__":
    main()
