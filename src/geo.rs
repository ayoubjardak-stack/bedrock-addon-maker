//! Bedrock geometry in 3D: reads a `.geo.json` into textured faces placed the way the game
//! places them, and draws them with a small software renderer (depth buffer, lighting,
//! the real texture). Used by the 3D Preview tab and for the model template pictures.
//!
//! In the file, +x is the model's left, +y is up and -z is the front. The game turns a cube or a
//! bone by `Rz(-z) * Ry(y) * Rx(-x)` (degrees) about its pivot, and a bone turns everything
//! under it with it. Cube origins are in model space, not relative to their bone.

use crate::art::{Pixels, Rgba};
use serde_json::Value;
use std::collections::HashMap;

pub type V3 = [f32; 3];

#[derive(Clone, Debug)]
pub struct Face {
    /// Corners in the order top-left, top-right, bottom-right, bottom-left of the texture area.
    pub pts: [V3; 4],
    /// Texture coordinates of the corners, in texels.
    pub uv: [[f32; 2]; 4],
    /// Which way the face looks, after turning.
    pub normal: V3,
}

#[derive(Clone, Debug, Default)]
pub struct Model {
    pub faces: Vec<Face>,
    pub tex_w: f32,
    pub tex_h: f32,
    pub bones: Vec<String>,
}

#[derive(Clone, Copy)]
struct Affine {
    m: [[f32; 3]; 3],
    t: V3,
}

impl Affine {
    const ID: Affine = Affine { m: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], t: [0.0; 3] };

    fn apply(&self, p: V3) -> V3 {
        let v = mul(&self.m, p);
        [v[0] + self.t[0], v[1] + self.t[1], v[2] + self.t[2]]
    }

    /// self after other: first `other`, then `self`.
    fn then(&self, other: &Affine) -> Affine {
        let m = matmul(&self.m, &other.m);
        let t = self.apply(other.t);
        Affine { m, t }
    }

    /// A turn by Bedrock rotation degrees about a pivot.
    fn turn(rot: V3, pivot: V3) -> Affine {
        if rot == [0.0; 3] {
            return Affine::ID;
        }
        let r = |d: f32| d.to_radians();
        let m = matmul(&matmul(&rz(r(-rot[2])), &ry(r(rot[1]))), &rx(r(-rot[0])));
        let mp = mul(&m, pivot);
        Affine { m, t: [pivot[0] - mp[0], pivot[1] - mp[1], pivot[2] - mp[2]] }
    }
}

fn rx(a: f32) -> [[f32; 3]; 3] {
    let (s, c) = a.sin_cos();
    [[1.0, 0.0, 0.0], [0.0, c, -s], [0.0, s, c]]
}
fn ry(a: f32) -> [[f32; 3]; 3] {
    let (s, c) = a.sin_cos();
    [[c, 0.0, s], [0.0, 1.0, 0.0], [-s, 0.0, c]]
}
fn rz(a: f32) -> [[f32; 3]; 3] {
    let (s, c) = a.sin_cos();
    [[c, -s, 0.0], [s, c, 0.0], [0.0, 0.0, 1.0]]
}
fn mul(m: &[[f32; 3]; 3], v: V3) -> V3 {
    [m[0][0] * v[0] + m[0][1] * v[1] + m[0][2] * v[2], m[1][0] * v[0] + m[1][1] * v[1] + m[1][2] * v[2], m[2][0] * v[0] + m[2][1] * v[1] + m[2][2] * v[2]]
}
fn matmul(a: &[[f32; 3]; 3], b: &[[f32; 3]; 3]) -> [[f32; 3]; 3] {
    let mut o = [[0.0; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            o[i][j] = a[i][0] * b[0][j] + a[i][1] * b[1][j] + a[i][2] * b[2][j];
        }
    }
    o
}

fn v3(v: &Value) -> Option<V3> {
    let a = v.as_array()?;
    if a.len() < 3 {
        return None;
    }
    Some([a[0].as_f64()? as f32, a[1].as_f64()? as f32, a[2].as_f64()? as f32])
}
fn v2(v: &Value) -> Option<[f32; 2]> {
    let a = v.as_array()?;
    if a.len() < 2 {
        return None;
    }
    Some([a[0].as_f64()? as f32, a[1].as_f64()? as f32])
}

