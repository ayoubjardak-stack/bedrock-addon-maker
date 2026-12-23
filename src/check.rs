//! Looks over an add-on for mistakes that would stop it working in game.

use crate::content::full_id;
use crate::project::{list_files, parse_json_lenient, read_json, Addon, PartDef, Part};
use std::fs;

#[derive(Clone, Debug, PartialEq)]
pub struct Issue {
    pub error: bool,
    pub text: String,
}

fn err(text: impl Into<String>) -> Issue {
    Issue { error: true, text: text.into() }
}

fn warn(text: impl Into<String>) -> Issue {
    Issue { error: false, text: text.into() }
}

/// Every id this add-on defines, from forms and from its own files.
fn known_ids(a: &Addon) -> Vec<String> {
    let mut ids = a.meta.own_ids();
    for sub in ["items", "blocks"] {
        let dir = a.bp_dir().join(sub);
        for rel in list_files(&dir) {
            if let Some(v) = read_json(&dir.join(rel)) {
                for key in ["minecraft:item", "minecraft:block"] {
                    if let Some(id) = v[key]["description"]["identifier"].as_str() {
                        ids.push(id.to_string());
                    }
                }
            }
        }
    }
    ids
}

pub fn check(a: &Addon) -> Vec<Issue> {
    let mut out = vec![];
    let ns = &a.meta.namespace;
    // JSON files must parse.
    for (label, dir) in [("BP", a.bp_dir()), ("RP", a.rp_dir())] {
        for rel in list_files(&dir) {
            if rel.extension().and_then(|x| x.to_str()) != Some("json") {
                continue;
            }
            let Ok(text) = fs::read_to_string(dir.join(&rel)) else {
                out.push(err(format!("{label}/{} can't be read as text.", rel.display())));
                continue;
            };
            if let Err(e) = parse_json_lenient(&text) {
                out.push(err(format!("{label}/{} isn't valid JSON: {e}", rel.to_string_lossy().replace('\\', "/"))));
            }
        }
    }
    // Manifests.
    let ids = [&a.meta.bp_uuid, &a.meta.bp_module_uuid, &a.meta.rp_uuid, &a.meta.rp_module_uuid];
    for (i, x) in ids.iter().enumerate() {
        if uuid::Uuid::parse_str(x).is_err() {
            out.push(err(format!("The pack id {x} isn't a valid UUID.")));
        }
        if ids[i + 1..].contains(x) {
            out.push(err("Two pack ids are the same. Every UUID in the manifests must be different."));
        }
    }
    if !a.pack_icon().exists() {
        out.push(warn("The behavior pack has no pack_icon.png."));
    }
    if a.meta.scripts && !a.bp_dir().join(&a.meta.script_entry).exists() {
        out.push(err(format!("Scripts are on, but BP/{} is missing.", a.meta.script_entry)));
    }
    for f in a.tick_functions() {
        if !a.bp_dir().join(format!("functions/{f}.mcfunction")).exists() {
            out.push(err(format!("tick.json runs \"{f}\", but functions/{f}.mcfunction is missing.")));
        }
    }
    // Parts.
    let known = known_ids(a);
    let unknown_own = |id: &str| {
        let f = full_id(id);
        f.starts_with(&format!("{ns}:")) && !known.contains(&f)
    };
    for part in Part::ALL {
        for def in a.meta.parts(part) {
            if let Err(e) = def.json(ns) {
                out.push(err(format!("{} {}: {e}", part.name(), def.id())));
            }
            for (label, p) in a.textures_of(&def) {
                if !p.exists() {
                    out.push(warn(format!("{} {} has no {} texture.", part.name(), def.id(), label.to_lowercase())));
                }
            }
            match &def {
                PartDef::Recipe(r) => {
                    for id in r.grid.iter().chain(std::iter::once(&r.result)) {
                        if !id.trim().is_empty() && unknown_own(id) {
                            out.push(err(format!("Recipe {} uses {}, which this add-on doesn't have.", r.id, full_id(id))));
                        }
                    }
                }
                PartDef::Block(b) if b.drops == "item" && unknown_own(&b.drop_item) => {
                    out.push(err(format!("Block {} drops {}, which this add-on doesn't have.", b.id, full_id(&b.drop_item))));
                }
                PartDef::Entity(e) => {
                    for d in &e.drops {
                        if !d.item.trim().is_empty() && unknown_own(&d.item) {
                            out.push(err(format!("Entity {} drops {}, which this add-on doesn't have.", e.id, full_id(&d.item))));
                        }
                    }
                    if e.model == "custom" {
                        let found = list_files(&a.rp_dir().join("models")).iter().any(|rel| {
                            read_json(&a.rp_dir().join("models").join(rel))
                                .map(|v| v.to_string().contains(&format!("\"{}\"", e.geometry)))
                                .unwrap_or(false)
                        });
                        if !found {
                            out.push(err(format!("Entity {} uses the model {}, but no model file has it.", e.id, e.geometry)));
                        }
                    }
                    if e.spawn.enabled && e.spawn.biomes.is_empty() {
                        out.push(warn(format!("Entity {} spawns naturally but no biome is picked, so it can spawn anywhere.", e.id)));
                    }
                }
                _ => {}
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::{RecipeDef, RecipeKind};
    use crate::project::tests::{item, new, ws};

    #[test]
    fn finds_problems() {
        let (_t, mut w) = ws();
        let slug = w.create_addon(&new("Check")).unwrap();
        w.save_part(&slug, None, item("Ruby")).unwrap();
        let a = w.get(&slug).unwrap().clone();
        assert!(check(&a).is_empty(), "{:?}", check(&a));
        let mut grid = vec![String::new(); 9];
        grid[0] = "ayub:ruby".into();
        w.save_part(&slug, None, PartDef::Recipe(RecipeDef { id: "".into(), kind: RecipeKind::Shapeless, grid, result: "ayub:sapphire".into(), count: 1 })).unwrap();
        fs::write(a.bp_dir().join("items/broken.json"), "{ nope").unwrap();
        fs::remove_file(a.rp_dir().join("textures/items/ayub_ruby.png")).unwrap();
        let a = w.get(&slug).unwrap().clone();
        let issues = check(&a);
        let text: Vec<&str> = issues.iter().map(|i| i.text.as_str()).collect();
        assert!(text.iter().any(|t| t.contains("broken.json")), "{text:?}");
        assert!(text.iter().any(|t| t.contains("ayub:sapphire")), "{text:?}");
        assert!(text.iter().any(|t| t.contains("texture")), "{text:?}");
        assert!(!text.iter().any(|t| t.contains("uses ayub:ruby")), "known ids are fine");
    }
}
