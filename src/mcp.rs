//! An MCP server, so an AI (like Claude) can make add-ons with this app.
//! Run `fire-maker --mcp`: it speaks JSON-RPC over stdin and stdout and works
//! on the same workspace folder as the app.

use crate::content::{BlockDef, EntityDef, ItemDef, RecipeDef, RecipeKind};
use crate::project::{Addon, NewAddon, Part, PartDef, Workspace};
use crate::{picker, templates};
use serde_json::{json, Value};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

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

pub(crate) fn b64(s: &str) -> Result<Vec<u8>, String> {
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

fn url_component(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn github_name(s: &str, label: &str) -> Result<String, String> {
    if s.is_empty() || s.len() > 100 || !s.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.')) || s == "." || s == ".." {
        return Err(format!("Invalid GitHub {label}."));
    }
    Ok(s.to_string())
}

fn github_ref(s: &str) -> Result<String, String> {
    if s.is_empty()
        || s.len() > 200
        || s.starts_with('/')
        || s.contains("..")
        || !s.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'/'))
    {
        return Err("Invalid GitHub branch or tag name.".into());
    }
    Ok(s.to_string())
}

/// GitHub's public REST API is called on a separate thread so synchronous MCP tools
/// can safely use it even when the embedded agent is running inside Tokio.
fn github_get(url: String) -> Result<Value, String> {
    std::thread::spawn(move || {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())?;
        rt.block_on(async move {
            let client = reqwest::Client::builder()
                .user_agent(concat!("FireMaker/", env!("CARGO_PKG_VERSION")))
                .timeout(std::time::Duration::from_secs(20))
                .build()
                .map_err(|e| e.to_string())?;
            let response = client
                .get(url)
                .header("Accept", "application/vnd.github+json")
                .header("X-GitHub-Api-Version", "2022-11-28")
                .send()
                .await
                .map_err(|_| "Couldn't reach GitHub. Check your internet connection.".to_string())?;
            let status = response.status();
            let bytes = response.bytes().await.map_err(|e| e.to_string())?;
            if bytes.len() > 2 * 1024 * 1024 {
                return Err("GitHub response was too large (2 MB limit).".into());
            }
            if !status.is_success() {
                let detail: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
                let message = detail["message"].as_str().unwrap_or("No additional details.");
                return Err(match status.as_u16() {
                    401 | 403 => format!("GitHub denied this request or its public API rate limit was reached: {message}"),
                    404 => format!("GitHub repository or file was not found: {message}"),
                    code => format!("GitHub returned HTTP {code}: {message}"),
                });
            }
            serde_json::from_slice(&bytes).map_err(|e| format!("GitHub returned invalid JSON: {e}"))
        })
    })
    .join()
    .map_err(|_| "The GitHub request thread stopped unexpectedly.".to_string())?
}

/// A picture as a palette and rows of characters, small enough for the AI to read and edit.
fn texture_text(px: &crate::art::Pixels) -> Result<Value, String> {
    if px.w > 64 || px.h > 64 {
        return Err(format!("This texture is {}x{}; read_texture handles up to 64x64.", px.w, px.h));
    }
    const KEYS: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ";
    let mut palette: Vec<[u8; 4]> = vec![];
    let mut rows = vec![];
    for y in 0..px.h {
        let mut row = String::with_capacity(px.w);
        for x in 0..px.w {
            let c = px.get(x, y);
            if c[3] == 0 {
                row.push('.');
                continue;
            }
            let i = match palette.iter().position(|p| *p == c) {
                Some(i) => i,
                None => {
                    palette.push(c);
                    palette.len() - 1
                }
            };
            if i >= KEYS.len() {
                return Err("This texture has more than 62 colours, too many to show as text.".into());
            }
            row.push(KEYS[i] as char);
        }
        rows.push(row);
    }
    let palette: Vec<String> = palette.iter().map(|c| format!("#{:02x}{:02x}{:02x}{:02x}", c[0], c[1], c[2], c[3])).collect();
    Ok(json!({ "width": px.w, "height": px.h, "palette": palette, "rows": rows }))
}