/// A change to one bone for an animation frame: an added turn (degrees) and a size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub rot: V3,
    pub scale: V3,
}

impl Default for Pose {
    fn default() -> Self {
        Self { rot: [0.0; 3], scale: [1.0; 3] }
    }
}

/// The first geometry in a Bedrock model file (format 1.12 and later, or the old 1.8 style).
pub fn parse(data: &Value) -> Result<Model, String> {
    parse_posed(data, &|_| None)
}

/// Like `parse`, with bones moved as in one frame of an animation.
pub fn parse_posed(data: &Value, pose: &dyn Fn(&str) -> Option<Pose>) -> Result<Model, String> {
    let (geo, old) = if let Some(list) = data["minecraft:geometry"].as_array() {
        (list.first().ok_or("The file has no geometry in it.")?.clone(), false)
    } else if let Some((_, g)) = data.as_object().and_then(|o| o.iter().find(|(k, _)| k.starts_with("geometry."))) {
        (g.clone(), true)
    } else {
        return Err("No Bedrock geometry was found in this file.".into());
    };
    let (tw, th) = if old {
        (geo["texturewidth"].as_f64().unwrap_or(64.0), geo["textureheight"].as_f64().unwrap_or(64.0))
    } else {
        (geo["description"]["texture_width"].as_f64().unwrap_or(64.0), geo["description"]["texture_height"].as_f64().unwrap_or(64.0))
    };
    let bones = geo["bones"].as_array().cloned().unwrap_or_default();
    let by_name: HashMap<String, &Value> = bones.iter().filter_map(|b| Some((b["name"].as_str()?.to_lowercase(), b))).collect();

    // Each bone's own turn, then its parents' turns.
    fn chain(name: &str, by_name: &HashMap<String, &Value>, pose: &dyn Fn(&str) -> Option<Pose>, depth: usize) -> Affine {
        let Some(b) = by_name.get(&name.to_lowercase()) else { return Affine::ID };
        let p = pose(b["name"].as_str().unwrap_or(name)).unwrap_or_default();
        let base = v3(&b["rotation"]).unwrap_or([0.0; 3]);
        let pivot = v3(&b["pivot"]).unwrap_or([0.0; 3]);
        let turn = Affine::turn([base[0] + p.rot[0], base[1] + p.rot[1], base[2] + p.rot[2]], pivot);
        let s = p.scale;
        let size = Affine {
            m: [[s[0], 0.0, 0.0], [0.0, s[1], 0.0], [0.0, 0.0, s[2]]],
            t: [pivot[0] * (1.0 - s[0]), pivot[1] * (1.0 - s[1]), pivot[2] * (1.0 - s[2])],
        };
        let own = turn.then(&size);
        match b["parent"].as_str() {
            Some(p) if depth < 64 && !p.eq_ignore_ascii_case(name) => chain(p, by_name, pose, depth + 1).then(&own),
            _ => own,
        }
    }

    let mut model = Model { faces: vec![], tex_w: tw as f32, tex_h: th as f32, bones: vec![] };
    for b in &bones {
        let name = b["name"].as_str().unwrap_or("bone");
        model.bones.push(name.to_string());
        let bone_t = chain(name, &by_name, pose, 0);
        let bone_mirror = b["mirror"].as_bool().unwrap_or(false);
        for c in b["cubes"].as_array().into_iter().flatten() {
            let (Some(origin), Some(size)) = (v3(&c["origin"]), v3(&c["size"])) else { continue };
            let inflate = c["inflate"].as_f64().unwrap_or_else(|| b["inflate"].as_f64().unwrap_or(0.0)) as f32;
            let mirror = c["mirror"].as_bool().unwrap_or(bone_mirror);
            let center = [origin[0] + size[0] / 2.0, origin[1] + size[1] / 2.0, origin[2] + size[2] / 2.0];
            let cube_t = Affine::turn(v3(&c["rotation"]).unwrap_or([0.0; 3]), v3(&c["pivot"]).unwrap_or(center));
            let t = bone_t.then(&cube_t);
            for f in cube_faces(origin, size, inflate, &c["uv"], mirror) {
                let pts = f.pts.map(|p| t.apply(p));
                let normal = mul(&t.m, f.normal);
                model.faces.push(Face { pts, uv: f.uv, normal });
            }
        }
    }
    Ok(model)
}

