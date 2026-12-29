//! Built-in Minecraft-style Bedrock geometry starters and the user's own model library.
//! The starters are designed in `model_designs.rs`; here they become a `.geo.json` with
//! box texture coordinates, a painted texture to match, and a picture of the model.

use crate::art::{Pixels, Rgba};
use crate::content::{self, EntityDef};
use crate::model_designs::{self, Build, Mat, Style};
use crate::project::{self, Addon};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy)]
pub struct Preset {
    pub key: &'static str,
    pub name: &'static str,
    pub about: &'static str,
}

pub const PRESETS: [Preset; 10] = [
    Preset { key: "car", name: "Car", about: "A sporty car with glass cabin, lights, bumpers, spoiler and four wheels that can spin." },
    Preset { key: "plane", name: "Plane", about: "A small propeller plane with wings, tail, cockpit glass, landing gear and a spinning propeller." },
    Preset { key: "helicopter", name: "Helicopter", about: "A helicopter with glass nose, engine, tail boom, skids and spinning main and tail rotors." },
    Preset { key: "boat", name: "Boat", about: "A sailboat with a painted hull, wooden deck, cabin, mast, sails and rudder." },
    Preset { key: "train", name: "Train", about: "A steam locomotive with boiler, chimney, cab, coal box, cowcatcher and six wheels." },
    Preset { key: "rocket", name: "Rocket", about: "A space rocket with nose cone, window, fins, engine and a flame you can animate." },
    Preset { key: "robot", name: "Robot", about: "A robot with head, glowing visor, antenna, arms and legs, all on bones ready to animate." },
    Preset { key: "dragon", name: "Dragon", about: "A scaly dragon with horns, jaw, four legs, a two-part tail and wings on their own bones." },
    Preset { key: "dinosaur", name: "Dinosaur", about: "A two-legged dinosaur with teeth, a jaw that opens, small arms, strong legs and a long tail." },
    Preset { key: "house", name: "House", about: "A cottage with stone base, log corners, windows, a door that opens, chimney and stepped roof." },
];

pub fn preset(key: &str) -> Option<&'static Preset> {
    PRESETS.iter().find(|p| p.key == key)
}

/// Where each cube's box texture sits, and the texture size.
struct Layout {
    uv: Vec<[u32; 2]>,
    w: u32,
    h: u32,
}

fn region(s: [f32; 3]) -> (u32, u32) {
    let (w, h, d) = (s[0].ceil() as u32, s[1].ceil() as u32, s[2].ceil() as u32);
    (2 * (w + d), h + d)
}

/// Packs the cubes' texture areas in rows, tallest first.
fn layout(b: &Build) -> Layout {
    let width = b.cubes.iter().map(|c| region(c.s).0).max().unwrap_or(16).max(64).next_power_of_two().max(128);
    let mut order: Vec<usize> = (0..b.cubes.len()).collect();
    order.sort_by_key(|&i| std::cmp::Reverse((region(b.cubes[i].s).1, region(b.cubes[i].s).0)));
    let mut uv = vec![[0u32; 2]; b.cubes.len()];
    let (mut x, mut y, mut row) = (0u32, 0u32, 0u32);
    for i in order {
        let (w, h) = region(b.cubes[i].s);
        if x + w > width {
            x = 0;
            y += row;
            row = 0;
        }
        uv[i] = [x, y];
        x += w;
        row = row.max(h);
    }
    let h = (y + row).max(16).next_power_of_two();
    Layout { uv, w: width, h }
}

pub fn geometry_json(namespace: &str, entity_id: &str, key: &str) -> Result<Value, String> {
    preset(key).ok_or_else(|| format!("Unknown model template: {key}"))?;
    let b = model_designs::design(key);
    let lay = layout(&b);
    let mut bones: Vec<Value> = vec![];
    for bone in &b.bones {
        let cubes: Vec<Value> = b
            .cubes
            .iter()
            .enumerate()
            .filter(|(_, c)| c.bone == bone.name)
            .map(|(i, c)| {
                let mut v = json!({ "origin": c.o, "size": c.s, "uv": lay.uv[i] });
                if let Some((rot, pivot)) = c.rot {
                    v["rotation"] = json!(rot);
                    v["pivot"] = json!(pivot);
                }
                if c.inflate != 0.0 {
                    v["inflate"] = json!(c.inflate);
                }
                v
            })
            .collect();
        let mut v = json!({ "name": bone.name, "pivot": bone.pivot });
        if let Some(p) = bone.parent {
            v["parent"] = json!(p);
        }
        if bone.rot != [0.0; 3] {
            v["rotation"] = json!(bone.rot);
        }
        if !cubes.is_empty() {
            v["cubes"] = json!(cubes);
        }
        bones.push(v);
    }
    let (c, r) = extent(&b);
    Ok(json!({
        "format_version": "1.12.0",
        "minecraft:geometry": [{
            "description": {
                "identifier": format!("geometry.{namespace}_{entity_id}"),
                "texture_width": lay.w,
                "texture_height": lay.h,
                "visible_bounds_width": ((r * 2.0 / 16.0).ceil() + 1.0),
                "visible_bounds_height": ((r * 2.0 / 16.0).ceil() + 1.0),
                "visible_bounds_offset": [0, (c / 16.0 * 10.0).round() / 10.0, 0]
            },
            "bones": bones
        }]
    }))
}

