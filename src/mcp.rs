//! An MCP server, so an AI (like Claude) can make add-ons with this app.
//! Run `addon-maker --mcp`: it speaks JSON-RPC over stdin and stdout and works
//! on the same workspace folder as the app.

use crate::content::{BlockDef, EntityDef, ItemDef, RecipeDef, RecipeKind};
use crate::project::{Addon, NewAddon, Part, PartDef, Workspace};
use crate::{picker, templates};
use serde_json::{json, Value};
use std::io::{BufRead, Write};
use std::path::PathBuf;

pub const PROTOCOL: &str = "2025-06-18";

pub struct Server {
    pub ws: Workspace,
    pub minecraft: Option<PathBuf>,
    pub author: String,
}

type Out = Result<Value, String>;

fn arg<'a>(a: &'a Value, k: &str) -> Option<&'a str> {
    a.get(k).and_then(|v| v.as_str()).map(str::trim).filter(|s| !s.is_empty())
}

fn need<'a>(a: &'a Value, k: &str) -> Result<&'a str, String> {
    arg(a, k).ok_or_else(|| format!("\"{k}\" is needed."))
}

fn part_of(s: &str) -> Result<Part, String> {
    Ok(match s.to_lowercase().as_str() {
        "item" | "items" => Part::Item,
        "block" | "blocks" => Part::Block,
        "entity" | "entities" | "mob" | "mobs" => Part::Entity,
        "recipe" | "recipes" => Part::Recipe,
        _ => return Err(format!("Unknown part \"{s}\". Use item, block, entity or recipe.")),
    })
}

/// Puts the keys of `settings` over a part's fields. Unknown keys are refused.
fn merge<T: serde::Serialize + serde::de::DeserializeOwned>(def: T, settings: Option<&Value>) -> Result<T, String> {
    let Some(s) = settings else { return Ok(def) };
    let Some(obj) = s.as_object() else { return Err("\"settings\" must be an object.".into()) };
    let mut v = serde_json::to_value(&def).map_err(|e| e.to_string())?;
    let fields = v.as_object_mut().unwrap();
    for (k, x) in obj {
        if !fields.contains_key(k) {
            let known: Vec<&String> = fields.keys().collect();
            return Err(format!("Unknown setting \"{k}\". Known settings: {known:?}"));
        }
        fields.insert(k.clone(), x.clone());
    }
    serde_json::from_value(v).map_err(|e| format!("A setting has the wrong type: {e}"))
}

fn b64(s: &str) -> Result<Vec<u8>, String> {
    let s = s.trim();
    let s = s.split_once("base64,").map(|x| x.1).unwrap_or(s);
    let mut out = vec![];
    let mut buf = 0u32;
    let mut bits = 0;
    for c in s.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' | b'\n' | b'\r' | b' ' => continue,
            _ => return Err("png_base64 isn't valid base64.".into()),
        } as u32;
        buf = (buf << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
            buf &= (1 << bits) - 1;
        }
    }
    Ok(out)
}

fn summary(a: &Addon) -> Value {
    json!({
        "addon": a.slug,
        "name": a.meta.name,
        "namespace": a.meta.namespace,
        "version": a.version_string(),
        "scripts": a.meta.scripts,
        "items": a.meta.items.iter().map(|i| format!("{}:{}", a.meta.namespace, i.id)).collect::<Vec<_>>(),
        "blocks": a.meta.blocks.iter().map(|i| format!("{}:{}", a.meta.namespace, i.id)).collect::<Vec<_>>(),
        "entities": a.meta.entities.iter().map(|i| format!("{}:{}", a.meta.namespace, i.id)).collect::<Vec<_>>(),
        "recipes": a.meta.recipes.iter().map(|i| i.id.clone()).collect::<Vec<_>>(),
    })
}