/// The six faces of a cube, with box or per-face texture coordinates.
fn cube_faces(o: V3, s: V3, inflate: f32, uv: &Value, mirror: bool) -> Vec<Face> {
    let (x0, y0, z0) = (o[0] - inflate, o[1] - inflate, o[2] - inflate);
    let (x1, y1, z1) = (o[0] + s[0] + inflate, o[1] + s[1] + inflate, o[2] + s[2] + inflate);
    let (w, h, d) = (s[0], s[1], s[2]);
    // name, corners (TL, TR, BR, BL), outward normal, box-uv rectangle (u, v, width, height)
    let box_uv = v2(uv);
    let faces: [(&str, [V3; 4], V3, [f32; 4]); 6] = [
        ("north", [[x0, y1, z0], [x1, y1, z0], [x1, y0, z0], [x0, y0, z0]], [0.0, 0.0, -1.0], [d, d, w, h]),
        ("east", [[x0, y1, z1], [x0, y1, z0], [x0, y0, z0], [x0, y0, z1]], [-1.0, 0.0, 0.0], [0.0, d, d, h]),
        ("west", [[x1, y1, z0], [x1, y1, z1], [x1, y0, z1], [x1, y0, z0]], [1.0, 0.0, 0.0], [d + w, d, d, h]),
        ("south", [[x1, y1, z1], [x0, y1, z1], [x0, y0, z1], [x1, y0, z1]], [0.0, 0.0, 1.0], [2.0 * d + w, d, w, h]),
        ("up", [[x0, y1, z1], [x1, y1, z1], [x1, y1, z0], [x0, y1, z0]], [0.0, 1.0, 0.0], [d, 0.0, w, d]),
        ("down", [[x0, y0, z1], [x1, y0, z1], [x1, y0, z0], [x0, y0, z0]], [0.0, -1.0, 0.0], [d + w, 0.0, w, d]),
    ];
    let mut out = vec![];
    for (name, pts, normal, r) in faces {
        let rect = if let Some([u, v]) = box_uv {
            Some([u + r[0], v + r[1], r[2], r[3]])
        } else if let Some(f) = uv.get(name) {
            match (v2(&f["uv"]), v2(&f["uv_size"])) {
                (Some([u, v]), Some([su, sv])) => Some([u, v, su, sv]),
                _ => None,
            }
        } else {
            None
        };
        // A face with no texture area isn't drawn, as in the game.
        let Some([u, v, su, sv]) = rect else { continue };
        let (ua, ub) = if mirror { (u + su, u) } else { (u, u + su) };
        out.push(Face { pts, uv: [[ua, v], [ub, v], [ub, v + sv], [ua, v + sv]], normal });
    }
    out
}

// ------------------------------------------------------------------ drawing

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    /// Turn around the up axis, in radians. 0 looks at the model's front-left side.
    pub yaw: f32,
    /// Tilt, in radians. Positive looks down on the model.
    pub pitch: f32,
    /// 1.0 fits the model in the picture.
    pub zoom: f32,
}

impl Default for View {
    fn default() -> Self {
        Self { yaw: 0.65, pitch: 0.42, zoom: 1.0 }
    }
}

pub struct Options {
    /// Each output pixel is the average of ss × ss samples.
    pub ss: usize,
    /// A checkered floor under the model.
    pub floor: bool,
    pub background: Rgba,
    /// Fit the model's outline to the picture instead of a ball around it, for small pictures.
    pub tight: bool,
}

/// Turns a model point into screen space: x right, y down, z toward the viewer.
struct Camera {
    m: [[f32; 3]; 3],
    center: V3,
    scale: f32,
    cx: f32,
    cy: f32,
}

