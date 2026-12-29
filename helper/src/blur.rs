// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 MOSSLS

//! Fast multithreaded separable box blur approximating a Gaussian kernel.
//!
//! Pure Rust module (zero serde_json / std::io / lang dependencies).
//! Uses planar downsampling + 2-pass separable box blur + bilinear upsampling
//! so wide Clarity, Diffusion haze, and Film Halation passes stay responsive at 1080p+.

use std::thread;

fn boxes_for_gauss(sigma: f32, n: usize) -> Vec<usize> {
    if sigma <= 0.0 || n == 0 {
        return vec![1; n.max(1)];
    }
    let w_ideal = (12.0 * sigma * sigma / n as f32 + 1.0).sqrt();
    let mut wl = w_ideal.floor() as i32;
    if wl % 2 == 0 {
        wl -= 1;
    }
    let wl = wl.max(1);
    let wu = wl + 2;
    let m_ideal = (12.0 * sigma * sigma
        - (n as f32) * (wl * wl) as f32
        - 4.0 * (n as f32) * wl as f32
        - 3.0 * (n as f32))
        / (-4.0 * wl as f32 - 4.0);
    let m = m_ideal.round().max(0.0) as usize;
    (0..n)
        .map(|i| if i < m { wl as usize } else { wu as usize })
        .collect()
}

#[inline]
fn clamp_i(i: i64, n: usize) -> usize {
    if i < 0 {
        0
    } else if i as usize >= n {
        n - 1
    } else {
        i as usize
    }
}

fn row_box(s: &[f32], d: &mut [f32], w: usize, r: usize) {
    if w == 0 {
        return;
    }
    if r == 0 {
        d[..w].copy_from_slice(&s[..w]);
        return;
    }
    let k = 1.0 / (2 * r + 1) as f32;
    let mut sum = 0.0f32;
    for i in -(r as i64)..=(r as i64) {
        sum += s[clamp_i(i, w)];
    }
    let mut x = 0usize;
    let left_end = r.min(w);
    while x < left_end {
        d[x] = sum * k;
        sum += s[(x + 1 + r).min(w - 1)] - s[0];
        x += 1;
    }
    let interior_end = (w - 1).saturating_sub(r);
    while x < interior_end {
        d[x] = sum * k;
        sum += s[x + 1 + r] - s[x - r];
        x += 1;
    }
    while x < w {
        d[x] = sum * k;
        sum += s[w - 1] - s[(x.saturating_sub(r)).min(w - 1)];
        x += 1;
    }
}

fn threads_for(h: usize) -> usize {
    let n = thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);
    n.min(h.max(1)).max(1)
}

fn box_rows(src: &[f32], dst: &mut [f32], w: usize, h: usize, r: usize) {
    if w == 0 || h == 0 {
        return;
    }
    if r == 0 {
        dst[..w * h].copy_from_slice(&src[..w * h]);
        return;
    }
    let threads = if w * h <= 45_000 { 1 } else { threads_for(h) };
    if threads <= 1 || h < 96 {
        for y in 0..h {
            row_box(
                &src[y * w..(y + 1) * w],
                &mut dst[y * w..(y + 1) * w],
                w,
                r,
            );
        }
        return;
    }
    let chunk = h.div_ceil(threads);
    thread::scope(|scope| {
        for (ci, out) in dst.chunks_mut(chunk * w).enumerate() {
            let start = ci * chunk;
            scope.spawn(move || {
                for (yi, row) in out.chunks_mut(w).enumerate() {
                    let y = start + yi;
                    row_box(&src[y * w..(y + 1) * w], row, w, r);
                }
            });
        }
    });
}

fn transpose(src: &[f32], dst: &mut [f32], w: usize, h: usize) {
    const BLOCK: usize = 32;
    let mut y0 = 0;
    while y0 < h {
        let y1 = (y0 + BLOCK).min(h);
        let mut x0 = 0;
        while x0 < w {
            let x1 = (x0 + BLOCK).min(w);
            for y in y0..y1 {
                let row = &src[y * w..y * w + w];
                for x in x0..x1 {
                    dst[x * h + y] = row[x];
                }
            }
            x0 = x1;
        }
        y0 = y1;
    }
}