pub fn tools() -> Value {
    let s = |props: Value, req: &[&str]| json!({ "type": "object", "properties": props, "required": req });
    let addon = json!({ "type": "string", "description": "The add-on's id (\"addon\" from list_addons) or its name." });
    let settings = json!({ "type": "object", "description": "Field values to set, by name. Call get_part or list_templates to see the fields." });
    json!([
        { "name": "list_addons", "description": "Lists every add-on in the workspace with its items, blocks, entities and recipes.", "inputSchema": s(json!({}), &[]) },
        { "name": "list_templates", "description": "Lists what can be made: item templates (with materials), block looks, entity kinds, effects, item groups and the texture library names. Call this before adding parts.", "inputSchema": s(json!({}), &[]) },
        { "name": "create_addon", "description": "Makes a new add-on (a linked behavior pack and resource pack). Returns its id.", "inputSchema": s(json!({ "name": { "type": "string" }, "description": { "type": "string" }, "namespace": { "type": "string", "description": "Prefix for ids, like ruby in ruby:sword. Made from the author or name if left out." } }), &["name"]) },
        { "name": "get_part", "description": "Shows every field of one part, so you can change it with edit_part.", "inputSchema": s(json!({ "addon": addon, "part": { "type": "string", "enum": ["item", "block", "entity", "recipe"] }, "id": { "type": "string" } }), &["addon", "part", "id"]) },
        { "name": "add_item", "description": "Adds an item, starting from a template (sword, mace, spear, pickaxe, helmet, bow, food, ingot, gem, ...) in a material (wood, stone, iron, gold, diamond, netherite, custom; leather or chain for armor). The texture is drawn for you. settings can change any field, like damage, durability, glint, hit_effect, craft and craft_grid.", "inputSchema": s(json!({ "addon": addon, "name": { "type": "string" }, "template": { "type": "string" }, "tier": { "type": "string" }, "id": { "type": "string" }, "settings": settings }), &["addon", "name"]) },
        { "name": "add_block", "description": "Adds a block. look picks a preset and its texture: block, log, glass, leaves, ice, ore, glowing.", "inputSchema": s(json!({ "addon": addon, "name": { "type": "string" }, "look": { "type": "string" }, "id": { "type": "string" }, "settings": settings }), &["addon", "name"]) },
        { "name": "add_entity", "description": "Adds a mob. kind is animal (friendly) or monster (attacks players).", "inputSchema": s(json!({ "addon": addon, "name": { "type": "string" }, "kind": { "type": "string" }, "id": { "type": "string" }, "settings": settings }), &["addon", "name"]) },
        { "name": "add_recipe", "description": "Adds a recipe. kind is shaped, shapeless or furnace. grid is 9 item ids row by row (\"\" for empty); furnace uses grid[0]. Ids without a prefix are Minecraft's, like iron_ingot.", "inputSchema": s(json!({ "addon": addon, "kind": { "type": "string" }, "grid": { "type": "array", "items": { "type": "string" } }, "result": { "type": "string" }, "count": { "type": "integer" } }), &["addon", "kind", "grid", "result"]) },
        { "name": "edit_part", "description": "Changes fields of a part. A new \"id\" in settings renames it.", "inputSchema": s(json!({ "addon": addon, "part": { "type": "string" }, "id": { "type": "string" }, "settings": settings }), &["addon", "part", "id", "settings"]) },
        { "name": "delete_part", "description": "Deletes a part and its files (its textures are kept).", "inputSchema": s(json!({ "addon": addon, "part": { "type": "string" }, "id": { "type": "string" } }), &["addon", "part", "id"]) },
        { "name": "set_texture", "description": "Sets the texture of an item, block or entity: a texture library name (see list_templates) or a png as base64. label picks which texture, like Top, Sides, Bottom or Worn.", "inputSchema": s(json!({ "addon": addon, "part": { "type": "string" }, "id": { "type": "string" }, "library": { "type": "string" }, "png_base64": { "type": "string" }, "label": { "type": "string" } }), &["addon", "part", "id"]) },
        { "name": "add_tick_function", "description": "Adds a function that runs every game tick, with its commands (one per line, no slash).", "inputSchema": s(json!({ "addon": addon, "name": { "type": "string" }, "commands": { "type": "string" } }), &["addon", "name"]) },
        { "name": "set_pack", "description": "Changes the add-on's name, description or version, or turns scripts on or off.", "inputSchema": s(json!({ "addon": addon, "name": { "type": "string" }, "description": { "type": "string" }, "version": { "type": "string", "description": "Like 1.2.0" }, "scripts": { "type": "boolean" } }), &["addon"]) },
        { "name": "check_addon", "description": "Finds problems: broken JSON, missing textures, ids that don't exist.", "inputSchema": s(json!({ "addon": addon }), &["addon"]) },
        { "name": "export_addon", "description": "Exports the add-on as a .mcaddon file and returns its path.", "inputSchema": s(json!({ "addon": addon }), &["addon"]) },
        { "name": "install_addon", "description": "Copies the add-on into Minecraft's development packs for testing, on this computer.", "inputSchema": s(json!({ "addon": addon }), &["addon"]) },
    ])
}