/// The model's middle height and half its size, in model pixels.
fn extent(b: &Build) -> (f32, f32) {
    let mut lo = [f32::INFINITY; 3];
    let mut hi = [f32::NEG_INFINITY; 3];
    for c in &b.cubes {
        for i in 0..3 {
            lo[i] = lo[i].min(c.o[i]);
            hi[i] = hi[i].max(c.o[i] + c.s[i]);
        }
    }
    let r = (0..3).map(|i| hi[i] - lo[i]).fold(0.0f32, f32::max) / 2.0;
    ((lo[1] + hi[1]) / 2.0, r)
}

fn noise(x: u32, y: u32, seed: u32) -> f32 {
    let mut h = x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263) ^ seed.wrapping_mul(2_246_822_519);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^= h >> 16;
    (h & 0xffff) as f32 / 32767.5 - 1.0
}

fn tint(c: Rgba, k: f32) -> Rgba {
    [(c[0] as f32 * k).clamp(0.0, 255.0) as u8, (c[1] as f32 * k).clamp(0.0, 255.0) as u8, (c[2] as f32 * k).clamp(0.0, 255.0) as u8, c[3]]
}

fn mix(a: Rgba, b: Rgba, t: f32) -> Rgba {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round().clamp(0.0, 255.0) as u8;
    [l(a[0], b[0]), l(a[1], b[1]), l(a[2], b[2]), 255]
}

#[derive(Clone, Copy, PartialEq)]
enum Side {
    Top,
    Bottom,
    /// The two ends along x: the side of a wheel, the face of a log...
    EndX,
    /// The front and back.
    EndZ,
}