pub fn blur_plane(src: &[f32], w: usize, h: usize, sigma: f32, passes: usize) -> Vec<f32> {
    let n = w * h;
    if n == 0 || sigma <= 0.05 || passes == 0 {
        return src.to_vec();
    }
    let widths = boxes_for_gauss(sigma, passes);
    let mut a = src.to_vec();
    let mut b = vec![0.0f32; n];

    for &width in &widths {
        let r = width.saturating_sub(1) / 2;
        box_rows(&a, &mut b, w, h, r);
        std::mem::swap(&mut a, &mut b);
    }

    transpose(&a, &mut b, w, h);
    std::mem::swap(&mut a, &mut b);

    for &width in &widths {
        let r = width.saturating_sub(1) / 2;
        box_rows(&a, &mut b, h, w, r);
        std::mem::swap(&mut a, &mut b);
    }

    transpose(&a, &mut b, h, w);
    b
}

pub fn downsample_plane(src: &[f32], w: usize, h: usize, k: usize) -> (Vec<f32>, usize, usize) {
    if k <= 1 || w <= 2 || h <= 2 {
        return (src.to_vec(), w, h);
    }
    let dw = (w / k).max(1);
    let dh = (h / k).max(1);
    let mut dst = vec![0.0f32; dw * dh];
    let threads = if w * h <= 45_000 { 1 } else { threads_for(dh) };
    if threads <= 1 {
        for dy in 0..dh {
            let sy0 = (dy * k).min(h - 1);
            let sy1 = (sy0 + k).min(h);
            let yc = (sy1 - sy0).max(1);
            for dx in 0..dw {
                let sx0 = (dx * k).min(w - 1);
                let sx1 = (sx0 + k).min(w);
                let xc = (sx1 - sx0).max(1);
                let mut sum = 0.0f32;
                for sy in sy0..sy1 {
                    let base = sy * w;
                    for sx in sx0..sx1 {
                        sum += src[base + sx];
                    }
                }
                dst[dy * dw + dx] = sum / (xc * yc) as f32;
            }
        }
        return (dst, dw, dh);
    }
    let chunk = dh.div_ceil(threads);
    thread::scope(|scope| {
        for (ci, out_rows) in dst.chunks_mut(chunk * dw).enumerate() {
            let start = ci * chunk;
            scope.spawn(move || {
                let rows = out_rows.len() / dw;
                for ri in 0..rows {
                    let dy = start + ri;
                    let sy0 = (dy * k).min(h - 1);
                    let sy1 = (sy0 + k).min(h);
                    let yc = (sy1 - sy0).max(1);
                    for dx in 0..dw {
                        let sx0 = (dx * k).min(w - 1);
                        let sx1 = (sx0 + k).min(w);
                        let xc = (sx1 - sx0).max(1);
                        let mut sum = 0.0f32;
                        for sy in sy0..sy1 {
                            let base = sy * w;
                            for sx in sx0..sx1 {
                                sum += src[base + sx];
                            }
                        }
                        out_rows[ri * dw + dx] = sum / (xc * yc) as f32;
                    }
                }
            });
        }
    });
    (dst, dw, dh)
}

pub fn blur_plane_downsampled(
    src: &[f32],
    w: usize,
    h: usize,
    sigma: f32,
    passes: usize,
) -> Vec<f32> {
    if w == 0 || h == 0 || sigma <= 0.1 {
        return src.to_vec();
    }
    let k = if sigma >= 18.0 {
        ((sigma / 2.2) as usize).clamp(4, 12).min(w).min(h)
    } else {
        ((sigma / 2.2) as usize).clamp(1, 8).min(w).min(h)
    };
    if k <= 1 {
        return blur_plane(src, w, h, sigma, passes);
    }
    let (ds, dw, dh) = downsample_plane(src, w, h, k);
    let blurred = blur_plane(&ds, dw, dh, sigma / k as f32, passes);
    upsample_plane(&blurred, dw, dh, w, h)
}

