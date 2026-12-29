//! Built-in Minecraft-style Bedrock geometry starters and the user's own model library.

use crate::art::{Pixels, Rgba};
use crate::content::{self, EntityDef};
use crate::project::{self, Addon};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy)]
struct Cube {
    origin: [f32; 3],
    size: [f32; 3],
}

#[derive(Clone, Copy)]
pub struct Preset {
    pub key: &'static str,
    pub name: &'static str,
    pub about: &'static str,
    color: Rgba,
    accent: Rgba,
    cubes: &'static [Cube],
}

const fn cube(origin: [f32; 3], size: [f32; 3]) -> Cube {
    Cube { origin, size }
}

const CAR: &[Cube] = &[
    cube([-10.0, 4.0, -14.0], [20.0, 5.0, 28.0]),
    cube([-7.0, 9.0, -7.0], [14.0, 6.0, 13.0]),
    cube([-8.0, 1.0, -9.0], [5.0, 4.0, 4.0]),
    cube([3.0, 1.0, -9.0], [5.0, 4.0, 4.0]),
    cube([-8.0, 1.0, 5.0], [5.0, 4.0, 4.0]),
    cube([3.0, 1.0, 5.0], [5.0, 4.0, 4.0]),
    cube([-6.0, 6.0, -14.5], [4.0, 2.0, 1.0]),
    cube([2.0, 6.0, -14.5], [4.0, 2.0, 1.0]),
];
const PLANE: &[Cube] = &[
    cube([-3.0, 0.0, -18.0], [6.0, 8.0, 36.0]),
    cube([-18.0, 1.0, -5.0], [36.0, 2.0, 9.0]),
    cube([-10.0, 1.0, 12.0], [20.0, 2.0, 6.0]),
    cube([-1.0, 8.0, 9.0], [2.0, 8.0, 6.0]),
    cube([-2.0, 3.0, -12.0], [4.0, 4.0, 7.0]),
];
const HELICOPTER: &[Cube] = &[
    cube([-6.0, 2.0, -10.0], [12.0, 9.0, 18.0]),
    cube([-4.0, 5.0, -14.0], [8.0, 5.0, 6.0]),
    cube([-1.0, -4.0, 0.0], [2.0, 6.0, 2.0]),
    cube([-1.0, 11.0, -1.0], [2.0, 2.0, 2.0]),
    cube([-20.0, 12.0, -1.0], [40.0, 1.0, 2.0]),
    cube([-1.0, 12.0, -20.0], [2.0, 1.0, 40.0]),
    cube([-9.0, 1.0, -3.0], [18.0, 2.0, 2.0]),
    cube([-9.0, 1.0, 5.0], [18.0, 2.0, 2.0]),
];
const BOAT: &[Cube] = &[
    cube([-12.0, 0.0, -14.0], [24.0, 4.0, 28.0]),
    cube([-9.0, 4.0, -10.0], [18.0, 5.0, 20.0]),
    cube([-7.0, 9.0, -5.0], [14.0, 2.0, 10.0]),
    cube([-1.0, 11.0, -1.0], [2.0, 15.0, 2.0]),
    cube([-1.0, 18.0, 0.0], [2.0, 2.0, 12.0]),
];
const TRAIN: &[Cube] = &[
    cube([-10.0, 0.0, -16.0], [20.0, 15.0, 32.0]),
    cube([-8.0, 15.0, -9.0], [16.0, 6.0, 14.0]),
    cube([-5.0, 21.0, -7.0], [10.0, 3.0, 6.0]),
    cube([-8.0, -4.0, -10.0], [5.0, 4.0, 5.0]),
    cube([3.0, -4.0, -10.0], [5.0, 4.0, 5.0]),
    cube([-8.0, -4.0, 6.0], [5.0, 4.0, 5.0]),
    cube([3.0, -4.0, 6.0], [5.0, 4.0, 5.0]),
];
const ROCKET: &[Cube] = &[
    cube([-5.0, 0.0, -6.0], [10.0, 10.0, 28.0]),
    cube([-4.0, 10.0, 0.0], [8.0, 8.0, 14.0]),
    cube([-3.0, 18.0, 3.0], [6.0, 5.0, 8.0]),
    cube([-10.0, 1.0, 10.0], [5.0, 8.0, 7.0]),
    cube([5.0, 1.0, 10.0], [5.0, 8.0, 7.0]),
    cube([-3.0, -6.0, 13.0], [6.0, 6.0, 6.0]),
];
const ROBOT: &[Cube] = &[
    cube([-7.0, 10.0, -4.0], [14.0, 15.0, 8.0]),
    cube([-6.0, 25.0, -5.0], [12.0, 11.0, 10.0]),
    cube([-3.0, 36.0, -2.0], [2.0, 4.0, 2.0]),
    cube([1.0, 36.0, -2.0], [2.0, 4.0, 2.0]),
    cube([-10.0, 13.0, -3.0], [3.0, 15.0, 6.0]),
    cube([7.0, 13.0, -3.0], [3.0, 15.0, 6.0]),
    cube([-6.0, 0.0, -3.0], [5.0, 10.0, 6.0]),
    cube([1.0, 0.0, -3.0], [5.0, 10.0, 6.0]),
];
const DRAGON: &[Cube] = &[
    cube([-5.0, 6.0, -12.0], [10.0, 9.0, 23.0]),
    cube([-4.0, 11.0, -19.0], [8.0, 7.0, 8.0]),
    cube([-2.0, 13.0, -22.0], [4.0, 3.0, 4.0]),
    cube([-17.0, 10.0, -6.0], [12.0, 2.0, 12.0]),
    cube([5.0, 10.0, -6.0], [12.0, 2.0, 12.0]),
    cube([-4.0, 8.0, 11.0], [8.0, 4.0, 12.0]),
    cube([-7.0, 0.0, -8.0], [4.0, 7.0, 4.0]),
    cube([3.0, 0.0, -8.0], [4.0, 7.0, 4.0]),
    cube([-7.0, 0.0, 5.0], [4.0, 7.0, 4.0]),
    cube([3.0, 0.0, 5.0], [4.0, 7.0, 4.0]),
];
const DINOSAUR: &[Cube] = &[
    cube([-7.0, 8.0, -10.0], [14.0, 12.0, 22.0]),
    cube([-5.0, 17.0, -20.0], [10.0, 7.0, 11.0]),
    cube([-3.0, 19.0, -25.0], [6.0, 3.0, 6.0]),
    cube([-3.0, 0.0, 4.0], [6.0, 8.0, 5.0]),
    cube([-8.0, 0.0, -5.0], [5.0, 8.0, 5.0]),
    cube([3.0, 0.0, -5.0], [5.0, 8.0, 5.0]),
    cube([-4.0, 12.0, 11.0], [8.0, 5.0, 13.0]),
];
const HOUSE: &[Cube] = &[
    cube([-12.0, 0.0, -12.0], [24.0, 16.0, 24.0]),
    cube([-14.0, 16.0, -14.0], [28.0, 3.0, 28.0]),
    cube([-11.0, 19.0, -11.0], [22.0, 6.0, 22.0]),
    cube([-3.0, 0.0, -13.0], [6.0, 10.0, 2.0]),
    cube([-10.0, 6.0, -13.0], [4.0, 5.0, 2.0]),
    cube([6.0, 6.0, -13.0], [4.0, 5.0, 2.0]),
];