impl Camera {
    fn to_screen(&self, p: V3) -> V3 {
        // Flip x so the file's left-handed space becomes a right-handed one.
        let q = [-(p[0] - self.center[0]), p[1] - self.center[1], p[2] - self.center[2]];
        let r = mul(&self.m, q);
        [self.cx + r[0] * self.scale, self.cy - r[1] * self.scale, r[2]]
    }
    fn dir(&self, n: V3) -> V3 {
        mul(&self.m, [-n[0], n[1], n[2]])
    }
}

fn bounds(model: &Model) -> (V3, f32, f32) {
    let mut lo = [f32::INFINITY; 3];
    let mut hi = [f32::NEG_INFINITY; 3];
    for f in &model.faces {
        for p in f.pts {
            for i in 0..3 {
                lo[i] = lo[i].min(p[i]);
                hi[i] = hi[i].max(p[i]);
            }
        }
    }
    if !lo[0].is_finite() {
        return ([0.0, 8.0, 0.0], 8.0, 0.0);
    }
    let c = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, (lo[2] + hi[2]) / 2.0];
    let r = ((hi[0] - lo[0]).powi(2) + (hi[1] - lo[1]).powi(2) + (hi[2] - lo[2]).powi(2)).sqrt() / 2.0;
    (c, r.max(1.0), lo[1])
}