pub fn upsample_plane(src: &[f32], sw: usize, sh: usize, dw: usize, dh: usize) -> Vec<f32> {
    if sw == dw && sh == dh {
        return src.to_vec();
    }
    let mut dst = vec![0.0f32; dw * dh];
    if sw == 0 || sh == 0 || dw == 0 || dh == 0 {
        return dst;
    }
    let xs: Vec<(usize, usize, f32)> = (0..dw)
        .map(|x| {
            let fx = ((x as f32 + 0.5) * (sw as f32 / dw as f32) - 0.5).max(0.0);
            let ix0 = (fx.floor() as usize).min(sw - 1);
            (ix0, (ix0 + 1).min(sw - 1), fx - ix0 as f32)
        })
        .collect();
    let dy_scale = sh as f32 / dh as f32;
    let threads = if dw * dh <= 45_000 { 1 } else { threads_for(dh) };
    if threads <= 1 {
        for y in 0..dh {
            let fy = ((y as f32 + 0.5) * dy_scale - 0.5).max(0.0);
            let iy0 = (fy.floor() as usize).min(sh - 1);
            let iy1 = (iy0 + 1).min(sh - 1);
            let wy = fy - iy0 as f32;
            let wy0 = 1.0 - wy;
            let r0 = iy0 * sw;
            let r1 = iy1 * sw;
            let dst_row = &mut dst[y * dw..(y + 1) * dw];
            for x in 0..dw {
                let (ix0, ix1, wx) = xs[x];
                let wx0 = 1.0 - wx;
                let v0 = src[r0 + ix0] * wx0 + src[r0 + ix1] * wx;
                let v1 = src[r1 + ix0] * wx0 + src[r1 + ix1] * wx;
                dst_row[x] = v0 * wy0 + v1 * wy;
            }
        }
        return dst;
    }
    let chunk = dh.div_ceil(threads);
    thread::scope(|scope| {
        for (ci, out_rows) in dst.chunks_mut(chunk * dw).enumerate() {
            let start = ci * chunk;
            let xs = &xs;
            scope.spawn(move || {
                let rows = out_rows.len() / dw;
                for ri in 0..rows {
                    let y = start + ri;
                    let fy = ((y as f32 + 0.5) * dy_scale - 0.5).max(0.0);
                    let iy0 = (fy.floor() as usize).min(sh - 1);
                    let iy1 = (iy0 + 1).min(sh - 1);
                    let wy = fy - iy0 as f32;
                    let wy0 = 1.0 - wy;
                    let r0 = iy0 * sw;
                    let r1 = iy1 * sw;
                    let dst_row = &mut out_rows[ri * dw..(ri + 1) * dw];
                    for x in 0..dw {
                        let (ix0, ix1, wx) = xs[x];
                        let wx0 = 1.0 - wx;
                        let v0 = src[r0 + ix0] * wx0 + src[r0 + ix1] * wx;
                        let v1 = src[r1 + ix0] * wx0 + src[r1 + ix1] * wx;
                        dst_row[x] = v0 * wy0 + v1 * wy;
                    }
                }
            });
        }
    });
    dst
}