/// The colour of one texel of a face. (x, y) count from the face's top-left; (w, h) is its size.
fn texel(mat: Mat, side: Side, x: u32, y: u32, w: u32, h: u32, seed: u32) -> Rgba {
    let base = mat.c;
    let n = noise(x, y, seed);
    let border = x == 0 || y == 0 || x + 1 == w || y + 1 == h;
    let c = match mat.s {
        Style::Paint => {
            let mut c = tint(base, 1.0 + n * 0.03);
            if y == 0 && h > 2 && side != Side::Bottom {
                c = tint(base, 1.12);
            }
            if y + 1 == h && h > 2 {
                c = tint(base, 0.82);
            }
            c
        }
        Style::Metal => {
            let streak = noise(0, y, seed ^ 77) * 0.05;
            let mut c = tint(base, 1.0 + streak + n * 0.025);
            if border {
                c = tint(base, 0.78);
            }
            if (x == 1 || x + 2 == w) && (y == 1 || y + 2 == h) && w > 4 && h > 4 {
                c = tint(base, 1.25); // rivets
            }
            c
        }
        Style::Chrome => {
            let t = if h > 1 { y as f32 / (h - 1) as f32 } else { 0.5 };
            tint(base, 1.12 - t * 0.35 + n * 0.02)
        }
        Style::Glass => {
            if border {
                tint(base, 0.55)
            } else {
                let streak = (x + y).is_multiple_of(7) || ((x + y + 1).is_multiple_of(7) && w > 5);
                let c = tint(base, 0.9 + (1.0 - y as f32 / h.max(1) as f32) * 0.25);
                if streak {
                    mix(c, [235, 248, 255, 255], 0.55)
                } else {
                    c
                }
            }
        }
        Style::Tire => {
            if side == Side::EndX && w >= 4 && h >= 4 {
                // the wheel's side: tyre, rim and hub
                let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
                let d = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt();
                let r = cx.min(cy);
                if d < r * 0.25 {
                    [70, 74, 80, 255]
                } else if d < r * 0.62 {
                    let spoke = (x as i32 - cx as i32).abs() <= 0 || (y as i32 - cy as i32).abs() <= 0;
                    if spoke {
                        [150, 156, 164, 255]
                    } else {
                        [196, 202, 210, 255]
                    }
                } else if d < r * 0.72 {
                    [120, 124, 130, 255]
                } else {
                    tint(base, 1.0 + n * 0.08)
                }
            } else if (x + y / 2).is_multiple_of(3) {
                tint(base, 0.7)
            } else {
                tint(base, 1.0 + n * 0.08)
            }
        }
        Style::Light => {
            let (cx, cy) = ((w as f32 - 1.0) / 2.0, (h as f32 - 1.0) / 2.0);
            let d = ((x as f32 - cx).abs() / cx.max(0.5)).max((y as f32 - cy).abs() / cy.max(0.5));
            mix(base, [255, 255, 250, 255], (1.0 - d).max(0.0) * 0.5)
        }
        Style::Plank => {
            let seam = y % 4 == 3;
            let joint = (x + (y / 4) * 5).is_multiple_of(11);
            let grain = noise(x / 3, y, seed) * 0.06;
            if seam || joint {
                tint(base, 0.7)
            } else {
                tint(base, 1.0 + grain + n * 0.03)
            }
        }
        Style::Log => match side {
            Side::Top | Side::Bottom if w > 2 && h > 2 => {
                let (cx, cy) = ((w as f32 - 1.0) / 2.0, (h as f32 - 1.0) / 2.0);
                let d = (x as f32 - cx).abs().max((y as f32 - cy).abs());
                if border {
                    tint(base, 0.8)
                } else if (d as u32).is_multiple_of(2) {
                    mix(base, [214, 176, 120, 255], 0.55)
                } else {
                    mix(base, [190, 150, 98, 255], 0.5)
                }
            }
            _ => {
                if (x + (noise(x, 0, seed) * 2.0).abs() as u32).is_multiple_of(3) {
                    tint(base, 0.74)
                } else {
                    tint(base, 1.0 + n * 0.06)
                }
            }
        },
        Style::Stone => {
            let cell = noise(x / 3, y / 3, seed);
            let crack = x.is_multiple_of(3) && noise(x, y / 3, seed ^ 9) > 0.3;
            if crack {
                tint(base, 0.72)
            } else {
                tint(base, 1.0 + cell * 0.12 + n * 0.04)
            }
        }
        Style::Brick => {
            let row = y / 3;
            let mortar = y % 3 == 2 || (x + if row.is_multiple_of(2) { 0 } else { 3 }) % 6 == 5;
            if mortar {
                [186, 180, 170, 255]
            } else {
                tint(base, 1.0 + noise(x / 6, row, seed) * 0.1 + n * 0.03)
            }
        }
        Style::Shingle => {
            let row = y / 2;
            let edge = y % 2 == 1 || (x + if row.is_multiple_of(2) { 0 } else { 2 }) % 4 == 3;
            if edge {
                tint(base, 0.74)
            } else {
                tint(base, 1.0 + noise(x / 4, row, seed) * 0.1 + n * 0.03)
            }
        }
        Style::Plaster => tint(base, 1.0 + n * 0.035 + if noise(x, y, seed ^ 3) > 0.92 { -0.12 } else { 0.0 }),
        Style::Scales => {
            let row = y / 2;
            let sx = (x + if row.is_multiple_of(2) { 0 } else { 1 }) % 3;
            let k = if y % 2 == 1 {
                0.8
            } else if sx == 1 {
                1.1
            } else {
                0.95
            };
            let belly_light = if side == Side::Bottom { 1.15 } else { 1.0 };
            tint(base, k * belly_light + n * 0.03)
        }
        Style::Belly => {
            if y % 3 == 2 {
                tint(base, 0.84)
            } else {
                tint(base, 1.0 + n * 0.03)
            }
        }
        Style::Membrane => {
            let vein = (x + y).is_multiple_of(6) || x.is_multiple_of(8);
            if vein {
                tint(base, 0.68)
            } else {
                tint(base, 1.0 + n * 0.05)
            }
        }
        Style::Fabric => tint(base, if (x + y).is_multiple_of(2) { 1.0 } else { 0.95 } + n * 0.02),
        Style::Rubber => tint(base, 1.0 + n * 0.1),
        Style::Screen => {
            if border {
                [20, 22, 26, 255]
            } else if (x % 2 == 1) && (y + x / 2).is_multiple_of(2) {
                [70, 220, 210, 255]
            } else {
                tint(base, 1.0 + n * 0.1)
            }
        }
        Style::Horn => {
            let t = if h > 1 { y as f32 / (h - 1) as f32 } else { 0.0 };
            tint(base, 1.05 - t * 0.25 + n * 0.03)
        }
        Style::Teeth => {
            if x % 2 == 1 {
                [70, 40, 36, 255]
            } else {
                tint(base, 1.0 + n * 0.03)
            }
        }
        Style::Eye => {
            if w >= 2 && x == w / 2 {
                [20, 18, 16, 255]
            } else {
                base
            }
        }
    };
    // A little shading by side, so the model reads well in the game's flat light.
    match side {
        Side::Top => tint(c, 1.04),
        Side::Bottom => tint(c, 0.8),
        _ => c,
    }
}