pub const PRESETS: [Preset; 10] = [
    Preset { key: "car", name: "Car", about: "A compact block-style car body with wheels and windows. Behaviour is configured separately.", color: [55, 135, 220, 255], accent: [220, 235, 245, 255], cubes: CAR },
    Preset { key: "plane", name: "Plane", about: "A simple airplane starter with fuselage, wings, tail and cockpit.", color: [205, 210, 220, 255], accent: [70, 155, 220, 255], cubes: PLANE },
    Preset { key: "helicopter", name: "Helicopter", about: "A helicopter body, rotor mast, blades and landing skids.", color: [70, 160, 100, 255], accent: [225, 235, 230, 255], cubes: HELICOPTER },
    Preset { key: "boat", name: "Boat", about: "A small boat hull with a deck and mast.", color: [150, 100, 55, 255], accent: [235, 210, 145, 255], cubes: BOAT },
    Preset { key: "train", name: "Train", about: "A chunky locomotive body with cabin and wheel blocks.", color: [190, 65, 55, 255], accent: [230, 210, 160, 255], cubes: TRAIN },
    Preset { key: "rocket", name: "Rocket", about: "A compact space rocket with fins and a nose section.", color: [200, 205, 215, 255], accent: [230, 95, 65, 255], cubes: ROCKET },
    Preset { key: "robot", name: "Robot", about: "A friendly block robot with head, body, arms and legs.", color: [125, 145, 165, 255], accent: [80, 205, 190, 255], cubes: ROBOT },
    Preset { key: "dragon", name: "Dragon", about: "A fantasy creature starter with wings, tail, head and legs.", color: [75, 155, 95, 255], accent: [210, 180, 95, 255], cubes: DRAGON },
    Preset { key: "dinosaur", name: "Dinosaur", about: "A friendly dinosaur starter with head, body, tail and legs.", color: [110, 170, 90, 255], accent: [230, 205, 125, 255], cubes: DINOSAUR },
    Preset { key: "house", name: "House", about: "A compact building model with a pitched roof, door and windows.", color: [170, 120, 75, 255], accent: [220, 190, 120, 255], cubes: HOUSE },
];