impl Server {
    fn slug(&self, a: &Value) -> Result<String, String> {
        let want = need(a, "addon")?;
        self.ws
            .addons
            .iter()
            .find(|x| x.slug == want)
            .or_else(|| self.ws.addons.iter().find(|x| x.meta.name.eq_ignore_ascii_case(want)))
            .map(|x| x.slug.clone())
            .ok_or_else(|| format!("There's no add-on \"{want}\". Call list_addons."))
    }

    fn addon(&self, slug: &str) -> Result<Addon, String> {
        self.ws.get(slug).cloned().ok_or_else(|| "That add-on no longer exists.".into())
    }

    fn free_id(&self, slug: &str, part: Part, wanted: Option<&str>, name: &str) -> Result<String, String> {
        let a = self.addon(slug)?;
        let base = crate::project::identifier(wanted.unwrap_or(name));
        if wanted.is_some() {
            return Ok(base);
        }
        let mut id = base.clone();
        let mut n = 2;
        while a.meta.id_taken(part, &id, None) {
            id = format!("{base}_{n}");
            n += 1;
        }
        Ok(id)
    }

    fn saved(&mut self, slug: &str, old: Option<&str>, def: PartDef) -> Out {
        let part = def.part();
        let id = self.ws.save_part(slug, old, def)?;
        let a = self.addon(slug)?;
        let full = format!("{}:{id}", a.meta.namespace);
        let mut v = json!({ "saved": full, "part": part.name().to_lowercase(), "id": id });
        if part == Part::Item {
            v["give_command"] = json!(format!("/give @s {full}"));
        }
        if a.meta.scripts {
            v["note"] = json!("This add-on uses scripts.");
        }
        Ok(v)
    }