pub fn texture_for(key: &str) -> Pixels {
    let b = model_designs::design(key);
    let lay = layout(&b);
    let mut px = Pixels::new(lay.w as usize, lay.h as usize);
    for (i, c) in b.cubes.iter().enumerate() {
        let [u, v] = lay.uv[i];
        let (w, h, d) = (c.s[0].ceil() as u32, c.s[1].ceil() as u32, c.s[2].ceil() as u32);
        // (left, top, width, height, side) of each face in the box layout
        let faces = [
            (u + d, v, w, d, Side::Top),
            (u + d + w, v, w, d, Side::Bottom),
            (u, v + d, d, h, Side::EndX),
            (u + d, v + d, w, h, Side::EndZ),
            (u + d + w, v + d, d, h, Side::EndX),
            (u + 2 * d + w, v + d, w, h, Side::EndZ),
        ];
        for (fi, (fx, fy, fw, fh, side)) in faces.into_iter().enumerate() {
            for y in 0..fh {
                for x in 0..fw {
                    let col = texel(c.m, side, x, y, fw, fh, (i * 7 + fi) as u32);
                    px.set((fx + x) as usize, (fy + y) as usize, col);
                }
            }
        }
    }
    px
}

/// A 3D picture of a model the user saved as a template, with its texture if it has one.
pub fn user_preview(geometry: &Path) -> Option<Pixels> {
    let text = std::fs::read_to_string(geometry).ok()?;
    let model = crate::geo::parse(&project::parse_json_lenient(&text).ok()?).ok()?;
    if model.faces.is_empty() {
        return None;
    }
    let tex = std::fs::read(geometry.with_extension("png")).ok().and_then(|b| Pixels::from_png(&b));
    let view = crate::geo::View { yaw: 0.7, pitch: 0.38, zoom: 1.0 };
    Some(crate::geo::render(&model, tex.as_ref(), 128, 128, view, &crate::geo::Options { ss: 3, floor: false, background: [0, 0, 0, 0], tight: true }))
}

/// A picture of the model itself, drawn in 3D from the front left.
pub fn preview_icon(key: &str) -> Pixels {
    let model = geometry_json("preview", "model", key).ok().and_then(|g| crate::geo::parse(&g).ok());
    let Some(model) = model else { return Pixels::new(96, 96) };
    let tex = texture_for(key);
    let view = crate::geo::View { yaw: 0.7, pitch: 0.38, zoom: 1.05 };
    crate::geo::render(&model, Some(&tex), 128, 128, view, &crate::geo::Options { ss: 3, floor: false, background: [0, 0, 0, 0], tight: true })
}

#[derive(Clone, Debug)]
pub struct UserTemplate {
    pub name: String,
    pub geometry_path: PathBuf,
}

pub fn list_user_templates(root: &Path) -> Vec<UserTemplate> {
    let dir = root.join("model_templates");
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir(&dir) else { return out };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|x| x.to_str()) != Some("json") {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&path) else { continue };
        if content::read_geometry(&project::strip_comments(&text)).is_err() {
            continue;
        }
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().trim_end_matches(".geo.json").trim_end_matches(".json").replace('_', " "))
            .unwrap_or_else(|| "My model".into());
        out.push(UserTemplate { name, geometry_path: path });
    }
    out.sort_by_key(|x| x.name.to_lowercase());
    out
}

pub fn save_user_template(root: &Path, geometry_source: &Path, texture_source: Option<&Path>) -> Result<PathBuf, String> {
    let text = std::fs::read_to_string(geometry_source).map_err(|e| format!("Could not read model JSON: {e}"))?;
    content::read_geometry(&project::strip_comments(&text))?;
    if let Some(png) = texture_source {
        let bytes = std::fs::read(png).map_err(|e| format!("Could not read model texture: {e}"))?;
        if crate::art::Pixels::from_png(&bytes).is_none() {
            return Err("The model texture must be a PNG image.".into());
        }
    }
    let raw_name = geometry_source.file_stem().and_then(|x| x.to_str()).unwrap_or("my_model").trim_end_matches(".geo");
    let base = project::identifier(raw_name);
    let dir = root.join("model_templates");
    std::fs::create_dir_all(&dir).map_err(|e| format!("Could not create your template folder: {e}"))?;
    let mut target = dir.join(format!("{base}.geo.json"));
    let mut n = 2;
    while target.exists() {
        target = dir.join(format!("{base}_{n}.geo.json"));
        n += 1;
    }
    crate::safety::write_atomic(&target, text).map_err(|e| format!("Could not save your template: {e}"))?;
    if let Some(png) = texture_source {
        let tex = target.with_extension("png");
        std::fs::copy(png, tex).map_err(|e| format!("Model saved, but its texture could not be copied: {e}"))?;
    }
    Ok(target)
}