pub fn preset(key: &str) -> Option<&'static Preset> {
    PRESETS.iter().find(|p| p.key == key)
}

pub fn geometry_json(namespace: &str, entity_id: &str, key: &str) -> Result<Value, String> {
    let p = preset(key).ok_or_else(|| format!("Unknown model template: {key}"))?;
    let cubes: Vec<Value> = p.cubes.iter().enumerate().map(|(i, c)| {
        json!({
            "origin": c.origin,
            "size": c.size,
            "uv": [((i % 2) * 128) as u32, ((i / 2) * 64) as u32]
        })
    }).collect();
    Ok(json!({
        "format_version": "1.12.0",
        "minecraft:geometry": [{
            "description": {
                "identifier": format!("geometry.{namespace}_{entity_id}"),
                "texture_width": 256,
                "texture_height": 512,
                "visible_bounds_width": 4,
                "visible_bounds_height": 4,
                "visible_bounds_offset": [0, 1, 0]
            },
            "bones": [{
                "name": "root",
                "pivot": [0, 0, 0],
                "cubes": cubes
            }]
        }]
    }))
}

pub fn texture_for(key: &str) -> Pixels {
    let p = preset(key).unwrap_or(&PRESETS[6]);
    let mut px = Pixels::new(256, 512);
    for y in 0..512 {
        for x in 0..256 {
            let tile_x = x / 128;
            let tile_y = y / 64;
            let idx = tile_y * 2 + tile_x;
            let active = idx < p.cubes.len();
            let edge = x % 128 < 2 || x % 128 > 125 || y % 64 < 2 || y % 64 > 61;
            let base = if !active {
                [40, 44, 50, 255]
            } else {
                match (key, idx) {
                    ("car", 2..=5) => [35, 39, 46, 255],
                    ("car", 6..=7) => [215, 230, 235, 255],
                    ("plane", 4) => [70, 145, 205, 255],
                    ("helicopter", 4..=5) => [45, 55, 65, 255],
                    ("train", 3..=6) => [45, 48, 54, 255],
                    ("rocket", 3..=5) => [205, 75, 55, 255],
                    ("robot", 2..=3) => [70, 210, 205, 255],
                    ("house", 1..=3) => [115, 72, 44, 255],
                    ("house", 4..=5) => [100, 175, 210, 255],
                    _ => p.color,
                }
            };
            let color = if edge {
                [20, 24, 30, 255]
            } else if (x + y + idx * 7) % 17 == 0 {
                p.accent
            } else if (x / 4 + y / 4) % 2 == 0 {
                base
            } else {
                shade(base, 0.82)
            };
            px.set(x, y, color);
        }
    }
    px
}

fn shade(c: Rgba, factor: f32) -> Rgba {
    [
        (c[0] as f32 * factor).round() as u8,
        (c[1] as f32 * factor).round() as u8,
        (c[2] as f32 * factor).round() as u8,
        c[3],
    ]
}

/// A crisp pixel-art thumbnail for the model gallery.
pub fn preview_icon(key: &str) -> Pixels {
    let p = preset(key).unwrap_or(&PRESETS[6]);
    let mut img = Pixels::new(32, 32);
    let base = p.color;
    let highlight = p.accent;
    let dark = shade(base, 0.48);
    for y in 0..32 {
        for x in 0..32 {
            img.set(x, y, [25, 29, 35, 0]);
        }
    }
    let (left, right, top, bottom) = match key {
        "plane" => (3, 29, 8, 24),
        "helicopter" => (3, 29, 10, 23),
        "boat" => (4, 28, 11, 25),
        "rocket" => (9, 23, 3, 29),
        "train" => (8, 24, 6, 27),
        "house" => (4, 28, 6, 28),
        "robot" => (7, 25, 4, 29),
        "dragon" | "dinosaur" => (3, 29, 7, 26),
        _ => (4, 28, 9, 25),
    };
    for y in top..=bottom {
        for x in left..=right {
            let body = match key {
                "plane" => (y >= 14 && y <= 18) || ((x >= 13 && x <= 18) && y >= 5 && y <= 27),
                "helicopter" => (y >= 14 && y <= 20 && x >= 9 && x <= 22) || (y >= 12 && y <= 13 && x >= 2 && x <= 29) || (x >= 12 && x <= 19 && y >= 22 && y <= 24),
                "boat" => y >= 17 && x >= 7 && x <= 25 || (x >= 15 && x <= 17 && y >= 7 && y <= 20),
                "rocket" => x >= 12 && x <= 19 && y >= 7 && y <= 25 || (y >= 3 && y <= 11 && x >= 14 && x <= 17),
                "train" => x >= 9 && x <= 23 && y >= 9 && y <= 25 || (y >= 5 && y <= 11 && x >= 12 && x <= 20),
                "robot" => (x >= 11 && x <= 21 && y >= 4 && y <= 13) || (x >= 8 && x <= 24 && y >= 14 && y <= 22) || ((x >= 9 && x <= 13 || x >= 19 && x <= 23) && y >= 23),
                "dragon" => (x >= 9 && x <= 22 && y >= 12 && y <= 20) || (x >= 18 && x <= 26 && y >= 8 && y <= 14) || (x >= 2 && x <= 12 && y >= 9 && y <= 16) || (x >= 5 && x <= 9 && y >= 21 && y <= 25),
                "dinosaur" => (x >= 7 && x <= 21 && y >= 12 && y <= 21) || (x >= 18 && x <= 27 && y >= 8 && y <= 15) || (x >= 5 && x <= 11 && y >= 22 && y <= 27),
                "house" => (x >= 7 && x <= 25 && y >= 15 && y <= 26) || (x >= 3 && x <= 28 && y >= 7 && y <= 16 && ((x + y) % 4 == 0 || y <= 9)),
                _ => y >= 14 && y <= 21 && x >= 5 && x <= 26 || (x >= 10 && x <= 21 && y >= 8 && y <= 14),
            };
            if body {
                img.set(x, y, if x == left || y == top || x == right || y == bottom { dark } else { base });
            }
        }
    }
    for x in (left + 2)..=(right.saturating_sub(2)) {
        if x % 5 == 0 {
            img.set(x, bottom.min(28), highlight);
        }
    }
    img
}