/// How an add-on's packs are put together, for inspect_addon.
fn inspect(addon: &crate::project::Addon) -> Value {
    let read = |p: PathBuf| crate::project::read_json(&p);
    let bp = read(addon.bp_dir().join("manifest.json"));
    let rp = read(addon.rp_dir().join("manifest.json"));
    let uuid = |m: &Option<Value>| m.as_ref().and_then(|m| m["header"]["uuid"].as_str().map(str::to_string));
    let rp_uuid = uuid(&rp);
    let summary = |m: &Option<Value>| match m {
        None => json!({ "manifest": "missing or not valid JSON" }),
        Some(m) => json!({
            "name": m["header"]["name"],
            "uuid": m["header"]["uuid"],
            "version": m["header"]["version"],
            "min_engine_version": m["header"]["min_engine_version"],
            "modules": m["modules"].as_array().map(|v| v.iter().map(|x| json!({ "type": x["type"], "uuid": x["uuid"], "entry": x["entry"] })).collect::<Vec<_>>()),
            "dependencies": m["dependencies"],
        }),
    };
    let points_at_rp = bp
        .as_ref()
        .and_then(|m| m["dependencies"].as_array())
        .is_some_and(|deps| deps.iter().any(|d| d["uuid"].as_str().is_some() && d["uuid"].as_str() == rp_uuid.as_deref()));
    let scripts: Vec<Value> = bp
        .as_ref()
        .and_then(|m| m["dependencies"].as_array())
        .map(|deps| deps.iter().filter(|d| d["module_name"].is_string()).map(|d| json!({ "module": d["module_name"], "version": d["version"] })).collect())
        .unwrap_or_default();
    let count = |dir: PathBuf| {
        let mut out = serde_json::Map::new();
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for e in rd.flatten() {
                if e.path().is_dir() {
                    let n = walkdir_count(&e.path());
                    out.insert(e.file_name().to_string_lossy().into_owned(), json!(n));
                }
            }
        }
        Value::Object(out)
    };
    let issues = crate::check::check(addon);
    json!({
        "behavior_pack": summary(&bp),
        "resource_pack": summary(&rp),
        "behavior_pack_uses_resource_pack": points_at_rp,
        "script_modules": scripts,
        "behavior_pack_folders": count(addon.bp_dir()),
        "resource_pack_folders": count(addon.rp_dir()),
        "parts": { "items": addon.meta.items.len(), "blocks": addon.meta.blocks.len(), "entities": addon.meta.entities.len(), "recipes": addon.meta.recipes.len() },
        "problems": issues.iter().map(|i| json!({ "error": i.error, "text": i.text })).collect::<Vec<_>>(),
    })
}

fn walkdir_count(dir: &Path) -> usize {
    let mut n = 0;
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        if let Ok(rd) = std::fs::read_dir(&d) {
            for e in rd.flatten() {
                let p = e.path();
                if p.is_dir() {
                    if stack.len() < 10_000 {
                        stack.push(p);
                    }
                } else {
                    n += 1;
                }
            }
        }
    }
    n
}

fn repo_args(a: &Value) -> Result<(String, String), String> {
    Ok((github_name(need(a, "owner")?, "owner")?, github_name(need(a, "repo")?, "repository name")?))
}