pub fn install_user_template(addon: &Addon, entity: &mut EntityDef, source: &Path) -> Result<(), String> {
    let text = std::fs::read_to_string(source).map_err(|e| format!("Could not read your saved model: {e}"))?;
    content::read_geometry(&project::strip_comments(&text))?;
    let namespace = &addon.meta.namespace;
    let id = project::identifier(&entity.id);
    let geometry_id = format!("geometry.{namespace}_{id}");
    let mut value: Value = project::parse_json_lenient(&text).map_err(|e| format!("Model JSON is invalid: {e}"))?;
    if let Some(geo) = value["minecraft:geometry"].as_array_mut().and_then(|a| a.first_mut()) {
        geo["description"]["identifier"] = json!(geometry_id);
    } else {
        return Err("The template does not contain a Bedrock geometry.".into());
    }
    let model_dir = addon.rp_dir().join("models/entity");
    std::fs::create_dir_all(&model_dir).map_err(|e| e.to_string())?;
    crate::safety::write_atomic(model_dir.join(format!("{namespace}_{id}.geo.json")), serde_json::to_vec_pretty(&value).map_err(|e| e.to_string())?)
        .map_err(|e| format!("Could not copy model into the add-on: {e}"))?;
    let tex_dir = addon.rp_dir().join("textures/entity");
    std::fs::create_dir_all(&tex_dir).map_err(|e| e.to_string())?;
    let dest = tex_dir.join(format!("{namespace}_{id}.png"));
    let source_tex = source.with_extension("png");
    if source_tex.is_file() {
        std::fs::copy(source_tex, &dest).map_err(|e| format!("Could not copy template texture: {e}"))?;
    } else {
        crate::safety::write_atomic(&dest, texture_for("robot").png()).map_err(|e| format!("Could not create model texture: {e}"))?;
    }
    entity.model = "custom".into();
    entity.geometry = geometry_id;
    entity.animate = false;
    Ok(())
}

pub fn install_preset(addon: &Addon, entity: &mut EntityDef, key: &str) -> Result<(), String> {
    let namespace = &addon.meta.namespace;
    let id = project::identifier(&entity.id);
    let geometry_id = format!("geometry.{namespace}_{id}");
    let value = geometry_json(namespace, &id, key)?;
    let model_dir = addon.rp_dir().join("models/entity");
    std::fs::create_dir_all(&model_dir).map_err(|e| e.to_string())?;
    crate::safety::write_atomic(model_dir.join(format!("{namespace}_{id}.geo.json")), serde_json::to_vec_pretty(&value).map_err(|e| e.to_string())?)
        .map_err(|e| format!("Could not write model geometry: {e}"))?;
    let tex_dir = addon.rp_dir().join("textures/entity");
    std::fs::create_dir_all(&tex_dir).map_err(|e| e.to_string())?;
    crate::safety::write_atomic(tex_dir.join(format!("{namespace}_{id}.png")), texture_for(key).png())
        .map_err(|e| format!("Could not write model texture: {e}"))?;
    entity.model = "custom".into();
    entity.geometry = geometry_id;
    entity.animate = false;
    entity.motion = if has_motion(key) { key.to_string() } else { String::new() };
    // A hit box that fits the model, so it can be hit and doesn't sink into walls.
    let (w, h) = footprint(key);
    entity.width = w;
    entity.height = h;
    Ok(())
}

/// Does this template come with its own movement?
pub fn has_motion(key: &str) -> bool {
    motion_bones(key).is_some()
}

/// Templates with a bone called head, which turns to look at things.
pub fn turns_head(key: &str) -> bool {
    matches!(key, "robot" | "dragon" | "dinosaur")
}

