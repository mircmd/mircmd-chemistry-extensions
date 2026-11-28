//! A small software rasterizer for egui's output: textured, vertex-colored triangles with clip
//! rectangles, drawn into the host's RGB32 frame. Colors are premultiplied sRGBA (egui's convention)
//! and blended in gamma space, like most egui renderers do.

use std::collections::HashMap;

use egui::epaint::textures::TexturesDelta;
use egui::epaint::{ClippedPrimitive, ImageData, Primitive, TextureId, Vertex};

/// A texture in the plugin's memory: premultiplied RGBA8.
pub struct Texture {
    w: usize,
    h: usize,
    px: Vec<[u8; 4]>,
}

impl Texture {
    /// Bilinear sample at normalized uv, premultiplied RGBA in 0..255.
    #[inline]
    fn sample(&self, u: f32, v: f32) -> [f32; 4] {
        let x = (u * self.w as f32 - 0.5).clamp(0.0, (self.w - 1) as f32);
        let y = (v * self.h as f32 - 0.5).clamp(0.0, (self.h - 1) as f32);
        let (x0, y0) = (x as usize, y as usize);
        let (x1, y1) = ((x0 + 1).min(self.w - 1), (y0 + 1).min(self.h - 1));
        let (fx, fy) = (x - x0 as f32, y - y0 as f32);
        let (a, b) = (self.px[y0 * self.w + x0], self.px[y0 * self.w + x1]);
        let (c, d) = (self.px[y1 * self.w + x0], self.px[y1 * self.w + x1]);
        let mut out = [0.0; 4];
        for i in 0..4 {
            let top = a[i] as f32 + (b[i] as f32 - a[i] as f32) * fx;
            let bottom = c[i] as f32 + (d[i] as f32 - c[i] as f32) * fx;
            out[i] = top + (bottom - top) * fy;
        }
        out
    }
}

/// Applies the texture uploads of a frame (the font atlas grows and changes over time).
pub fn set_textures(textures: &mut HashMap<TextureId, Texture>, delta: &TexturesDelta) {
    for (id, updates) in &delta.set {
        for update in updates {
            let ImageData::Color(image) = &update.image;
            let [w, h] = image.size;
            let pixels = image.pixels.iter().map(|c| c.to_array());
            match update.pos {
                None => {
                    textures.insert(*id, Texture { w, h, px: pixels.collect() });
                }
                Some([x0, y0]) => {
                    let Some(t) = textures.get_mut(id) else { continue };
                    for (i, p) in pixels.enumerate() {
                        let (x, y) = (x0 + i % w, y0 + i / w);
                        if x < t.w && y < t.h {
                            t.px[y * t.w + x] = p;
                        }
                    }
                }
            }
        }
    }
}

pub fn free_textures(textures: &mut HashMap<TextureId, Texture>, delta: &TexturesDelta) {
    for id in &delta.free {
        textures.remove(id);
    }
}

/// Pixel bounds [x0, x1) x [y0, y1).
#[derive(Clone, Copy)]
struct Clip {
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
}

pub fn paint(out: &mut [u32], w: usize, h: usize, dpr: f32, primitives: &[ClippedPrimitive], textures: &HashMap<TextureId, Texture>) {
    out.fill(0xFF1B1B1B);
    for p in primitives {
        let Primitive::Mesh(mesh) = &p.primitive else { continue };
        let Some(tex) = textures.get(&mesh.texture_id) else { continue };
        let r = p.clip_rect;
        let clip = Clip {
            x0: ((r.min.x * dpr).round() as i32).clamp(0, w as i32),
            y0: ((r.min.y * dpr).round() as i32).clamp(0, h as i32),
            x1: ((r.max.x * dpr).round() as i32).clamp(0, w as i32),
            y1: ((r.max.y * dpr).round() as i32).clamp(0, h as i32),
        };
        if clip.x0 >= clip.x1 || clip.y0 >= clip.y1 {
            continue;
        }
        for t in mesh.indices.as_chunks::<3>().0 {
            let v = |i: u32| &mesh.vertices[i as usize];
            triangle(out, w, clip, dpr, [v(t[0]), v(t[1]), v(t[2])], tex);
        }
    }
}

#[inline]
fn blend(dst: u32, s: [f32; 4]) -> u32 {
    let k = 1.0 - s[3] * (1.0 / 255.0);
    let ch = |shift: u32, src: f32| ((src + ((dst >> shift) & 0xFF) as f32 * k) as u32).min(255) << shift;
    0xFF000000 | ch(16, s[0]) | ch(8, s[1]) | ch(0, s[2])
}