#[derive(Clone, Debug)]
pub struct UserTemplate {
    pub name: String,
    pub geometry_path: PathBuf,
    pub texture_path: Option<PathBuf>,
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
        let name = path.file_name().map(|n| n.to_string_lossy().trim_end_matches(".geo.json").trim_end_matches(".json").replace('_', " ")).unwrap_or_else(|| "My model".into());
        let texture = path.with_extension("png");
        out.push(UserTemplate { name, geometry_path: path, texture_path: texture.is_file().then_some(texture) });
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
    std::fs::write(&target, text).map_err(|e| format!("Could not save your template: {e}"))?;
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
    std::fs::write(model_dir.join(format!("{namespace}_{id}.geo.json")), serde_json::to_vec_pretty(&value).map_err(|e| e.to_string())?)
        .map_err(|e| format!("Could not copy model into the add-on: {e}"))?;
    let tex_dir = addon.rp_dir().join("textures/entity");
    std::fs::create_dir_all(&tex_dir).map_err(|e| e.to_string())?;
    let dest = tex_dir.join(format!("{namespace}_{id}.png"));
    let source_tex = source.with_extension("png");
    if source_tex.is_file() {
        std::fs::copy(source_tex, &dest).map_err(|e| format!("Could not copy template texture: {e}"))?;
    } else {
        std::fs::write(&dest, texture_for("robot").png()).map_err(|e| format!("Could not create model texture: {e}"))?;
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
    std::fs::write(
        model_dir.join(format!("{namespace}_{id}.geo.json")),
        serde_json::to_vec_pretty(&value).map_err(|e| e.to_string())?,
    )
    .map_err(|e| format!("Could not write model geometry: {e}"))?;
    let tex_dir = addon.rp_dir().join("textures/entity");
    std::fs::create_dir_all(&tex_dir).map_err(|e| e.to_string())?;
    std::fs::write(tex_dir.join(format!("{namespace}_{id}.png")), texture_for(key).png())
        .map_err(|e| format!("Could not write model texture: {e}"))?;
    entity.model = "custom".into();
    entity.geometry = geometry_id;
    entity.animate = false;
    Ok(())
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
            assert_eq!(w, 256);
            assert_eq!(h, 512);
            assert_eq!(bones, vec!["root"]);
            let px = texture_for(p.key);
            assert_eq!((px.w, px.h), (256, 512));
            assert_eq!((preview_icon(p.key).w, preview_icon(p.key).h), (32, 32));
        }
    }

    #[test]
    fn imported_templates_are_saved_and_listed_for_reuse() {
        let root = tempfile::tempdir().unwrap();
        let source_dir = tempfile::tempdir().unwrap();
        let source = source_dir.path().join("my_car.geo.json");
        let texture = source_dir.path().join("my_car.png");
        let geometry = geometry_json("sample", "car", "car").unwrap();
        std::fs::write(&source, serde_json::to_vec_pretty(&geometry).unwrap()).unwrap();
        std::fs::write(&texture, texture_for("car").png()).unwrap();

        let saved = save_user_template(root.path(), &source, Some(&texture)).unwrap();
        let templates = list_user_templates(root.path());
        assert_eq!(templates.len(), 1);
        assert_eq!(templates[0].geometry_path, saved);
        assert!(templates[0].texture_path.as_ref().is_some_and(|p| p.is_file()));
    }
}