/// How each moving bone of a template turns, as Bedrock Molang (degrees).
/// Wheels follow the distance driven; rotors and propellers always spin; legs swing as the
/// mob walks, the way the game's own walking animation does.
fn motion_bones(key: &str) -> Option<Vec<(&'static str, &'static str, [String; 3])>> {
    let wheel = || ["q.modified_distance_moved * 40".to_string(), "0".into(), "0".into()];
    let swing =
        |sign: &str, amount: u32| [format!("math.cos(q.modified_distance_moved * 38.17) * {amount} * q.modified_move_speed * {sign}1"), "0".into(), "0".into()];
    let r = |x: &str, y: &str, z: &str| [x.to_string(), y.to_string(), z.to_string()];
    Some(match key {
        "car" => ["wheel_front_left", "wheel_front_right", "wheel_back_left", "wheel_back_right"].into_iter().map(|b| (b, "rotation", wheel())).collect(),
        "train" => ["wheel_left_1", "wheel_left_2", "wheel_left_3", "wheel_right_1", "wheel_right_2", "wheel_right_3"]
            .into_iter()
            .map(|b| (b, "rotation", wheel()))
            .collect(),
        "plane" => vec![("propeller", "rotation", r("0", "0", "q.anim_time * 1440"))],
        "helicopter" => vec![("rotor", "rotation", r("0", "q.anim_time * 1080", "0")), ("tail_rotor", "rotation", r("q.anim_time * 1440", "0", "0"))],
        "boat" => vec![("hull", "rotation", r("math.sin(q.anim_time * 50) * 2", "0", "math.sin(q.anim_time * 70) * 3"))],
        "rocket" => vec![(
            "flame",
            "scale",
            r("1 + math.sin(q.anim_time * 900) * 0.15", "1 + math.sin(q.anim_time * 700) * 0.25", "1 + math.sin(q.anim_time * 900) * 0.15"),
        )],
        "robot" => vec![
            ("left_leg", "rotation", swing("+", 35)),
            ("right_leg", "rotation", swing("-", 35)),
            ("left_arm", "rotation", swing("-", 30)),
            ("right_arm", "rotation", swing("+", 30)),
        ],
        "dragon" => vec![
            ("left_front_leg", "rotation", swing("+", 30)),
            ("right_front_leg", "rotation", swing("-", 30)),
            ("left_back_leg", "rotation", swing("-", 30)),
            ("right_back_leg", "rotation", swing("+", 30)),
            ("left_wing", "rotation", r("0", "0", "math.sin(q.anim_time * 180) * 20")),
            ("right_wing", "rotation", r("0", "0", "math.sin(q.anim_time * 180) * -20")),
            ("tail", "rotation", r("0", "math.sin(q.anim_time * 90) * 8", "0")),
            ("tail_end", "rotation", r("0", "math.sin(q.anim_time * 90 - 40) * 10", "0")),
        ],
        "dinosaur" => vec![
            ("left_leg", "rotation", swing("+", 30)),
            ("right_leg", "rotation", swing("-", 30)),
            ("tail", "rotation", r("0", "math.sin(q.anim_time * 80) * 7", "0")),
            ("tail_end", "rotation", r("0", "math.sin(q.anim_time * 80 - 40) * 10", "0")),
            ("jaw", "rotation", r("math.max(0, math.sin(q.anim_time * 60)) * 10", "0", "0")),
        ],
        _ => return None,
    })
}

/// Works out the small Molang expressions used above, for playing the movement in the
/// app's 3D Preview. Knows numbers, + - * /, brackets, math.sin, math.cos, math.max (degrees,
/// as in the game) and the queries anim_time, modified_distance_moved and modified_move_speed.
pub fn molang(expr: &str, time: f32) -> f32 {
    struct P<'a> {
        s: &'a [u8],
        i: usize,
        t: f32,
    }
    impl P<'_> {
        fn ws(&mut self) {
            while self.i < self.s.len() && self.s[self.i] == b' ' {
                self.i += 1;
            }
        }
        fn eat(&mut self, c: u8) -> bool {
            self.ws();
            if self.s.get(self.i) == Some(&c) {
                self.i += 1;
                true
            } else {
                false
            }
        }
        fn sum(&mut self) -> f32 {
            let mut v = self.product();
            loop {
                if self.eat(b'+') {
                    v += self.product();
                } else if self.eat(b'-') {
                    v -= self.product();
                } else {
                    return v;
                }
            }
        }
        fn product(&mut self) -> f32 {
            let mut v = self.atom();
            loop {
                if self.eat(b'*') {
                    v *= self.atom();
                } else if self.eat(b'/') {
                    let d = self.atom();
                    v = if d == 0.0 { 0.0 } else { v / d };
                } else {
                    return v;
                }
            }
        }
        fn atom(&mut self) -> f32 {
            self.ws();
            if self.eat(b'-') {
                return -self.atom();
            }
            if self.eat(b'+') {
                return self.atom();
            }
            if self.eat(b'(') {
                let v = self.sum();
                self.eat(b')');
                return v;
            }
            let start = self.i;
            while self.i < self.s.len() && (self.s[self.i].is_ascii_alphanumeric() || self.s[self.i] == b'.' || self.s[self.i] == b'_') {
                self.i += 1;
            }
            let word = std::str::from_utf8(&self.s[start..self.i]).unwrap_or("");
            if let Ok(n) = word.parse::<f32>() {
                return n;
            }
            let word = word.replace("query.", "q.");
            let mut args = vec![];
            if self.eat(b'(') {
                loop {
                    args.push(self.sum());
                    if !self.eat(b',') {
                        break;
                    }
                }
                self.eat(b')');
            }
            let a = |n: usize| args.get(n).copied().unwrap_or(0.0);
            match word.as_str() {
                "math.sin" => a(0).to_radians().sin(),
                "math.cos" => a(0).to_radians().cos(),
                "math.max" => a(0).max(a(1)),
                "math.min" => a(0).min(a(1)),
                "q.anim_time" | "q.life_time" => self.t,
                // In the preview the model walks or drives at a steady pace.
                "q.modified_distance_moved" => self.t * 4.0,
                "q.modified_move_speed" => 1.0,
                _ => 0.0,
            }
        }
    }
    let mut p = P { s: expr.as_bytes(), i: 0, t: time };
    p.sum()
}