#[inline]
fn modulate(t: [f32; 4], c: [f32; 4]) -> [f32; 4] {
    [t[0] * c[0] / 255.0, t[1] * c[1] / 255.0, t[2] * c[2] / 255.0, t[3] * c[3] / 255.0]
}

/// Scanline rasterization: each row's covered span comes straight from the three edge equations,
/// pixels count when their center is inside (left edges inclusive, right edges exclusive, so
/// triangles that share an edge don't blend twice). Attributes are interpolated linearly.
fn triangle(out: &mut [u32], w: usize, clip: Clip, dpr: f32, v: [&Vertex; 3], tex: &Texture) {
    let p = v.map(|v| (v.pos.x * dpr, v.pos.y * dpr));
    let area = (p[1].0 - p[0].0) * (p[2].1 - p[0].1) - (p[2].0 - p[0].0) * (p[1].1 - p[0].1);
    if area.abs() < 1e-6 {
        return;
    }
    let s = area.signum();
    let ymin = (p[0].1.min(p[1].1).min(p[2].1).floor() as i32).max(clip.y0);
    let ymax = (p[0].1.max(p[1].1).max(p[2].1).ceil() as i32).min(clip.y1);
    if ymin >= ymax {
        return;
    }

    let colors = v.map(|v| v.color.to_array().map(|c| c as f32));
    let flat_color = v[0].color == v[1].color && v[1].color == v[2].color;
    let flat_uv = v[0].uv == v[1].uv && v[1].uv == v[2].uv;
    // plane gradients of an attribute over the triangle
    let inv = 1.0 / area;
    let grad = |f: [f32; 3]| {
        let dx = ((f[1] - f[0]) * (p[2].1 - p[0].1) - (f[2] - f[0]) * (p[1].1 - p[0].1)) * inv;
        let dy = ((f[2] - f[0]) * (p[1].0 - p[0].0) - (f[1] - f[0]) * (p[2].0 - p[0].0)) * inv;
        (f[0], dx, dy)
    };
    let solid = (flat_color && flat_uv).then(|| modulate(tex.sample(v[0].uv.x, v[0].uv.y), colors[0]));
    if solid.is_some_and(|c| c[3] <= 0.0 && c[0] <= 0.0 && c[1] <= 0.0 && c[2] <= 0.0) {
        return; // fully transparent
    }
    let gc: [(f32, f32, f32); 4] = std::array::from_fn(|i| grad([colors[0][i], colors[1][i], colors[2][i]]));
    let gu = grad([v[0].uv.x, v[1].uv.x, v[2].uv.x]);
    let gv = grad([v[0].uv.y, v[1].uv.y, v[2].uv.y]);

    for y in ymin..ymax {
        let cy = y as f32 + 0.5;
        let (mut lo, mut hi) = (f32::MIN, f32::MAX);
        for (a, b) in [(p[0], p[1]), (p[1], p[2]), (p[2], p[0])] {
            let ax = -s * (b.1 - a.1);
            let k = s * (b.0 - a.0) * (cy - a.1);
            if ax > 0.0 {
                lo = lo.max(a.0 - k / ax);
            } else if ax < 0.0 {
                hi = hi.min(a.0 - k / ax);
            } else if k < 0.0 {
                lo = f32::MAX;
            }
        }
        let x0 = ((lo - 0.5).ceil().max(clip.x0 as f32)) as i32;
        let x1 = ((hi - 0.5).ceil().min(clip.x1 as f32)) as i32;
        if x0 >= x1 {
            continue;
        }
        let row = &mut out[y as usize * w + x0 as usize..y as usize * w + x1 as usize];
        if let Some(c) = solid {
            if c[3] >= 255.0 {
                let px = 0xFF000000 | (c[0] as u32) << 16 | (c[1] as u32) << 8 | c[2] as u32;
                row.fill(px);
            } else {
                row.iter_mut().for_each(|d| *d = blend(*d, c));
            }
            continue;
        }
        let (dx, dy) = (x0 as f32 + 0.5 - p[0].0, cy - p[0].1);
        let at = |g: (f32, f32, f32)| g.0 + g.1 * dx + g.2 * dy;
        let (mut c, mut u, mut vv) = (gc.map(at), at(gu), at(gv));
        for d in row.iter_mut() {
            let t = if flat_uv { tex.sample(v[0].uv.x, v[0].uv.y) } else { tex.sample(u, vv) };
            let src = modulate(t, c);
            if src[3] > 0.0 || src[0] > 0.0 || src[1] > 0.0 || src[2] > 0.0 {
                *d = blend(*d, src);
            }
            for i in 0..4 {
                c[i] += gc[i].1;
            }
            u += gu.1;
            vv += gv.1;
        }
    }
}