/// Dual-layer optical bloom returning planar RGB `(br, bg, bb)` at full resolution.
/// Each layer is downsampled aggressively and blurred in parallel across R/G/B.
pub fn bloom_planar_rgb(
    r: &[f32],
    g: &[f32],
    b: &[f32],
    w: usize,
    h: usize,
    radius: f32,
) -> (Vec<f32>, Vec<f32>, Vec<f32>) {
    let n = w * h;
    if n == 0 || radius <= 0.1 {
        return (vec![0.0; n], vec![0.0; n], vec![0.0; n]);
    }
    let sigma_core = (radius * 0.22).max(0.6);
    let sigma_wide = (radius * 0.60).max(1.2);

    let k_core = ((sigma_core / 2.2) as usize).clamp(1, 6).min(w).min(h);
    let k_wide = ((sigma_wide / 2.4) as usize).clamp(2, 10).min(w).min(h);

    let (cr, cg, cb) = if n <= 45_000 {
        (
            blur_single_k(r, w, h, sigma_core, k_core),
            blur_single_k(g, w, h, sigma_core, k_core),
            blur_single_k(b, w, h, sigma_core, k_core),
        )
    } else {
        blur_rgb_down(r, g, b, w, h, sigma_core, k_core)
    };
    let (wr, wg, wb) = if n <= 45_000 {
        (
            blur_single_k(r, w, h, sigma_wide, k_wide),
            blur_single_k(g, w, h, sigma_wide, k_wide),
            blur_single_k(b, w, h, sigma_wide, k_wide),
        )
    } else {
        blur_rgb_down(r, g, b, w, h, sigma_wide, k_wide)
    };

    let mut out_r = vec![0.0f32; n];
    let mut out_g = vec![0.0f32; n];
    let mut out_b = vec![0.0f32; n];
    for i in 0..n {
        out_r[i] = cr[i] * 0.42 + wr[i] * 0.58;
        out_g[i] = cg[i] * 0.42 + wg[i] * 0.58;
        out_b[i] = cb[i] * 0.42 + wb[i] * 0.58;
    }
    (out_r, out_g, out_b)
}

fn blur_rgb_down(
    r: &[f32],
    g: &[f32],
    b: &[f32],
    w: usize,
    h: usize,
    sigma: f32,
    k: usize,
) -> (Vec<f32>, Vec<f32>, Vec<f32>) {
    thread::scope(|scope| {
        let hr = scope.spawn(|| blur_single_k(r, w, h, sigma, k));
        let hg = scope.spawn(|| blur_single_k(g, w, h, sigma, k));
        let hb = scope.spawn(|| blur_single_k(b, w, h, sigma, k));
        (
            hr.join().unwrap_or_default(),
            hg.join().unwrap_or_default(),
            hb.join().unwrap_or_default(),
        )
    })
}

fn blur_single_k(src: &[f32], w: usize, h: usize, sigma: f32, k: usize) -> Vec<f32> {
    if k <= 1 {
        return blur_plane(src, w, h, sigma, 2);
    }
    let (ds, dw, dh) = downsample_plane(src, w, h, k);
    let bl = blur_plane(&ds, dw, dh, sigma / k as f32, 2);
    upsample_plane(&bl, dw, dh, w, h)
}

/// Fast 3-pass horizontal-only box blur approximating an anamorphic lens streak.
pub fn blur_horizontal_plane(src: &[f32], w: usize, h: usize, radius: usize) -> Vec<f32> {
    if w == 0 || h == 0 || radius == 0 {
        return src.to_vec();
    }
    let r = radius.min(w.saturating_sub(1));
    let mut a = src.to_vec();
    let mut b = vec![0.0f32; w * h];
    let passes = [r, (r * 3 / 4).max(1), (r / 2).max(1)];
    for &pr in &passes {
        if w * h <= 45_000 {
            for y in 0..h {
                let off = y * w;
                row_box(&a[off..off + w], &mut b[off..off + w], w, pr);
            }
        } else {
            let threads = threads_for(h);
            let chunk = h.div_ceil(threads);
            let a_ref = &a;
            thread::scope(|scope| {
                for (ci, dst_chunk) in b.chunks_mut(chunk * w).enumerate() {
                    let y0 = ci * chunk;
                    let rows = dst_chunk.len() / w;
                    scope.spawn(move || {
                        for ry in 0..rows {
                            let off = (y0 + ry) * w;
                            row_box(&a_ref[off..off + w], &mut dst_chunk[ry * w..(ry + 1) * w], w, pr);
                        }
                    });
                }
            });
        }
        std::mem::swap(&mut a, &mut b);
    }
    a
}