fn safe_pack_relative(path: &str) -> Result<PathBuf, String> {
    if path.trim().is_empty() || path.contains('\\') || path.starts_with('/') || path.contains('\0') {
        return Err("Give a pack-relative path such as scripts/main.js. Absolute paths and backslashes are not allowed.".into());
    }
    let mut out = PathBuf::new();
    for part in path.split('/') {
        if part.is_empty() || part == "." || part == ".." || part.contains(':') {
            return Err("The file path must stay inside BP or RP; empty, dot, parent and drive segments are not allowed.".into());
        }
        out.push(part);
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

        { "name": "list_pack_files", "description": "Lists files inside an add-on's BP or RP pack. Use this to inspect the real project before editing it.", "inputSchema": s(json!({ "addon": addon, "pack": { "type": "string", "enum": ["BP", "RP"] } }), &["addon", "pack"]) },
        { "name": "read_pack_file", "description": "Reads a text file from BP or RP. Use it to inspect scripts, manifests, loot tables, spawn rules, models, animations, render controllers, functions, language files and other pack resources.", "inputSchema": s(json!({ "addon": addon, "pack": { "type": "string", "enum": ["BP", "RP"] }, "path": { "type": "string", "description": "Path relative to the selected pack, e.g. scripts/main.js or items/ruby_sword.json." } }), &["addon", "pack", "path"]) },
        { "name": "write_pack_file", "description": "Creates or updates a text file inside BP or RP. Supports JSON, JavaScript, mcfunction, language, material, properties and text files. Existing files are backed up automatically before being overwritten. Never writes outside the add-on's selected pack.", "inputSchema": s(json!({ "addon": addon, "pack": { "type": "string", "enum": ["BP", "RP"] }, "path": { "type": "string" }, "content": { "type": "string" } }), &["addon", "pack", "path", "content"]) },
        { "name": "github_search_repositories", "description": "Searches public GitHub repositories for Minecraft Bedrock add-on examples, Script API references, tools and community projects. Read-only; no GitHub token is required.", "inputSchema": s(json!({ "query": { "type": "string" }, "limit": { "type": "integer", "minimum": 1, "maximum": 10 } }), &["query"]) },
        { "name": "github_list_repo_tree", "description": "Lists the files in a public GitHub repository, optionally at a branch or tag. Use this to find relevant examples before reading files.", "inputSchema": s(json!({ "owner": { "type": "string" }, "repo": { "type": "string" }, "ref": { "type": "string", "description": "Optional branch, tag or commit; the default branch is used when omitted." } }), &["owner", "repo"]) },
        { "name": "github_read_repo_file", "description": "Reads a text file from a public GitHub repository. Use this for source examples and documentation. The tool is read-only and limits each file to 200 KB.", "inputSchema": s(json!({ "owner": { "type": "string" }, "repo": { "type": "string" }, "path": { "type": "string" }, "ref": { "type": "string" } }), &["owner", "repo", "path"]) },
        { "name": "check_addon", "description": "Finds problems: broken JSON, missing textures, ids that don't exist.", "inputSchema": s(json!({ "addon": addon }), &["addon"]) },
        { "name": "inspect_addon", "description": "Shows how the add-on's two packs fit together: names, UUIDs, versions, minimum game version, dependencies (and whether the behavior pack really points at the resource pack), Script API modules, how many files each folder holds, and the checker's findings. Use it to understand a project and to diagnose dependency or manifest problems.", "inputSchema": s(json!({ "addon": addon }), &["addon"]) },
        { "name": "read_texture", "description": "Reads a texture of an item, block or entity as pixels, so you can change it and save it back with set_texture (png_base64). Returns width, height, a palette of #rrggbbaa colours and one string per row where each character is a palette index (0-9 then a-z then A-Z, '.' for fully clear). Textures up to 64x64.", "inputSchema": s(json!({ "addon": addon, "part": { "type": "string" }, "id": { "type": "string" }, "label": { "type": "string" } }), &["addon", "part", "id"]) },
        { "name": "export_addon", "description": "Exports the add-on as a .mcaddon file and returns its path.", "inputSchema": s(json!({ "addon": addon }), &["addon"]) },
        { "name": "install_addon", "description": "Copies the add-on into Minecraft's development packs for testing, on this computer.", "inputSchema": s(json!({ "addon": addon }), &["addon"]) },
    ])
}

/// Capabilities granted specifically to the in-app AI agent.
/// Public GitHub access and higher-impact actions are opt-in in Settings.
#[derive(Clone, Default)]
pub struct ToolAccess {
    pub github_read: bool,
    pub delete_parts: bool,
    pub export: bool,
    pub install: bool,
}