/// How the template's bones are moved `time` seconds into its movement.
pub fn motion_pose(key: &str, time: f32) -> std::collections::HashMap<String, crate::geo::Pose> {
    let mut out: std::collections::HashMap<String, crate::geo::Pose> = std::collections::HashMap::new();
    for (bone, channel, v) in motion_bones(key).unwrap_or_default() {
        let n = [molang(&v[0], time), molang(&v[1], time), molang(&v[2], time)];
        let p = out.entry(bone.to_string()).or_default();
        if channel == "scale" {
            p.scale = n;
        } else {
            p.rot = n;
        }
    }
    out
}

/// The template's movement as a Bedrock animation file, or None when it has none.
pub fn animation_json(key: &str, ns: &str, entity_id: &str) -> Option<Value> {
    let bones = motion_bones(key)?;
    let mut map = serde_json::Map::new();
    for (bone, channel, values) in bones {
        let entry = map.entry(bone.to_string()).or_insert_with(|| json!({}));
        entry[channel] = json!(values);
    }
    Some(json!({
        "format_version": "1.8.0",
        "animations": {
            format!("animation.{ns}_{entity_id}.move"): { "loop": true, "bones": map }
        }
    }))
}

/// The model's width (the larger of its two sides) and height, in blocks, rounded to a tenth.
pub fn footprint(key: &str) -> (f32, f32) {
    let b = model_designs::design(key);
    let mut lo = [f32::INFINITY; 3];
    let mut hi = [f32::NEG_INFINITY; 3];
    for c in &b.cubes {
        for i in 0..3 {
            lo[i] = lo[i].min(c.o[i]);
            hi[i] = hi[i].max(c.o[i] + c.s[i]);
        }
    }
    let r = |v: f32| ((v / 16.0) * 10.0).round() / 10.0;
    // Long models (a train, a plane) use their narrower side, as the game's hit box is square.
    let side = (hi[0] - lo[0]).min(hi[2] - lo[2]);
    (r(side).max(0.3), r(hi[1] - lo[1].max(0.0)).max(0.3))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_preset_has_valid_bedrock_geometry_and_texture() {
        for p in &PRESETS {
            let v = geometry_json("test", "model", p.key).unwrap();
            let raw = serde_json::to_string(&v).unwrap();
            let (_, bones, [w, h]) = content::read_geometry(&raw).unwrap();
            let px = texture_for(p.key);
            assert_eq!((px.w as u32, px.h as u32), (w, h), "{}", p.key);
            assert!(bones.len() >= 3, "{} has bones to animate", p.key);
            // every cube's texture area is inside the texture and none overlap
            let b = model_designs::design(p.key);
            let lay = layout(&b);
            let mut used = vec![false; (w * h) as usize];
            for (i, c) in b.cubes.iter().enumerate() {
                let (rw, rh) = region(c.s);
                for y in lay.uv[i][1]..lay.uv[i][1] + rh {
                    for x in lay.uv[i][0]..lay.uv[i][0] + rw {
                        assert!(x < w && y < h, "{} cube {i} outside texture", p.key);
                        assert!(!used[(y * w + x) as usize], "{} cube {i} overlaps", p.key);
                        used[(y * w + x) as usize] = true;
                    }
                }
            }
            // the geometry reads back with every cube, and the picture shows the model
            let model = crate::geo::parse(&v).unwrap();
            assert!(model.faces.len() >= b.cubes.len() * 5, "{}", p.key);
            let pic = preview_icon(p.key);
            assert!(pic.data.iter().filter(|c| c[3] > 200).count() > 800, "{} picture", p.key);
        }
    }

    #[test]
    fn imported_templates_are_saved_and_listed_for_reuse() {
        let root = tempfile::tempdir().unwrap();
        let source_dir = tempfile::tempdir().unwrap();
        let source = source_dir.path().join("my_car.geo.json");
        let texture = source_dir.path().join("my_car.png");
        let geometry = geometry_json("sample", "car", "car").unwrap();
        crate::safety::write_atomic(&source, serde_json::to_vec_pretty(&geometry).unwrap()).unwrap();
        crate::safety::write_atomic(&texture, texture_for("car").png()).unwrap();

        let saved = save_user_template(root.path(), &source, Some(&texture)).unwrap();
        let templates = list_user_templates(root.path());
        assert_eq!(templates.len(), 1);
        assert_eq!(templates[0].geometry_path, saved);
        assert!(saved.with_extension("png").is_file(), "its texture is kept beside it");
        assert!(user_preview(&saved).is_some(), "its tile shows the model");
    }
}