    pub fn call(&mut self, name: &str, a: &Value) -> Out {
        let _ = self.ws.reload();
        match name {
            "list_addons" => Ok(json!(self.ws.addons.iter().map(summary).collect::<Vec<_>>())),
            "list_templates" => {
                let items: Vec<Value> = templates::TEMPLATES
                    .iter()
                    .map(|t| json!({ "template": t.key, "name": t.name, "group": t.group, "about": t.about, "tiers": templates::tiers_of(t).iter().map(|x| x.key).collect::<Vec<_>>() }))
                    .collect();
                let drawn = ["ingot", "nugget", "gem", "dust", "orb", "coin", "ring", "key", "stick", "wand", "bread", "carrot", "steak", "egg", "pearl", "xp_bottle", "wind_charge", "golden_food"];
                Ok(json!({
                    "item_templates": items,
                    "extra_item_drawings": drawn,
                    "how_to_use_a_drawing": "add_item with template material (or food, or blank) and settings {\"template\": \"gem\"} draws that picture as its texture.",
                    "block_looks": ["block", "log", "glass", "leaves", "ice", "ore", "glowing"],
                    "entity_kinds": ["animal", "monster"],
                    "effects": crate::content::EFFECTS.iter().map(|e| e.0).collect::<Vec<_>>(),
                    "item_groups": crate::content::ITEM_GROUPS.iter().map(|e| e.0).filter(|g| !g.is_empty()).collect::<Vec<_>>(),
                    "item_fields": serde_json::to_value(ItemDef::default()).unwrap(),
                    "texture_library": templates::library().into_iter().map(|x| x.0).collect::<Vec<_>>(),
                }))
            }
            "create_addon" => {
                let form = NewAddon {
                    name: need(a, "name")?.into(),
                    description: arg(a, "description").unwrap_or("").into(),
                    namespace: arg(a, "namespace").map(String::from).unwrap_or_else(|| if self.author.trim().is_empty() { "mod".into() } else { crate::project::identifier(&self.author) }),
                    author: self.author.clone(),
                    folder: None,
                };
                let slug = self.ws.create_addon(&form)?;
                Ok(summary(&self.addon(&slug)?))
            }
            "get_part" => {
                let slug = self.slug(a)?;
                let part = part_of(need(a, "part")?)?;
                let id = need(a, "id")?;
                let def = self.addon(&slug)?.meta.get_part(part, id).ok_or_else(|| format!("No {} \"{id}\".", part.name().to_lowercase()))?;
                let v = match def {
                    PartDef::Item(x) => serde_json::to_value(x),
                    PartDef::Block(x) => serde_json::to_value(x),
                    PartDef::Entity(x) => serde_json::to_value(x),
                    PartDef::Recipe(x) => serde_json::to_value(x),
                };
                v.map_err(|e| e.to_string())
            }
            "add_item" => {
                let slug = self.slug(a)?;
                let name = need(a, "name")?;
                let mut it = match arg(a, "template") {
                    Some(t) if templates::find(t).is_some() => templates::build(t, arg(a, "tier").unwrap_or("iron")),
                    Some(t) => {
                        let mut it = templates::build("material", "");
                        it.template = t.into();
                        it
                    }
                    None => ItemDef::default(),
                };
                it.display_name = name.into();
                it = merge(it, a.get("settings"))?;
                it.id = self.free_id(&slug, Part::Item, arg(a, "id"), name)?;
                self.saved(&slug, None, PartDef::Item(it))
            }
            "add_block" => {
                let slug = self.slug(a)?;
                let name = need(a, "name")?;
                let mut b = picker::block(arg(a, "look").unwrap_or("block"));
                b.display_name = name.into();
                b = merge(b, a.get("settings"))?;
                b.id = self.free_id(&slug, Part::Block, arg(a, "id"), name)?;
                self.saved(&slug, None, PartDef::Block(b))
            }
            "add_entity" => {
                let slug = self.slug(a)?;
                let name = need(a, "name")?;
                let mut x: EntityDef = picker::entity(arg(a, "kind").unwrap_or("animal"));
                x.display_name = name.into();
                x = merge(x, a.get("settings"))?;
                x.id = self.free_id(&slug, Part::Entity, arg(a, "id"), name)?;
                self.saved(&slug, None, PartDef::Entity(x))
            }
            "add_recipe" => {
                let slug = self.slug(a)?;
                let kind = match need(a, "kind")?.to_lowercase().as_str() {
                    "shaped" => RecipeKind::Shaped,
                    "shapeless" => RecipeKind::Shapeless,
                    "furnace" | "smelting" => RecipeKind::Furnace,
                    k => return Err(format!("Unknown recipe kind \"{k}\".")),
                };
                let mut grid: Vec<String> = a.get("grid").and_then(|g| g.as_array()).map(|g| g.iter().map(|x| x.as_str().unwrap_or("").to_string()).collect()).unwrap_or_default();
                grid.resize(9, String::new());
                let count = a.get("count").and_then(|c| c.as_u64()).unwrap_or(1) as u32;
                let r = RecipeDef { id: String::new(), kind, grid, result: need(a, "result")?.into(), count };
                self.saved(&slug, None, PartDef::Recipe(r))
            }
            "edit_part" => {
                let slug = self.slug(a)?;
                let part = part_of(need(a, "part")?)?;
                let id = need(a, "id")?.to_string();
                let def = self.addon(&slug)?.meta.get_part(part, &id).ok_or_else(|| format!("No {} \"{id}\".", part.name().to_lowercase()))?;
                let s = a.get("settings");
                let def = match def {
                    PartDef::Item(x) => PartDef::Item(merge(x, s)?),
                    PartDef::Block(x) => PartDef::Block(merge::<BlockDef>(x, s)?),
                    PartDef::Entity(x) => PartDef::Entity(merge(x, s)?),
                    PartDef::Recipe(x) => PartDef::Recipe(merge(x, s)?),
                };
                self.saved(&slug, Some(&id), def)
            }
            "delete_part" => {
                let slug = self.slug(a)?;
                let part = part_of(need(a, "part")?)?;
                let id = need(a, "id")?;
                if self.addon(&slug)?.meta.get_part(part, id).is_none() {
                    return Err(format!("No {} \"{id}\".", part.name().to_lowercase()));
                }
                self.ws.remove_part(&slug, part, id)?;
                Ok(json!({ "deleted": id }))
            }
            "set_texture" => {
                let slug = self.slug(a)?;
                let part = part_of(need(a, "part")?)?;
                let id = need(a, "id")?;
                let addon = self.addon(&slug)?;
                let def = addon.meta.get_part(part, id).ok_or_else(|| format!("No {} \"{id}\".", part.name().to_lowercase()))?;
                let paths = addon.textures_of(&def);
                let (label, path) = match arg(a, "label") {
                    Some(l) => paths.iter().find(|(x, _)| x.eq_ignore_ascii_case(l)).cloned().ok_or_else(|| format!("No texture \"{l}\". It has: {:?}", paths.iter().map(|p| &p.0).collect::<Vec<_>>()))?,
                    None => paths.first().cloned().ok_or("This part has no texture.")?,
                };
                let png = if let Some(name) = arg(a, "library") {
                    templates::library().into_iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, p)| p.png()).ok_or_else(|| format!("No library texture \"{name}\". See list_templates."))?
                } else {
                    let bytes = b64(need(a, "png_base64")?)?;
                    crate::art::Pixels::from_png(&bytes).ok_or("That isn't a png the app can read (up to 1024 pixels).")?.png()
                };
                std::fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
                std::fs::write(&path, png).map_err(|e| e.to_string())?;
                Ok(json!({ "texture": label, "file": path.display().to_string() }))
            }
            "add_tick_function" => {
                let slug = self.slug(a)?;
                let name = need(a, "name")?;
                self.ws.add_tick_function(&slug, name)?;
                if let Some(cmds) = arg(a, "commands") {
                    let addon = self.addon(&slug)?;
                    let file = addon.bp_dir().join("functions").join(format!("{}.mcfunction", name.trim_end_matches(".mcfunction").to_lowercase().replace(' ', "_")));
                    let text: String = cmds.lines().map(|l| l.trim().trim_start_matches('/')).filter(|l| !l.is_empty()).map(|l| format!("{l}\n")).collect();
                    std::fs::write(file, text).map_err(|e| e.to_string())?;
                }
                Ok(json!({ "added": name }))
            }
            "set_pack" => {
                let slug = self.slug(a)?;
                let mut m = self.addon(&slug)?.meta;
                if let Some(n) = arg(a, "name") {
                    m.name = n.into();
                }
                if let Some(d) = a.get("description").and_then(|d| d.as_str()) {
                    m.description = d.into();
                }
                if let Some(v) = arg(a, "version") {
                    let parts: Vec<u32> = v.split('.').filter_map(|x| x.parse().ok()).collect();
                    if parts.len() != 3 {
                        return Err("version should look like 1.2.0.".into());
                    }
                    m.version = [parts[0], parts[1], parts[2]];
                }
                if let Some(s) = a.get("scripts").and_then(|s| s.as_bool()) {
                    m.scripts = s;
                }
                self.ws.save_settings(&slug, &m)?;
                Ok(summary(&self.addon(&slug)?))
            }
            "check_addon" => {
                let addon = self.addon(&self.slug(a)?)?;
                let list = crate::check::check(&addon);
                Ok(json!(list.iter().map(|i| json!({ "error": i.error, "text": i.text })).collect::<Vec<_>>()))
            }
            "export_addon" => {
                let slug = self.slug(a)?;
                let p = self.ws.export(&slug)?;
                Ok(json!({ "file": p.display().to_string() }))
            }
            "install_addon" => {
                let addon = self.addon(&self.slug(a)?)?;
                let dir = crate::install::find_com_mojang(self.minecraft.as_deref()).ok_or("Minecraft's com.mojang folder wasn't found on this computer. Set it in the app's Settings.")?;
                let (bp, rp) = crate::install::install(&addon, &dir)?;
                Ok(json!({ "behavior_pack": bp.display().to_string(), "resource_pack": rp.display().to_string() }))
            }
            _ => Err(format!("Unknown tool \"{name}\".")),
        }
    }

    /// Answers one JSON-RPC message. None for notifications.
    pub fn handle(&mut self, msg: &Value) -> Option<Value> {
        let id = msg.get("id").cloned();
        let method = msg.get("method").and_then(|m| m.as_str()).unwrap_or("");
        let id = id?;
        let result = match method {
            "initialize" => {
                let want = msg["params"]["protocolVersion"].as_str().unwrap_or(PROTOCOL);
                Ok(json!({
                    "protocolVersion": want,
                    "capabilities": { "tools": {} },
                    "serverInfo": { "name": "addon-maker", "version": env!("CARGO_PKG_VERSION") },
                    "instructions": "Makes Minecraft Bedrock add-ons. Start with list_addons or create_addon, call list_templates to see what can be made, add parts, then check_addon and export_addon."
                }))
            }
            "ping" => Ok(json!({})),
            "tools/list" => Ok(json!({ "tools": tools() })),
            "tools/call" => {
                let name = msg["params"]["name"].as_str().unwrap_or("");
                let args = msg["params"].get("arguments").cloned().unwrap_or(json!({}));
                let r = self.call(name, &args);
                Ok(match r {
                    Ok(v) => json!({ "content": [{ "type": "text", "text": serde_json::to_string_pretty(&v).unwrap_or_default() }], "isError": false }),
                    Err(e) => json!({ "content": [{ "type": "text", "text": e }], "isError": true }),
                })
            }
            _ => Err(json!({ "code": -32601, "message": format!("Unknown method {method}") })),
        };
        Some(match result {
            Ok(r) => json!({ "jsonrpc": "2.0", "id": id, "result": r }),
            Err(e) => json!({ "jsonrpc": "2.0", "id": id, "error": e }),
        })
    }
}