pub fn tools_for_access(access: &ToolAccess) -> Value {
    let Value::Array(all) = tools() else { return json!([]) };
    let visible: Vec<Value> = all
        .into_iter()
        .filter(|t| {
            let name = t["name"].as_str().unwrap_or("");
            match name {
                "delete_part" => access.delete_parts,
                "export_addon" => access.export,
                "install_addon" => access.install,
                "github_search_repositories" | "github_list_repo_tree" | "github_read_repo_file" => access.github_read,
                _ => true,
            }
        })
        .collect();
    json!(visible)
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

    /// Before an AI tool changes an add-on, keep a copy, at most one every two minutes so a
    /// run of many small changes makes one backup.
    fn backup_before_change(&self, name: &str, a: &Value) {
        const CHANGES: [&str; 9] =
            ["add_item", "add_block", "add_entity", "add_recipe", "edit_part", "set_texture", "add_tick_function", "set_pack", "write_pack_file"];
        if !CHANGES.contains(&name) {
            return;
        }
        let Ok(slug) = self.slug(a) else { return };
        let Some(addon) = self.ws.get(&slug) else { return };
        let recent = crate::safety::list_backups(&self.ws.root, &slug).first().is_some_and(|b| crate::project::now_secs().saturating_sub(b.when) < 120);
        if !recent {
            let _ = crate::safety::backup(&self.ws.root, &addon.dir, &slug, "before AI change");
        }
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

    fn pack_file_path(&self, slug: &str, pack: &str, relative: &str, create_parent: bool) -> Result<(Addon, PathBuf, PathBuf), String> {
        let pack = match pack {
            "BP" | "bp" | "behavior" | "behavior_pack" => "BP",
            "RP" | "rp" | "resource" | "resource_pack" => "RP",
            _ => return Err("Pack must be BP (Behavior Pack) or RP (Resource Pack).".into()),
        };
        let rel = safe_pack_relative(relative)?;
        let addon = self.addon(slug)?;
        let pack_dir = addon.dir.join(pack);
        let pack_meta = std::fs::symlink_metadata(&pack_dir).map_err(|e| format!("Couldn't open {pack}: {e}"))?;
        if pack_meta.file_type().is_symlink() || !pack_meta.is_dir() {
            return Err("The selected pack folder must be a real directory, not a symlink.".into());
        }
        let root = std::fs::canonicalize(&pack_dir).map_err(|e| format!("Couldn't open {pack}: {e}"))?;
        let target = root.join(&rel);

        let parent_rel = rel.parent().unwrap_or_else(|| std::path::Path::new(""));
        let mut parent = root.clone();
        for component in parent_rel.components() {
            let std::path::Component::Normal(name) = component else {
                return Err("Invalid pack file path.".into());
            };
            parent.push(name);
            if parent.exists() {
                let meta = std::fs::symlink_metadata(&parent).map_err(|e| e.to_string())?;
                if meta.file_type().is_symlink() || !meta.is_dir() {
                    return Err("Pack paths cannot pass through symlinks or non-directory files.".into());
                }
            } else if create_parent {
                std::fs::create_dir(&parent).map_err(|e| format!("Couldn't create pack folder: {e}"))?;
            } else {
                return Err("That folder does not exist in the pack.".into());
            }
        }
        let parent_real = std::fs::canonicalize(&parent).map_err(|e| e.to_string())?;
        if !parent_real.starts_with(&root) {
            return Err("The requested path resolves outside the selected pack.".into());
        }
        match std::fs::symlink_metadata(&target) {
            Ok(meta) => {
                if meta.file_type().is_symlink() || !meta.is_file() {
                    return Err("The requested path is not a regular file (symlinks are not allowed).".into());
                }
                let actual = std::fs::canonicalize(&target).map_err(|e| e.to_string())?;
                if !actual.starts_with(&root) {
                    return Err("The requested file resolves outside the selected pack.".into());
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound && create_parent => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err("That file does not exist.".into()),
            Err(e) => return Err(e.to_string()),
        }
        Ok((addon, root, target))
    }

    pub fn call_with_access(&mut self, name: &str, a: &Value, access: &ToolAccess) -> Out {
        if name == "delete_part" && !access.delete_parts {
            return Err("AI access to deleting add-on parts is disabled. Enable it in Settings > AI helper if you really need it.".into());
        }
        if name == "export_addon" && !access.export {
            return Err("AI access to exporting add-ons is disabled. Enable it in Settings > AI helper to allow this.".into());
        }
        if name == "install_addon" && !access.install {
            return Err("AI access to installing add-ons in Minecraft is disabled. Enable it in Settings > AI helper to allow this.".into());
        }
        if name.starts_with("github_") && !access.github_read {
            return Err("Public GitHub research is disabled. Enable it in Settings > AI helper to allow read-only GitHub access.".into());
        }
        self.call(name, a)
    }

    pub fn call(&mut self, name: &str, a: &Value) -> Out {
        let _ = self.ws.reload();
        self.backup_before_change(name, a);
        match name {
            "list_addons" => Ok(json!(self.ws.addons.iter().map(summary).collect::<Vec<_>>())),
            "list_templates" => {
                let items: Vec<Value> = templates::TEMPLATES
                    .iter()
                    .map(|t| json!({ "template": t.key, "name": t.name, "group": t.group, "about": t.about, "tiers": templates::tiers_of(t).iter().map(|x| x.key).collect::<Vec<_>>() }))
                    .collect();
                let drawn = [
                    "ingot",
                    "nugget",
                    "gem",
                    "dust",
                    "orb",
                    "coin",
                    "ring",
                    "key",
                    "stick",
                    "wand",
                    "bread",
                    "carrot",
                    "steak",
                    "egg",
                    "pearl",
                    "xp_bottle",
                    "wind_charge",
                    "golden_food",
                ];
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
                    namespace: arg(a, "namespace").map(String::from).unwrap_or_else(|| {
                        if self.author.trim().is_empty() {
                            "mod".into()
                        } else {
                            crate::project::identifier(&self.author)
                        }
                    }),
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
                let mut grid: Vec<String> =
                    a.get("grid").and_then(|g| g.as_array()).map(|g| g.iter().map(|x| x.as_str().unwrap_or("").to_string()).collect()).unwrap_or_default();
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
                    Some(l) => paths
                        .iter()
                        .find(|(x, _)| x.eq_ignore_ascii_case(l))
                        .cloned()
                        .ok_or_else(|| format!("No texture \"{l}\". It has: {:?}", paths.iter().map(|p| &p.0).collect::<Vec<_>>()))?,
                    None => paths.first().cloned().ok_or("This part has no texture.")?,
                };
                let png = if let Some(name) = arg(a, "library") {
                    templates::library()
                        .into_iter()
                        .find(|(n, _)| n.eq_ignore_ascii_case(name))
                        .map(|(_, p)| p.png())
                        .ok_or_else(|| format!("No library texture \"{name}\". See list_templates."))?
                } else {
                    let bytes = b64(need(a, "png_base64")?)?;
                    crate::art::Pixels::from_png(&bytes).ok_or("That isn't a png the app can read (up to 1024 pixels).")?.png()
                };
                std::fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
                crate::safety::write_atomic(&path, png).map_err(|e| e.to_string())?;
                // It has a picture of its own now, so it stops pointing at the game's.
                if crate::project::game_ref(&def, &label).is_some() {
                    let mut def = def.clone();
                    crate::project::clear_game_ref(&mut def, &label);
                    self.ws.save_part(&slug, Some(id), def)?;
                }
                Ok(json!({ "texture": label, "file": path.display().to_string() }))
            }
            "add_tick_function" => {
                let slug = self.slug(a)?;
                let name = need(a, "name")?;
                self.ws.add_tick_function(&slug, name)?;
                if let Some(cmds) = arg(a, "commands") {
                    let addon = self.addon(&slug)?;
                    let file =
                        addon.bp_dir().join("functions").join(format!("{}.mcfunction", name.trim_end_matches(".mcfunction").to_lowercase().replace(' ', "_")));
                    let text: String = cmds.lines().map(|l| l.trim().trim_start_matches('/')).filter(|l| !l.is_empty()).map(|l| format!("{l}\n")).collect();
                    crate::safety::write_atomic(file, text).map_err(|e| e.to_string())?;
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

            "list_pack_files" => {
                let slug = self.slug(a)?;
                let addon = self.addon(&slug)?;
                let pack = match need(a, "pack")? {
                    "BP" | "bp" | "behavior" | "behavior_pack" => "BP",
                    "RP" | "rp" | "resource" | "resource_pack" => "RP",
                    _ => return Err("Pack must be BP or RP.".into()),
                };
                let files = crate::project::list_files(&addon.dir.join(pack));
                let result: Vec<String> = files.iter().take(500).map(|p| p.to_string_lossy().replace('\\', "/")).collect();
                Ok(json!({ "pack": pack, "files": result, "total": files.len(), "truncated": files.len() > 500 }))
            }
            "read_pack_file" => {
                let slug = self.slug(a)?;
                let pack = need(a, "pack")?;
                let relative = need(a, "path")?;
                let (_addon, _root, path) = self.pack_file_path(&slug, pack, relative, false)?;
                let meta = std::fs::metadata(&path).map_err(|e| e.to_string())?;
                if meta.len() > 1024 * 1024 {
                    return Err("That file is larger than the 1 MB text-read limit.".into());
                }
                let content = std::fs::read_to_string(&path).map_err(|_| "That file is not valid UTF-8 text.".to_string())?;
                Ok(json!({ "path": relative, "content": content, "bytes": meta.len() }))
            }
            "write_pack_file" => {
                let slug = self.slug(a)?;
                let pack = need(a, "pack")?;
                let relative = need(a, "path")?;
                let content = a.get("content").and_then(Value::as_str).ok_or("\"content\" must be text.")?;
                if content.len() > 1024 * 1024 {
                    return Err("Pack files are limited to 1 MB per write.".into());
                }
                let ext = relative.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
                if !["json", "js", "mcfunction", "lang", "txt", "material", "properties", "molang"].contains(&ext.as_str()) {
                    return Err("Only text pack files are supported (.json, .js, .mcfunction, .lang, .txt, .material, .properties, .molang).".into());
                }
                // A broken JSON file would stop the pack from loading in the game.
                if ext == "json" {
                    if let Err(e) = crate::project::parse_json_lenient(content) {
                        return Err(format!("That isn't valid JSON ({e}), so nothing was written. Fix it and try again."));
                    }
                }
                let (addon, _root, path) = self.pack_file_path(&slug, pack, relative, true)?;
                let existed = path.exists();
                let backup = if existed {
                    let pack_name = if pack.eq_ignore_ascii_case("rp") || pack.to_ascii_lowercase().contains("resource") { "RP" } else { "BP" };
                    let rel = safe_pack_relative(relative)?;
                    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
                    let mut backup = addon.dir.join(".firemaker-agent-backups").join(pack_name).join(rel);
                    let file_name = backup.file_name().unwrap_or_default().to_string_lossy().to_string();
                    backup.set_file_name(format!("{file_name}.{stamp}.bak"));
                    if let Some(parent) = backup.parent() {
                        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                    }
                    std::fs::copy(&path, &backup).map_err(|e| format!("Couldn't back up the existing file: {e}"))?;
                    Some(backup.display().to_string())
                } else {
                    None
                };
                crate::safety::write_atomic(&path, content).map_err(|e| e.to_string())?;
                Ok(json!({ "written": path.display().to_string(), "created": !existed, "backup": backup }))
            }
            "github_search_repositories" => {
                let query = need(a, "query")?;
                if query.len() > 180 {
                    return Err("GitHub search queries are limited to 180 characters.".into());
                }
                let limit = a.get("limit").and_then(Value::as_u64).unwrap_or(5).clamp(1, 10);
                let url = format!("https://api.github.com/search/repositories?q={}&per_page={limit}&sort=updated", url_component(query));
                let result = github_get(url)?;
                let repos: Vec<Value> = result["items"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .take(limit as usize)
                    .map(|r| {
                        json!({
                            "full_name": r["full_name"],
                            "description": r["description"],
                            "html_url": r["html_url"],
                            "default_branch": r["default_branch"],
                            "language": r["language"],
                            "stars": r["stargazers_count"]
                        })
                    })
                    .collect();
                Ok(json!({ "repositories": repos, "total_count": result["total_count"] }))
            }
            "github_list_repo_tree" => {
                let (owner, repo) = repo_args(a)?;
                let branch = match arg(a, "ref") {
                    Some(r) => github_ref(r)?,
                    None => {
                        let meta = github_get(format!("https://api.github.com/repos/{owner}/{repo}"))?;
                        github_ref(meta["default_branch"].as_str().ok_or("GitHub did not return a default branch.")?)?
                    }
                };
                let tree = github_get(format!("https://api.github.com/repos/{owner}/{repo}/git/trees/{}?recursive=1", url_component(&branch)))?;
                let entries: Vec<Value> = tree["tree"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|x| x["type"] == "blob")
                    .take(300)
                    .map(|x| {
                        json!({
                            "path": x["path"], "size": x["size"]
                        })
                    })
                    .collect();
                Ok(
                    json!({ "repository": format!("{owner}/{repo}"), "ref": branch, "files": entries, "truncated": tree["truncated"].as_bool().unwrap_or(false) || tree["tree"].as_array().is_some_and(|a| a.len() > 300) }),
                )
            }
            "github_read_repo_file" => {
                let (owner, repo) = repo_args(a)?;
                let raw_path = need(a, "path")?;
                let _ = safe_pack_relative(raw_path)?;
                let encoded_path = raw_path.split('/').map(url_component).collect::<Vec<_>>().join("/");
                let url = match arg(a, "ref") {
                    Some(r) => format!("https://api.github.com/repos/{owner}/{repo}/contents/{encoded_path}?ref={}", url_component(&github_ref(r)?)),
                    None => format!("https://api.github.com/repos/{owner}/{repo}/contents/{encoded_path}"),
                };
                let file = github_get(url)?;
                if file["type"] != "file" || file["encoding"] != "base64" {
                    return Err("That GitHub path is not a regular base64-encoded text file.".into());
                }
                let encoded = file["content"].as_str().ok_or("GitHub returned no file content.")?;
                let bytes = b64(encoded)?;
                if bytes.len() > 200 * 1024 {
                    return Err("GitHub file is larger than the 200 KB read limit.".into());
                }
                let content = String::from_utf8(bytes).map_err(|_| "That GitHub file is not UTF-8 text.".to_string())?;
                Ok(json!({ "repository": format!("{owner}/{repo}"), "path": raw_path, "ref": file["html_url"], "content": content }))
            }
            "inspect_addon" => {
                let addon = self.addon(&self.slug(a)?)?;
                Ok(inspect(&addon))
            }
            "read_texture" => {
                let addon = self.addon(&self.slug(a)?)?;
                let part = part_of(need(a, "part")?)?;
                let id = need(a, "id")?;
                let def = addon.meta.get_part(part, id).ok_or_else(|| format!("No {} \"{id}\".", part.name().to_lowercase()))?;
                let paths = addon.textures_of(&def);
                let (label, path) = match arg(a, "label") {
                    Some(l) => paths
                        .iter()
                        .find(|(x, _)| x.eq_ignore_ascii_case(l))
                        .cloned()
                        .ok_or_else(|| format!("No texture \"{l}\". It has: {:?}", paths.iter().map(|p| &p.0).collect::<Vec<_>>()))?,
                    None => paths.first().cloned().ok_or("This part has no texture.")?,
                };
                let path = addon.picture_path(&def, &label).unwrap_or(path);
                let bytes = std::fs::read(&path).map_err(|_| "That texture file doesn't exist yet.".to_string())?;
                let px = crate::art::Pixels::from_png(&bytes).ok_or("That texture isn't a png the app can read.")?;
                let mut out = texture_text(&px)?;
                out["texture"] = json!(label);
                Ok(out)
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
                let dir = crate::install::find_com_mojang(self.minecraft.as_deref())
                    .ok_or("Minecraft's com.mojang folder wasn't found on this computer. Set it in the app's Settings.")?;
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
                    "serverInfo": { "name": "fire-maker", "version": env!("CARGO_PKG_VERSION") },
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
        assert_eq!(init["result"]["serverInfo"]["name"], "fire-maker");
        assert!(s.handle(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" })).is_none());
        let list = s.handle(&json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" })).unwrap();
        assert!(list["result"]["tools"].as_array().unwrap().len() >= 15);

        let r = call(&mut s, "create_addon", json!({ "name": "Ruby Mod" }));
        assert_eq!(r["isError"], false, "{r}");
        let r = call(
            &mut s,
            "add_item",
            json!({ "addon": "Ruby Mod", "name": "Ruby Sword", "template": "sword", "tier": "custom", "settings": { "damage": 9, "hit_effect": "wither" } }),
        );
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

    #[test]
    fn agent_can_read_write_and_back_up_pack_files() {
        let (_d, mut s) = server();
        let r = call(&mut s, "create_addon", json!({ "name": "File Tools Mod" }));
        assert_eq!(r["isError"], false, "{r}");

        let first = call(
            &mut s,
            "write_pack_file",
            json!({
                "addon": "File Tools Mod", "pack": "BP", "path": "scripts/main.js",
                "content": "console.warn('first version');"
            }),
        );
        assert_eq!(first["isError"], false, "{first}");

        let second = call(
            &mut s,
            "write_pack_file",
            json!({
                "addon": "File Tools Mod", "pack": "BP", "path": "scripts/main.js",
                "content": "console.warn('second version');"
            }),
        );
        assert_eq!(second["isError"], false, "{second}");
        let info: Value = serde_json::from_str(second["content"][0]["text"].as_str().unwrap()).unwrap();
        let backup = info["backup"].as_str().expect("overwriting a file should make a backup");
        assert!(std::fs::read_to_string(backup).unwrap().contains("first version"));

        let read = call(
            &mut s,
            "read_pack_file",
            json!({
                "addon": "File Tools Mod", "pack": "BP", "path": "scripts/main.js"
            }),
        );
        assert_eq!(read["isError"], false, "{read}");
        assert!(read["content"][0]["text"].as_str().unwrap().contains("second version"));

        let list = call(&mut s, "list_pack_files", json!({ "addon": "File Tools Mod", "pack": "BP" }));
        assert_eq!(list["isError"], false, "{list}");
        assert!(list["content"][0]["text"].as_str().unwrap().contains("scripts/main.js"));

        let escape = call(
            &mut s,
            "write_pack_file",
            json!({
                "addon": "File Tools Mod", "pack": "BP", "path": "../outside.txt", "content": "not allowed"
            }),
        );
        assert_eq!(escape["isError"], true);
    }

    #[test]
    fn in_app_agent_permissions_hide_and_block_sensitive_tools() {
        let (_d, mut s) = server();
        let access = ToolAccess::default();
        let names: Vec<String> = tools_for_access(&access).as_array().unwrap().iter().filter_map(|t| t["name"].as_str().map(str::to_string)).collect();
        assert!(!names.iter().any(|n| n == "delete_part" || n == "export_addon" || n == "install_addon"));
        assert!(!names.iter().any(|n| n.starts_with("github_")));
        assert!(names.iter().any(|n| n == "write_pack_file"));

        assert!(s.call_with_access("delete_part", &json!({}), &access).is_err());
        assert!(s.call_with_access("export_addon", &json!({}), &access).is_err());
        assert!(s.call_with_access("install_addon", &json!({}), &access).is_err());
        assert!(s.call_with_access("github_search_repositories", &json!({ "query": "minecraft bedrock" }), &access).is_err());
    }

    #[test]
    fn inspect_and_read_texture_help_the_helper() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = Server { ws: Workspace::open(dir.path()).unwrap(), minecraft: None, author: "Ayub".into() };
        call(&mut s, "create_addon", json!({ "name": "Look Mod" }));
        call(&mut s, "add_item", json!({ "addon": "Look Mod", "name": "Ruby", "template": "gem" }));
        let r = call(&mut s, "inspect_addon", json!({ "addon": "Look Mod" }));
        let v: Value = serde_json::from_str(r["content"][0]["text"].as_str().unwrap()).unwrap();
        assert_eq!(v["behavior_pack_uses_resource_pack"], true, "{v}");
        assert_eq!(v["parts"]["items"], 1);
        assert!(v["behavior_pack"]["uuid"].is_string() && v["resource_pack"]["uuid"].is_string());
        let r = call(&mut s, "read_texture", json!({ "addon": "Look Mod", "part": "item", "id": "ruby" }));
        let t: Value = serde_json::from_str(r["content"][0]["text"].as_str().unwrap()).unwrap();
        assert_eq!(t["width"], 16);
        assert_eq!(t["rows"].as_array().unwrap().len(), 16);
        assert!(!t["palette"].as_array().unwrap().is_empty());
    }

    /// The helper's GitHub tools only ever read public data: GET requests with no token.
    #[test]
    fn github_access_stays_read_only() {
        let src = include_str!("mcp.rs");
        let start = src.find("fn github_get(").unwrap();
        let end = start + src[start..].find("\nfn repo_args").unwrap();
        let body = &src[start..end];
        assert!(body.contains(".get(url)"));
        for word in [".post(", ".put(", ".patch(", ".delete(", "Authorization", "bearer_auth", "basic_auth", "github_token"] {
            assert!(!body.contains(word), "GitHub helper must not use {word}");
        }
    }
}
