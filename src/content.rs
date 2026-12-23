//! Blocks, entities and recipes: their settings and the Bedrock JSON made from them.

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct BlockDef {
    pub id: String,
    pub display_name: String,
    /// Seconds to break by hand.
    pub destroy_time: f32,
    /// 0 to 15.
    pub light: u32,
    pub category: String,
    /// stone, wood, grass, gravel, glass, metal...
    pub sound: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct EntityDef {
    pub id: String,
    pub display_name: String,
    pub health: u32,
    pub speed: f32,
    pub hostile: bool,
    pub damage: u32,
    /// Spawn egg colours, like "#3fae4c".
    pub egg_base: String,
    pub egg_spots: String,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum RecipeKind {
    Shaped,
    Shapeless,
    Furnace,
}

impl RecipeKind {
    pub fn label(self) -> &'static str {
        match self {
            RecipeKind::Shaped => "Crafting (shaped)",
            RecipeKind::Shapeless => "Crafting (any order)",
            RecipeKind::Furnace => "Furnace",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct RecipeDef {
    pub id: String,
    pub kind: RecipeKind,
    /// 3x3 crafting grid, row by row. Empty string is an empty slot.
    /// Shapeless uses the filled slots in any order; furnace uses slot 0.
    pub grid: Vec<String>,
    pub result: String,
    pub count: u32,
}

/// Turns "diamond" into "minecraft:diamond"; keeps "ayub:ruby" as it is.
pub fn full_id(s: &str) -> String {
    let s = s.trim().to_lowercase().replace(' ', "_");
    if s.is_empty() || s.contains(':') {
        s
    } else {
        format!("minecraft:{s}")
    }
}

pub fn block_json(ns: &str, b: &BlockDef) -> Value {
    let full = format!("{ns}:{}", b.id);
    let mut components = Map::new();
    components.insert("minecraft:destructible_by_mining".into(), json!({ "seconds_to_destroy": b.destroy_time.max(0.0) }));
    components.insert("minecraft:destructible_by_explosion".into(), json!({ "explosion_resistance": (b.destroy_time * 3.0).max(0.5) }));
    components.insert(
        "minecraft:material_instances".into(),
        json!({ "*": { "texture": format!("{ns}_{}", b.id), "render_method": "opaque" } }),
    );
    components.insert("minecraft:geometry".into(), json!("minecraft:geometry.full_block"));
    if b.light > 0 {
        components.insert("minecraft:light_emission".into(), json!(b.light.min(15)));
    }
    json!({
        "format_version": "1.21.40",
        "minecraft:block": {
            "description": {
                "identifier": full,
                "menu_category": { "category": b.category }
            },
            "components": components
        }
    })
}

pub fn entity_behavior_json(ns: &str, e: &EntityDef) -> Value {
    let full = format!("{ns}:{}", e.id);
    let mut c = Map::new();
    c.insert("minecraft:type_family".into(), json!({ "family": [format!("{ns}_{}", e.id), "mob"] }));
    c.insert("minecraft:health".into(), json!({ "value": e.health.max(1), "max": e.health.max(1) }));
    c.insert("minecraft:collision_box".into(), json!({ "width": 0.9, "height": 1.1 }));
    c.insert("minecraft:physics".into(), json!({}));
    c.insert("minecraft:pushable".into(), json!({ "is_pushable": true, "is_pushable_by_piston": true }));
    c.insert("minecraft:breathable".into(), json!({ "total_supply": 15, "suffocate_time": 0 }));
    c.insert("minecraft:movement".into(), json!({ "value": e.speed.clamp(0.0, 1.0) }));
    c.insert("minecraft:movement.basic".into(), json!({}));
    c.insert("minecraft:jump.static".into(), json!({}));
    c.insert("minecraft:navigation.walk".into(), json!({ "can_walk": true, "avoid_water": true, "avoid_damage_blocks": true }));
    c.insert("minecraft:behavior.float".into(), json!({ "priority": 0 }));
    c.insert("minecraft:behavior.random_stroll".into(), json!({ "priority": 6, "speed_multiplier": 1.0 }));
    c.insert("minecraft:behavior.look_at_player".into(), json!({ "priority": 7, "look_distance": 6.0 }));
    c.insert("minecraft:behavior.random_look_around".into(), json!({ "priority": 8 }));
    if e.hostile {
        c.insert("minecraft:attack".into(), json!({ "damage": e.damage.max(1) }));
        c.insert("minecraft:behavior.melee_attack".into(), json!({ "priority": 3, "speed_multiplier": 1.2, "track_target": true }));
        c.insert(
            "minecraft:behavior.nearest_attackable_target".into(),
            json!({
                "priority": 2,
                "must_see": true,
                "entity_types": [{
                    "filters": { "test": "is_family", "subject": "other", "value": "player" },
                    "max_dist": 16
                }]
            }),
        );
        c.insert("minecraft:behavior.hurt_by_target".into(), json!({ "priority": 1 }));
    } else {
        c.insert("minecraft:behavior.panic".into(), json!({ "priority": 1, "speed_multiplier": 1.25 }));
    }
    json!({
        "format_version": "1.21.40",
        "minecraft:entity": {
            "description": {
                "identifier": full,
                "is_spawnable": true,
                "is_summonable": true,
                "is_experimental": false
            },
            "components": c
        }
    })
}

pub fn entity_client_json(ns: &str, e: &EntityDef) -> Value {
    let key = format!("{ns}_{}", e.id);
    json!({
        "format_version": "1.10.0",
        "minecraft:client_entity": {
            "description": {
                "identifier": format!("{ns}:{}", e.id),
                "materials": { "default": "entity_alphatest" },
                "textures": { "default": format!("textures/entity/{key}") },
                "geometry": { "default": format!("geometry.{key}") },
                "animations": {
                    "walk": "animation.quadruped.walk",
                    "look_at_target": "animation.common.look_at_target"
                },
                "scripts": { "animate": ["walk", "look_at_target"] },
                "render_controllers": ["controller.render.default"],
                "spawn_egg": { "base_color": e.egg_base, "overlay_color": e.egg_spots }
            }
        }
    })
}

/// A simple four-legged body that the game's own walk animation can move.
pub fn entity_geometry_json(ns: &str, e: &EntityDef) -> Value {
    let leg = |name: &str, x: f32, z: f32| {
        json!({
            "name": name, "parent": "body", "pivot": [x + 2.0, 6.0, z + 2.0],
            "cubes": [{ "origin": [x, 0.0, z], "size": [4, 6, 4], "uv": [32, 24] }]
        })
    };
    json!({
        "format_version": "1.12.0",
        "minecraft:geometry": [{
            "description": {
                "identifier": format!("geometry.{ns}_{}", e.id),
                "texture_width": 64,
                "texture_height": 64,
                "visible_bounds_width": 2,
                "visible_bounds_height": 2,
                "visible_bounds_offset": [0, 1, 0]
            },
            "bones": [
                { "name": "body", "pivot": [0, 10, 0], "cubes": [{ "origin": [-5, 6, -7], "size": [10, 8, 14], "uv": [0, 0] }] },
                { "name": "head", "parent": "body", "pivot": [0, 12, -7], "cubes": [{ "origin": [-4, 9, -13], "size": [8, 8, 8], "uv": [0, 24] }] },
                leg("leg0", -5.0, 3.0),
                leg("leg1", 1.0, 3.0),
                leg("leg2", -5.0, -7.0),
                leg("leg3", 1.0, -7.0)
            ]
        }]
    })
}

pub fn recipe_json(ns: &str, r: &RecipeDef) -> Result<Value, String> {
    let result = full_id(&r.result);
    if result.is_empty() {
        return Err("Pick what the recipe makes.".into());
    }
    let id = format!("{ns}:{}", r.id);
    let count = r.count.clamp(1, 64);
    let slot = |i: usize| r.grid.get(i).map(|s| full_id(s)).unwrap_or_default();
    match r.kind {
        RecipeKind::Shaped => {
            let filled: Vec<usize> = (0..9).filter(|&i| !slot(i).is_empty()).collect();
            if filled.is_empty() {
                return Err("Put at least one item in the grid.".into());
            }
            let (rows, cols): (Vec<usize>, Vec<usize>) = filled.iter().map(|&i| (i / 3, i % 3)).unzip();
            let (r0, r1) = (*rows.iter().min().unwrap(), *rows.iter().max().unwrap());
            let (c0, c1) = (*cols.iter().min().unwrap(), *cols.iter().max().unwrap());
            let mut letters: Vec<String> = vec![];
            let mut key = Map::new();
            let mut pattern = vec![];
            for row in r0..=r1 {
                let mut line = String::new();
                for col in c0..=c1 {
                    let item = slot(row * 3 + col);
                    if item.is_empty() {
                        line.push(' ');
                        continue;
                    }
                    let n = match letters.iter().position(|l| *l == item) {
                        Some(n) => n,
                        None => {
                            letters.push(item.clone());
                            letters.len() - 1
                        }
                    };
                    let ch = (b'A' + n as u8) as char;
                    key.insert(ch.to_string(), json!({ "item": item }));
                    line.push(ch);
                }
                pattern.push(line);
            }
            Ok(json!({
                "format_version": "1.20.10",
                "minecraft:recipe_shaped": {
                    "description": { "identifier": id },
                    "tags": ["crafting_table"],
                    "pattern": pattern,
                    "key": key,
                    "result": { "item": result, "count": count }
                }
            }))
        }
        RecipeKind::Shapeless => {
            let mut ingredients: Vec<(String, u32)> = vec![];
            for i in 0..9 {
                let item = slot(i);
                if item.is_empty() {
                    continue;
                }
                match ingredients.iter_mut().find(|(n, _)| *n == item) {
                    Some((_, c)) => *c += 1,
                    None => ingredients.push((item, 1)),
                }
            }
            if ingredients.is_empty() {
                return Err("Put at least one item in the grid.".into());
            }
            let list: Vec<Value> = ingredients.iter().map(|(n, c)| json!({ "item": n, "count": c })).collect();
            Ok(json!({
                "format_version": "1.20.10",
                "minecraft:recipe_shapeless": {
                    "description": { "identifier": id },
                    "tags": ["crafting_table"],
                    "ingredients": list,
                    "result": { "item": result, "count": count }
                }
            }))
        }
        RecipeKind::Furnace => {
            let input = slot(0);
            if input.is_empty() {
                return Err("Pick what goes into the furnace.".into());
            }
            Ok(json!({
                "format_version": "1.20.10",
                "minecraft:recipe_furnace": {
                    "description": { "identifier": id },
                    "tags": ["furnace", "blast_furnace"],
                    "input": input,
                    "output": result
                }
            }))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn recipe(kind: RecipeKind, grid: &[&str]) -> RecipeDef {
        let mut g: Vec<String> = grid.iter().map(|s| s.to_string()).collect();
        g.resize(9, String::new());
        RecipeDef { id: "r".into(), kind, grid: g, result: "ayub:ruby_sword".into(), count: 1 }
    }

    #[test]
    fn shaped_pattern_is_trimmed_and_keyed() {
        let r = recipe(RecipeKind::Shaped, &["", "ayub:ruby", "", "", "ayub:ruby", "", "", "stick", ""]);
        let v = recipe_json("ayub", &r).unwrap();
        let s = &v["minecraft:recipe_shaped"];
        assert_eq!(s["pattern"], json!(["A", "A", "B"]));
        assert_eq!(s["key"]["A"]["item"], "ayub:ruby");
        assert_eq!(s["key"]["B"]["item"], "minecraft:stick");
        assert_eq!(s["result"]["item"], "ayub:ruby_sword");
    }

    #[test]
    fn shapeless_counts_and_furnace() {
        let r = recipe(RecipeKind::Shapeless, &["iron_ingot", "iron_ingot", "", "coal"]);
        let v = recipe_json("ayub", &r).unwrap();
        assert_eq!(v["minecraft:recipe_shapeless"]["ingredients"][0], json!({ "item": "minecraft:iron_ingot", "count": 2 }));
        let f = recipe(RecipeKind::Furnace, &["ayub:raw_ruby"]);
        let v = recipe_json("ayub", &f).unwrap();
        assert_eq!(v["minecraft:recipe_furnace"]["input"], "ayub:raw_ruby");
        assert!(recipe_json("ayub", &recipe(RecipeKind::Shaped, &[])).is_err());
    }

    #[test]
    fn entity_and_block_json() {
        let e = EntityDef {
            id: "ruby_golem".into(),
            display_name: "Ruby Golem".into(),
            health: 30,
            speed: 0.25,
            hostile: true,
            damage: 4,
            egg_base: "#aa0000".into(),
            egg_spots: "#ffffff".into(),
        };
        let b = entity_behavior_json("ayub", &e);
        assert_eq!(b["minecraft:entity"]["description"]["identifier"], "ayub:ruby_golem");
        assert!(b["minecraft:entity"]["components"]["minecraft:behavior.melee_attack"].is_object());
        let g = entity_geometry_json("ayub", &e);
        assert_eq!(g["minecraft:geometry"][0]["bones"].as_array().unwrap().len(), 6);
        assert_eq!(entity_client_json("ayub", &e)["minecraft:client_entity"]["description"]["geometry"]["default"], "geometry.ayub_ruby_golem");
        let bl = BlockDef { id: "ruby_block".into(), display_name: "Ruby Block".into(), destroy_time: 3.0, light: 7, category: "construction".into(), sound: "stone".into() };
        let j = block_json("ayub", &bl);
        assert_eq!(j["minecraft:block"]["components"]["minecraft:light_emission"], 7);
        assert_eq!(j["minecraft:block"]["components"]["minecraft:material_instances"]["*"]["texture"], "ayub_ruby_block");
    }
}