/// Runs the server on stdin and stdout until stdin closes.
pub fn serve(ws: Workspace, minecraft: Option<PathBuf>, author: String) {
    let mut server = Server { ws, minecraft, author };
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let reply = match serde_json::from_str::<Value>(&line) {
            Ok(Value::Array(batch)) => {
                let out: Vec<Value> = batch.iter().filter_map(|m| server.handle(m)).collect();
                (!out.is_empty()).then(|| Value::Array(out))
            }
            Ok(m) => server.handle(&m),
            Err(e) => Some(json!({ "jsonrpc": "2.0", "id": null, "error": { "code": -32700, "message": e.to_string() } })),
        };
        if let Some(r) = reply {
            let _ = writeln!(stdout, "{r}");
            let _ = stdout.flush();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn server() -> (tempfile::TempDir, Server) {
        let (d, ws) = crate::project::tests::ws();
        (d, Server { ws, minecraft: None, author: "Ayub".into() })
    }

    fn call(s: &mut Server, name: &str, args: Value) -> Value {
        let r = s.handle(&json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": args } })).unwrap();
        r["result"].clone()
    }

    #[test]
    fn an_ai_can_make_and_export_an_addon() {
        let (_d, mut s) = server();
        let init = s.handle(&json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize", "params": { "protocolVersion": "2025-06-18" } })).unwrap();
        assert_eq!(init["result"]["serverInfo"]["name"], "addon-maker");
        assert!(s.handle(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" })).is_none());
        let list = s.handle(&json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" })).unwrap();
        assert!(list["result"]["tools"].as_array().unwrap().len() >= 15);

        let r = call(&mut s, "create_addon", json!({ "name": "Ruby Mod" }));
        assert_eq!(r["isError"], false, "{r}");
        let r = call(&mut s, "add_item", json!({ "addon": "Ruby Mod", "name": "Ruby Sword", "template": "sword", "tier": "custom", "settings": { "damage": 9, "hit_effect": "wither" } }));
        assert_eq!(r["isError"], false, "{r}");
        assert!(r["content"][0]["text"].as_str().unwrap().contains("/give @s ayub:ruby_sword"));
        let r = call(&mut s, "add_item", json!({ "addon": "Ruby Mod", "name": "Ruby", "template": "gem" }));
        assert_eq!(r["isError"], false, "{r}");
        let r = call(&mut s, "add_item", json!({ "addon": "Ruby Mod", "name": "Bad", "settings": { "nope": 1 } }));
        assert_eq!(r["isError"], true);
        let r = call(&mut s, "add_block", json!({ "addon": "Ruby Mod", "name": "Ruby Ore", "look": "ore", "settings": { "drop_item": "ayub:ruby" } }));
        assert_eq!(r["isError"], false, "{r}");
        let r = call(&mut s, "add_recipe", json!({ "addon": "Ruby Mod", "kind": "furnace", "grid": ["ayub:ruby_ore"], "result": "ayub:ruby" }));
        assert_eq!(r["isError"], false, "{r}");
        let r = call(&mut s, "set_texture", json!({ "addon": "Ruby Mod", "part": "item", "id": "ruby", "library": "Ruby gem" }));
        assert_eq!(r["isError"], false, "{r}");
        let r = call(&mut s, "edit_part", json!({ "addon": "Ruby Mod", "part": "item", "id": "ruby_sword", "settings": { "glint": true } }));
        assert_eq!(r["isError"], false, "{r}");
        let r = call(&mut s, "add_tick_function", json!({ "addon": "Ruby Mod", "name": "main", "commands": "/say hi" }));
        assert_eq!(r["isError"], false, "{r}");
        let r = call(&mut s, "check_addon", json!({ "addon": "Ruby Mod" }));
        assert_eq!(r["isError"], false, "{r}");
        let r = call(&mut s, "export_addon", json!({ "addon": "Ruby Mod" }));
        assert_eq!(r["isError"], false, "{r}");
        let t = call(&mut s, "list_templates", json!({}));
        assert!(t["content"][0]["text"].as_str().unwrap().contains("mace"));
        assert_eq!(b64("aGk=").unwrap(), b"hi");
    }
}
