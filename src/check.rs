//! Looks over an add-on for mistakes that would stop it working in game.

use crate::content::full_id;
use crate::project::{list_files, parse_json_lenient, read_json, Addon, Part, PartDef};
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

/// Check the manifest's identity fields against the IDs stored in addon.json.
/// This catches hand-edited manifests that are valid JSON but no longer describe
/// the pack that Fire Maker thinks it is building.
fn check_manifest(out: &mut Vec<Issue>, label: &str, path: &std::path::Path, header_uuid: &str, module_uuids: &[&str]) {
    if !path.exists() {
        out.push(err(format!("{label}/manifest.json is missing. Restore it from Pack settings or recreate the pack manifest.")));
        return;
    }
    let Some(manifest) = read_json(path) else {
        // The JSON syntax pass above already reports the parse error.
        return;
    };

    let actual_header = manifest["header"]["uuid"].as_str().unwrap_or("");
    if actual_header.is_empty() {
        out.push(err(format!("{label}/manifest.json has no header UUID. Add a valid UUID to header.uuid.")));
    } else if uuid::Uuid::parse_str(actual_header).is_err() {
        out.push(err(format!("{label}/manifest.json has an invalid header UUID: {actual_header}. Generate a new UUID in Pack settings.")));
    } else if actual_header != header_uuid {
        out.push(err(format!(
            "{label}/manifest.json header UUID does not match this project's saved pack ID. Restore the saved UUID ({header_uuid}) in header.uuid."
        )));
    }

    let Some(modules) = manifest["modules"].as_array() else {
        out.push(err(format!("{label}/manifest.json has no modules array. Add the required data/resource module in Pack settings.")));
        return;
    };

    let mut seen = std::collections::HashSet::new();
    for (index, module) in modules.iter().enumerate() {
        let id = module["uuid"].as_str().unwrap_or("");
        if id.is_empty() {
            out.push(err(format!("{label}/manifest.json module {} has no UUID. Give each module a unique UUID.", index + 1)));
        } else if uuid::Uuid::parse_str(id).is_err() {
            out.push(err(format!("{label}/manifest.json module {} has an invalid UUID ({id}). Generate a valid UUID.", index + 1)));
        } else if !seen.insert(id.to_ascii_lowercase()) {
            out.push(err(format!("{label}/manifest.json repeats module UUID {id}. Every module must have a different UUID.")));
        }
    }

    for expected in module_uuids {
        if !modules.iter().any(|module| module["uuid"].as_str() == Some(expected)) {
            out.push(err(format!("{label}/manifest.json is missing the module UUID saved by this project ({expected}). Restore it or regenerate the manifest from Pack settings.")));
        }
    }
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

    // A manifest can be syntactically valid JSON and still have broken pack IDs.
    let bp_modules: Vec<&str> = if a.meta.scripts { vec![&a.meta.bp_module_uuid, &a.meta.script_module_uuid] } else { vec![&a.meta.bp_module_uuid] };
    check_manifest(&mut out, "BP", &a.bp_dir().join("manifest.json"), &a.meta.bp_uuid, &bp_modules);
    check_manifest(&mut out, "RP", &a.rp_dir().join("manifest.json"), &a.meta.rp_uuid, &[&a.meta.rp_module_uuid]);

    // Saved UUIDs must be valid and distinct, including the optional script module UUID.
    let mut ids = vec![&a.meta.bp_uuid, &a.meta.bp_module_uuid, &a.meta.rp_uuid, &a.meta.rp_module_uuid];
    if a.meta.scripts {
        ids.push(&a.meta.script_module_uuid);
    }
    for (i, x) in ids.iter().enumerate() {
        if uuid::Uuid::parse_str(x).is_err() {
            out.push(err(format!("The pack or module id {x} isn't a valid UUID.")));
        }
        if ids[i + 1..].contains(x) {
            out.push(err("Two pack or module IDs are the same. Every UUID in the manifests must be different."));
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
                // Pointing at the game's own picture is fine: Minecraft has it.
                if !p.exists() && crate::project::game_ref(&def, &label).is_none() {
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
                            read_json(&a.rp_dir().join("models").join(rel)).map(|v| v.to_string().contains(&format!("\"{}\"", e.geometry))).unwrap_or(false)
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
        w.save_part(&slug, None, PartDef::Recipe(RecipeDef { id: "".into(), kind: RecipeKind::Shapeless, grid, result: "ayub:sapphire".into(), count: 1 }))
            .unwrap();
        crate::safety::write_atomic(a.bp_dir().join("items/broken.json"), "{ nope").unwrap();
        fs::remove_file(a.rp_dir().join("textures/items/ayub_ruby.png")).unwrap();
        let a = w.get(&slug).unwrap().clone();
        let issues = check(&a);
        let text: Vec<&str> = issues.iter().map(|i| i.text.as_str()).collect();
        assert!(text.iter().any(|t| t.contains("broken.json")), "{text:?}");
        assert!(text.iter().any(|t| t.contains("ayub:sapphire")), "{text:?}");
        assert!(text.iter().any(|t| t.contains("texture")), "{text:?}");
        assert!(!text.iter().any(|t| t.contains("uses ayub:ruby")), "known ids are fine");
    }

    #[test]
    fn detects_manifest_ids_that_no_longer_match_project_settings() {
        let (_t, mut w) = ws();
        let slug = w.create_addon(&new("Manifest check")).unwrap();
        let a = w.get(&slug).unwrap().clone();
        let path = a.bp_dir().join("manifest.json");
        let mut manifest = read_json(&path).unwrap();
        manifest["header"]["uuid"] = serde_json::Value::String(uuid::Uuid::new_v4().to_string());
        crate::project::write_json(&path, &manifest).unwrap();

        let issues = check(&a);
        assert!(issues.iter().any(|issue| issue.text.contains("header UUID does not match")), "{issues:?}");
    }

    #[test]
    fn detects_duplicate_module_uuids_in_manifest() {
        let (_t, mut w) = ws();
        let slug = w.create_addon(&new("Duplicate module check")).unwrap();
        let a = w.get(&slug).unwrap().clone();
        let path = a.bp_dir().join("manifest.json");
        let mut manifest = read_json(&path).unwrap();
        let module_uuid = manifest["modules"][0]["uuid"].clone();
        manifest["modules"].as_array_mut().unwrap().push(serde_json::json!({
            "type": "data",
            "uuid": module_uuid,
            "version": [1, 0, 0]
        }));
        crate::project::write_json(&path, &manifest).unwrap();

        let issues = check(&a);
        assert!(issues.iter().any(|issue| issue.text.contains("repeats module UUID")), "{issues:?}");
    }
}