fn edge(a: [f32; 2], b: [f32; 2], p: [f32; 2]) -> f32 {
    (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
}

struct Target {
    w: usize,
    h: usize,
    color: Vec<[f32; 4]>,
    depth: Vec<f32>,
}

impl Target {
    /// Fills a triangle. `shade` gives the colour at texture point (u, v), or None for a hole.
    fn tri(&mut self, p: [V3; 3], uv: [[f32; 2]; 3], shade: &dyn Fn(f32, f32) -> Option<[f32; 4]>) {
        let a = [p[0][0], p[0][1]];
        let b = [p[1][0], p[1][1]];
        let c = [p[2][0], p[2][1]];
        let area = edge(a, b, c);
        if area.abs() < 1e-6 {
            return;
        }
        let minx = a[0].min(b[0]).min(c[0]).floor().max(0.0) as usize;
        let maxx = (a[0].max(b[0]).max(c[0]).ceil() as isize).min(self.w as isize - 1);
        let miny = a[1].min(b[1]).min(c[1]).floor().max(0.0) as usize;
        let maxy = (a[1].max(b[1]).max(c[1]).ceil() as isize).min(self.h as isize - 1);
        if maxx < 0 || maxy < 0 {
            return;
        }
        for y in miny..=maxy as usize {
            for x in minx..=maxx as usize {
                let q = [x as f32 + 0.5, y as f32 + 0.5];
                let w0 = edge(b, c, q) / area;
                let w1 = edge(c, a, q) / area;
                let w2 = edge(a, b, q) / area;
                // A small overlap closes the cracks between neighbouring faces.
                if w0 < -1e-4 || w1 < -1e-4 || w2 < -1e-4 {
                    continue;
                }
                let z = w0 * p[0][2] + w1 * p[1][2] + w2 * p[2][2];
                let i = y * self.w + x;
                if z <= self.depth[i] {
                    continue;
                }
                let u = w0 * uv[0][0] + w1 * uv[1][0] + w2 * uv[2][0];
                let v = w0 * uv[0][1] + w1 * uv[1][1] + w2 * uv[2][1];
                if let Some(col) = shade(u, v) {
                    self.depth[i] = z;
                    self.color[i] = col;
                }
            }
        }
    }
}

/// Draws the model. With no texture, faces are a plain grey.
pub fn render(model: &Model, tex: Option<&Pixels>, w: usize, h: usize, view: View, opt: &Options) -> Pixels {
    let ss = opt.ss.max(1);
    let (sw, sh) = (w * ss, h * ss);
    let bg = opt.background.map(|c| c as f32 / 255.0);
    let mut target = Target { w: sw, h: sh, color: vec![bg; sw * sh], depth: vec![f32::NEG_INFINITY; sw * sh] };
    let (center, radius, floor_y) = bounds(model);
    // Look from the front: the file's front is -z, so the camera starts turned half way round.
    let yaw = view.yaw + std::f32::consts::PI;
    let m = matmul(&rx(view.pitch), &ry(yaw));
    let scale = (sw.min(sh) as f32 * 0.46 / radius) * view.zoom.clamp(0.2, 8.0);
    let mut cam = Camera { m, center, scale, cx: sw as f32 / 2.0, cy: sh as f32 / 2.0 };
    if opt.tight {
        let (mut lo, mut hi) = ([f32::INFINITY; 2], [f32::NEG_INFINITY; 2]);
        for f in &model.faces {
            for p in f.pts {
                let q = cam.to_screen(p);
                lo = [lo[0].min(q[0]), lo[1].min(q[1])];
                hi = [hi[0].max(q[0]), hi[1].max(q[1])];
            }
        }
        if lo[0].is_finite() {
            let k = ((sw as f32 * 0.92) / (hi[0] - lo[0]).max(1.0)).min((sh as f32 * 0.92) / (hi[1] - lo[1]).max(1.0));
            let (mx, my) = ((lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0);
            cam.scale *= k;
            cam.cx = sw as f32 / 2.0 - (mx - cam.cx) * k;
            cam.cy = sh as f32 / 2.0 - (my - cam.cy) * k;
        }
    }
    let light = {
        let l: V3 = [-0.45, 0.8, 0.55];
        let n = (l[0] * l[0] + l[1] * l[1] + l[2] * l[2]).sqrt();
        [l[0] / n, l[1] / n, l[2] / n]
    };

    if opt.floor {
        let size = (radius * 1.6 / 16.0).ceil().max(1.0) * 16.0;
        let (cx, cz) = ((center[0] / 16.0).round() * 16.0, (center[2] / 16.0).round() * 16.0);
        let y = floor_y - 0.01;
        let pts = [[cx - size, y, cz - size], [cx + size, y, cz - size], [cx + size, y, cz + size], [cx - size, y, cz + size]].map(|p| cam.to_screen(p));
        let uv = [[cx - size, cz - size], [cx + size, cz - size], [cx + size, cz + size], [cx - size, cz + size]];
        let floor = |u: f32, v: f32| {
            let dist = ((u - cx).powi(2) + (v - cz).powi(2)).sqrt() / size;
            if dist > 1.0 {
                return None;
            }
            let check = ((u / 8.0).floor() as i32 + (v / 8.0).floor() as i32).rem_euclid(2) == 0;
            let base = if check { 0.17 } else { 0.14 };
            let fade = 1.0 - dist * dist;
            let mix = |b: f32, t: f32| b * fade + t * (1.0 - fade);
            Some([mix(base, bg[0]), mix(base + 0.01, bg[1]), mix(base + 0.025, bg[2]), 1.0])
        };
        target.tri([pts[0], pts[1], pts[2]], [uv[0], uv[1], uv[2]], &floor);
        target.tri([pts[0], pts[2], pts[3]], [uv[0], uv[2], uv[3]], &floor);
        // The floor sits under everything, so its depth never hides the model.
        target.depth.iter_mut().for_each(|d| *d = f32::NEG_INFINITY);
    }

    for f in &model.faces {
        let n = cam.dir(f.normal);
        // Faces looking away are hidden behind the ones in front.
        if n[2] <= 0.0 {
            continue;
        }
        let nl = n[0] * light[0] + n[1] * light[1] + n[2] * light[2];
        // Soft light, a little brighter on top, like the game's own shading.
        let up = f.normal[1].clamp(-1.0, 1.0);
        let k = (0.62 + 0.38 * nl.max(0.0) + 0.08 * up).clamp(0.35, 1.08);
        let pts = f.pts.map(|p| cam.to_screen(p));
        let tw = model.tex_w.max(1.0);
        let th = model.tex_h.max(1.0);
        let shade = |u: f32, v: f32| -> Option<[f32; 4]> {
            let c = match tex {
                Some(t) => {
                    let x = ((u / tw) * t.w as f32).floor() as isize;
                    let y = ((v / th) * t.h as f32).floor() as isize;
                    let c = t.get(x.clamp(0, t.w as isize - 1) as usize, y.clamp(0, t.h as isize - 1) as usize);
                    if c[3] < 128 {
                        return None;
                    }
                    c
                }
                None => [150, 160, 176, 255],
            };
            Some([(c[0] as f32 / 255.0 * k).min(1.0), (c[1] as f32 / 255.0 * k).min(1.0), (c[2] as f32 / 255.0 * k).min(1.0), 1.0])
        };
        target.tri([pts[0], pts[1], pts[2]], [f.uv[0], f.uv[1], f.uv[2]], &shade);
        target.tri([pts[0], pts[2], pts[3]], [f.uv[0], f.uv[2], f.uv[3]], &shade);
    }

    // Average each ss × ss block into one pixel.
    let mut out = Pixels::new(w, h);
    let n = (ss * ss) as f32;
    for y in 0..h {
        for x in 0..w {
            let mut acc = [0.0f32; 4];
            for dy in 0..ss {
                for dx in 0..ss {
                    let c = target.color[(y * ss + dy) * sw + x * ss + dx];
                    // Premultiply so see-through edges blend cleanly.
                    acc[0] += c[0] * c[3];
                    acc[1] += c[1] * c[3];
                    acc[2] += c[2] * c[3];
                    acc[3] += c[3];
                }
            }
            let a = acc[3] / n;
            let col = if acc[3] > 0.0 { [acc[0] / acc[3], acc[1] / acc[3], acc[2] / acc[3]] } else { [0.0; 3] };
            out.set(x, y, [(col[0] * 255.0) as u8, (col[1] * 255.0) as u8, (col[2] * 255.0) as u8, (a * 255.0).round() as u8]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn one_cube(rot: V3) -> Model {
        parse(&json!({
            "format_version": "1.12.0",
            "minecraft:geometry": [{
                "description": {"identifier": "geometry.t", "texture_width": 32, "texture_height": 32},
                "bones": [{"name": "root", "pivot": [0, 0, 0], "rotation": rot,
                    "cubes": [{"origin": [0, 0, -2], "size": [4, 2, 2], "uv": [0, 0]}]}]
            }]
        }))
        .unwrap()
    }

    #[test]
    fn box_uv_puts_the_front_where_the_game_does() {
        let m = one_cube([0.0; 3]);
        assert_eq!(m.faces.len(), 6);
        let front = m.faces.iter().find(|f| f.normal == [0.0, 0.0, -1.0]).unwrap();
        // size 4×2×2 at uv 0,0: the front starts at (d, d) = (2, 2)
        assert_eq!(front.uv[0], [2.0, 2.0]);
        assert_eq!(front.uv[2], [6.0, 4.0]);
        // its top-left corner is the model's right side (-x), at the top
        assert_eq!(front.pts[0], [0.0, 2.0, -2.0]);
    }

    #[test]
    fn a_turn_follows_the_game() {
        // Turning a bone 90 degrees about y moves its +x side to the front (-z)... in the
        // game's own handedness: Ry(90) takes +x to -z.
        let m = one_cube([0.0, 90.0, 0.0]);
        let left = m.faces.iter().find(|f| (f.normal[2] + 1.0).abs() < 1e-4).unwrap();
        assert!(left.pts.iter().all(|p| p[2] < -3.9));
        // and x rotation is negated: +90 about x tips the top toward the front
        let m = one_cube([90.0, 0.0, 0.0]);
        let top = m.faces.iter().find(|f| f.uv[0] == [2.0, 0.0]).unwrap();
        assert!(top.normal[2] < -0.99, "{:?}", top.normal);
    }

    #[test]
    fn renders_a_picture() {
        let m = one_cube([0.0; 3]);
        let px = render(&m, None, 64, 64, View::default(), &Options { ss: 2, floor: true, background: [0, 0, 0, 0], tight: false });
        let solid = px.data.iter().filter(|c| c[3] > 200).count();
        assert!(solid > 300, "{solid}");
    }
}