#[cfg(test)]
mod motion_tests {
    use super::*;

    #[test]
    fn molang_matches_the_game() {
        assert!((molang("math.sin(90) * 20", 0.0) - 20.0).abs() < 1e-4);
        assert!((molang("q.anim_time * 1440", 0.5) - 720.0).abs() < 1e-3);
        assert!((molang("1 + math.max(0, -3) * 2 - (4 / 2)", 0.0) + 1.0).abs() < 1e-4);
        assert!((molang("math.cos(q.modified_distance_moved * 38.17) * 35 * q.modified_move_speed * -1", 0.0) + 35.0).abs() < 1e-3);
        let pose = motion_pose("helicopter", 0.1);
        assert!((pose["rotor"].rot[1] - 108.0).abs() < 1e-3);
        // A moved model really changes.
        let g = geometry_json("t", "m", "helicopter").unwrap();
        let still = crate::geo::parse(&g).unwrap();
        let moved = crate::geo::parse_posed(&g, &|b| pose.get(b).copied()).unwrap();
        assert_ne!(still.faces[still.faces.len() - 1].pts, moved.faces[moved.faces.len() - 1].pts.clone(), "something moved");
    }

    #[test]
    fn every_moving_bone_is_in_its_model() {
        for p in &PRESETS {
            let Some(anim) = animation_json(p.key, "t", "m") else { continue };
            let names: Vec<&str> = model_designs::design(p.key).bones.iter().map(|b| b.name).collect();
            for bone in anim["animations"]["animation.t_m.move"]["bones"].as_object().unwrap().keys() {
                assert!(names.contains(&bone.as_str()), "{}: no bone {bone}", p.key);
            }
            if turns_head(p.key) {
                assert!(names.contains(&"head"), "{} turns its head", p.key);
            }
        }
        assert!(animation_json("house", "t", "m").is_none());
    }

    #[test]
    fn a_template_mob_gets_its_animation_file() {
        let (_t, mut w) = crate::project::tests::ws();
        let slug = w.create_addon(&crate::project::tests::new("Cars")).unwrap();
        let addon = w.get(&slug).unwrap().clone();
        let mut e = crate::picker::entity("animal");
        e.display_name = "Car".into();
        e.id = "car".into();
        install_preset(&addon, &mut e, "car").unwrap();
        assert_eq!(e.motion, "car");
        w.save_part(&slug, None, crate::project::PartDef::Entity(e)).unwrap();
        let a = w.get(&slug).unwrap();
        let ns = &a.meta.namespace;
        let anim = a.rp_dir().join(format!("animations/{ns}_car.animation.json"));
        assert!(anim.is_file());
        let client = crate::project::read_json(&a.rp_dir().join("entity/car.entity.json")).unwrap();
        assert_eq!(client["minecraft:client_entity"]["description"]["scripts"]["animate"][0], "move");
        assert!(crate::check::check(a).iter().all(|i| !i.error), "{:?}", crate::check::check(a));
        w.remove_part(&slug, crate::project::Part::Entity, "car").unwrap();
        assert!(!anim.exists(), "its animation goes with it");
    }
}

#[cfg(test)]
mod look {
    /// Draws every template from a few sides into /tmp/models, to check the work by eye.
    #[test]
    #[ignore]
    fn draw_templates() {
        std::fs::create_dir_all("/tmp/models").unwrap();
        for p in &super::PRESETS {
            let g = super::geometry_json("t", "m", p.key).unwrap();
            let model = crate::geo::parse(&g).unwrap();
            let tex = super::texture_for(p.key);
            crate::safety::write_atomic(format!("/tmp/models/{}_tex.png", p.key), tex.png()).unwrap();
            for (i, (yaw, pitch)) in [(0.7f32, 0.35f32), (2.6, 0.35), (-1.2, 0.35), (0.0, 1.4)].iter().enumerate() {
                let px = crate::geo::render(
                    &model,
                    Some(&tex),
                    360,
                    360,
                    crate::geo::View { yaw: *yaw, pitch: *pitch, zoom: 1.0 },
                    &crate::geo::Options { ss: 2, floor: true, background: [22, 26, 32, 255], tight: false },
                );
                crate::safety::write_atomic(format!("/tmp/models/{}_{i}.png", p.key), px.png()).unwrap();
            }
            crate::safety::write_atomic(format!("/tmp/models/{}_icon.png", p.key), super::preview_icon(p.key).png()).unwrap();
        }
    }
}
