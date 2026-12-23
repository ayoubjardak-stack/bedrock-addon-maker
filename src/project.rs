//! Add-on projects on disk: creating them, adding content and exporting a .mcaddon.
//!
//! Workspace layout:
//! ```text
//! <root>/workspace.json            folders the user made
//! <root>/addons/<slug>/addon.json  everything the app knows about one add-on
//! <root>/addons/<slug>/BP/...      behavior pack (manifest, items, functions)
//! <root>/addons/<slug>/RP/...      resource pack (manifest, textures, texts)
//! <root>/exports/<Name>.mcaddon    finished exports
//! ```
//! `addon.json` is the source of truth; manifests, lang files and texture lists are
//! regenerated from it every time something changes.

use crate::content::{self, BlockDef, EntityDef, RecipeDef};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

pub type Result<T> = std::result::Result<T, String>;

fn io<E: std::fmt::Display>(what: &str) -> impl Fn(E) -> String + '_ {
    move |e| format!("{what}: {e}")
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ItemDef {
    /// Short id without namespace, e.g. `ruby`.
    pub id: String,
    pub display_name: String,
    pub max_stack: u32,
    /// Creative menu category: construction, equipment, items, nature.
    pub category: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct AddonMeta {
    pub name: String,
    pub namespace: String,
    pub description: String,
    pub author: String,
    pub version: [u32; 3],
    pub min_engine: [u32; 3],
    pub bp_uuid: String,
    pub bp_module_uuid: String,
    pub rp_uuid: String,
    pub rp_module_uuid: String,
    #[serde(default)]
    pub folder: Option<String>,
    #[serde(default)]
    pub created: u64,
    #[serde(default)]
    pub items: Vec<ItemDef>,
    #[serde(default)]
    pub blocks: Vec<BlockDef>,
    #[serde(default)]
    pub entities: Vec<EntityDef>,
    #[serde(default)]
    pub recipes: Vec<RecipeDef>,
}

/// The kinds of things you can add to an add-on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Item,
    Block,
    Entity,
    Recipe,
}

impl Part {
    pub const ALL: [Part; 4] = [Part::Item, Part::Block, Part::Entity, Part::Recipe];
    pub fn name(self) -> &'static str {
        match self {
            Part::Item => "Item",
            Part::Block => "Block",
            Part::Entity => "Entity",
            Part::Recipe => "Recipe",
        }
    }
    pub fn plural(self) -> &'static str {
        match self {
            Part::Item => "Items",
            Part::Block => "Blocks",
            Part::Entity => "Entities",
            Part::Recipe => "Recipes",
        }
    }
}

impl AddonMeta {
    pub fn part_ids(&self, part: Part) -> Vec<String> {
        match part {
            Part::Item => self.items.iter().map(|x| x.id.clone()).collect(),
            Part::Block => self.blocks.iter().map(|x| x.id.clone()).collect(),
            Part::Entity => self.entities.iter().map(|x| x.id.clone()).collect(),
            Part::Recipe => self.recipes.iter().map(|x| x.id.clone()).collect(),
        }
    }
    pub fn part_count(&self) -> usize {
        self.items.len() + self.blocks.len() + self.entities.len() + self.recipes.len()
    }
    /// Items and blocks share one id space in the game.
    fn id_taken(&self, part: Part, id: &str) -> bool {
        match part {
            Part::Item | Part::Block => self.items.iter().any(|x| x.id == id) || self.blocks.iter().any(|x| x.id == id),
            _ => self.part_ids(part).iter().any(|x| x == id),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Addon {
    pub slug: String,
    pub dir: PathBuf,
    pub meta: AddonMeta,
}

impl Addon {
    pub fn bp_dir(&self) -> PathBuf {
        self.dir.join("BP")
    }
    pub fn rp_dir(&self) -> PathBuf {
        self.dir.join("RP")
    }
    pub fn version_string(&self) -> String {
        let v = self.meta.version;
        format!("{}.{}.{}", v[0], v[1], v[2])
    }
    pub fn tick_functions(&self) -> Vec<String> {
        read_tick(&self.bp_dir())
    }
}

#[derive(Clone, Debug, Default)]
pub struct NewAddon {
    pub name: String,
    pub namespace: String,
    pub description: String,
    pub author: String,
    pub folder: Option<String>,
}

#[derive(Default, Serialize, Deserialize)]
struct WorkspaceFile {
    #[serde(default)]
    folders: Vec<String>,
}

pub struct Workspace {
    pub root: PathBuf,
    pub folders: Vec<String>,
    pub addons: Vec<Addon>,
}

/// Lowercase letters, digits and `_` only. Used for ids and namespaces.
pub fn identifier(s: &str) -> String {
    let mut out = String::new();
    for c in s.trim().chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if (c == ' ' || c == '-' || c == '_') && !out.ends_with('_') {
            out.push('_');
        }
    }
    let out = out.trim_matches('_').to_string();
    if out.is_empty() || out.chars().next().unwrap().is_ascii_digit() {
        format!("a_{out}").trim_end_matches('_').to_string()
    } else {
        out
    }
}

/// A name that is safe as a Windows folder or file name.
pub fn file_safe(s: &str) -> String {
    let cleaned: String = s
        .trim()
        .chars()
        .map(|c| if "<>:\"/\\|?*".contains(c) || c.is_control() { '_' } else { c })
        .collect();
    let cleaned = cleaned.trim_end_matches(['.', ' ']).to_string();
    if cleaned.is_empty() {
        "addon".into()
    } else {
        cleaned
    }
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn new_uuid() -> String {
    uuid::Uuid::new_v4().to_string()
}

fn write_json(path: &Path, value: &Value) -> Result<()> {
    if let Some(p) = path.parent() {
        fs::create_dir_all(p).map_err(io("create folder"))?;
    }
    let text = serde_json::to_string_pretty(value).map_err(io("json"))?;
    fs::write(path, text + "\n").map_err(io("write file"))
}

/// Default place for the workspace: Documents\Bedrock Addon Maker.
pub fn default_root() -> PathBuf {
    dirs::document_dir()
        .or_else(dirs::home_dir)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Bedrock Addon Maker")
}

impl Workspace {
    pub fn open(root: impl Into<PathBuf>) -> Result<Self> {
        let root = root.into();
        fs::create_dir_all(root.join("addons")).map_err(io("create workspace"))?;
        fs::create_dir_all(root.join("exports")).map_err(io("create exports folder"))?;
        let mut ws = Workspace { root, folders: vec![], addons: vec![] };
        ws.reload()?;
        Ok(ws)
    }

    pub fn exports_dir(&self) -> PathBuf {
        self.root.join("exports")
    }

    pub fn reload(&mut self) -> Result<()> {
        let wf: WorkspaceFile = fs::read_to_string(self.root.join("workspace.json"))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        self.folders = wf.folders;
        self.addons.clear();
        if let Ok(entries) = fs::read_dir(self.root.join("addons")) {
            for e in entries.flatten() {
                let dir = e.path();
                let Ok(text) = fs::read_to_string(dir.join("addon.json")) else { continue };
                let Ok(meta) = serde_json::from_str::<AddonMeta>(&text) else { continue };
                let slug = e.file_name().to_string_lossy().to_string();
                self.addons.push(Addon { slug, dir, meta });
            }
        }
        self.addons.sort_by(|a, b| b.meta.created.cmp(&a.meta.created).then(a.slug.cmp(&b.slug)));
        Ok(())
    }

    fn save_workspace(&self) -> Result<()> {
        write_json(&self.root.join("workspace.json"), &json!({ "folders": self.folders }))
    }

    pub fn get(&self, slug: &str) -> Option<&Addon> {
        self.addons.iter().find(|a| a.slug == slug)
    }

    pub fn create_folder(&mut self, name: &str) -> Result<()> {
        let name = name.trim();
        if name.is_empty() {
            return Err("Give the folder a name.".into());
        }
        if self.folders.iter().any(|f| f.eq_ignore_ascii_case(name)) {
            return Err(format!("A folder called \"{name}\" already exists."));
        }
        self.folders.push(name.to_string());
        self.save_workspace()
    }

    pub fn delete_folder(&mut self, name: &str) -> Result<()> {
        self.folders.retain(|f| f != name);
        self.save_workspace()?;
        let slugs: Vec<String> = self
            .addons
            .iter()
            .filter(|a| a.meta.folder.as_deref() == Some(name))
            .map(|a| a.slug.clone())
            .collect();
        for s in slugs {
            self.move_to_folder(&s, None)?;
        }
        self.save_workspace()
    }

    pub fn create_addon(&mut self, new: &NewAddon) -> Result<String> {
        let name = new.name.trim();
        if name.is_empty() {
            return Err("Give the add-on a name.".into());
        }
        let base = identifier(name);
        let mut slug = base.clone();
        let mut n = 2;
        while self.root.join("addons").join(&slug).exists() {
            slug = format!("{base}_{n}");
            n += 1;
        }
        let namespace = if new.namespace.trim().is_empty() {
            identifier(if new.author.trim().is_empty() { name } else { &new.author })
        } else {
            identifier(&new.namespace)
        };
        let meta = AddonMeta {
            name: name.to_string(),
            namespace,
            description: new.description.trim().to_string(),
            author: new.author.trim().to_string(),
            version: [1, 0, 0],
            min_engine: [1, 21, 0],
            bp_uuid: new_uuid(),
            bp_module_uuid: new_uuid(),
            rp_uuid: new_uuid(),
            rp_module_uuid: new_uuid(),
            folder: new.folder.clone(),
            created: now_secs(),
            items: vec![],
            blocks: vec![],
            entities: vec![],
            recipes: vec![],
        };
        let dir = self.root.join("addons").join(&slug);
        let addon = Addon { slug: slug.clone(), dir, meta };
        write_addon(&addon)?;
        self.reload()?;
        Ok(slug)
    }

    fn update<F: FnOnce(&mut AddonMeta) -> Result<()>>(&mut self, slug: &str, f: F) -> Result<()> {
        let mut addon = self.get(slug).cloned().ok_or("That add-on no longer exists.")?;
        f(&mut addon.meta)?;
        write_addon(&addon)?;
        self.reload()
    }

    pub fn move_to_folder(&mut self, slug: &str, folder: Option<String>) -> Result<()> {
        self.update(slug, |m| {
            m.folder = folder;
            Ok(())
        })
    }

    pub fn bump_version(&mut self, slug: &str) -> Result<()> {
        self.update(slug, |m| {
            m.version[2] += 1;
            Ok(())
        })
    }

    pub fn edit_info(&mut self, slug: &str, name: &str, description: &str) -> Result<()> {
        let name = name.trim().to_string();
        if name.is_empty() {
            return Err("Give the add-on a name.".into());
        }
        let description = description.trim().to_string();
        self.update(slug, |m| {
            m.name = name;
            m.description = description;
            Ok(())
        })
    }

    pub fn add_item(&mut self, slug: &str, item: ItemDef) -> Result<()> {
        let id = identifier(if item.id.trim().is_empty() { &item.display_name } else { &item.id });
        if item.display_name.trim().is_empty() {
            return Err("Give the item a name.".into());
        }
        let item = ItemDef {
            id,
            display_name: item.display_name.trim().to_string(),
            max_stack: item.max_stack.clamp(1, 64),
            category: item.category,
        };
        self.update(slug, |m| {
            if m.id_taken(Part::Item, &item.id) {
                return Err(format!("This add-on already has an item or block with the id \"{}\".", item.id));
            }
            m.items.push(item);
            Ok(())
        })
    }

    pub fn add_block(&mut self, slug: &str, b: BlockDef) -> Result<()> {
        if b.display_name.trim().is_empty() {
            return Err("Give the block a name.".into());
        }
        let b = BlockDef {
            id: identifier(if b.id.trim().is_empty() { &b.display_name } else { &b.id }),
            display_name: b.display_name.trim().to_string(),
            light: b.light.min(15),
            destroy_time: b.destroy_time.clamp(0.0, 100.0),
            ..b
        };
        self.update(slug, |m| {
            if m.id_taken(Part::Block, &b.id) {
                return Err(format!("This add-on already has an item or block with the id \"{}\".", b.id));
            }
            m.blocks.push(b);
            Ok(())
        })
    }

    pub fn add_entity(&mut self, slug: &str, e: EntityDef) -> Result<()> {
        if e.display_name.trim().is_empty() {
            return Err("Give the entity a name.".into());
        }
        let e = EntityDef {
            id: identifier(if e.id.trim().is_empty() { &e.display_name } else { &e.id }),
            display_name: e.display_name.trim().to_string(),
            health: e.health.clamp(1, 1000),
            ..e
        };
        self.update(slug, |m| {
            if m.id_taken(Part::Entity, &e.id) {
                return Err(format!("This add-on already has an entity with the id \"{}\".", e.id));
            }
            m.entities.push(e);
            Ok(())
        })
    }

    pub fn add_recipe(&mut self, slug: &str, r: RecipeDef) -> Result<()> {
        let ns = self.get(slug).map(|a| a.meta.namespace.clone()).ok_or("That add-on no longer exists.")?;
        let mut r = r;
        let from_result = r.result.split(':').last().unwrap_or("recipe").to_string();
        r.id = identifier(if r.id.trim().is_empty() { &from_result } else { &r.id });
        r.grid.resize(9, String::new());
        content::recipe_json(&ns, &r)?; // checks the recipe is complete
        self.update(slug, |m| {
            let base = r.id.clone();
            let mut n = 2;
            while m.id_taken(Part::Recipe, &r.id) {
                r.id = format!("{base}_{n}");
                n += 1;
            }
            m.recipes.push(r);
            Ok(())
        })
    }

    /// Removes a part and the files that were made for it (textures are kept).
    pub fn remove_part(&mut self, slug: &str, part: Part, id: &str) -> Result<()> {
        let addon = self.get(slug).cloned().ok_or("That add-on no longer exists.")?;
        let ns = &addon.meta.namespace;
        let files: Vec<PathBuf> = match part {
            Part::Item => vec![addon.bp_dir().join("items").join(format!("{id}.json"))],
            Part::Block => vec![addon.bp_dir().join("blocks").join(format!("{id}.json"))],
            Part::Entity => vec![
                addon.bp_dir().join("entities").join(format!("{id}.json")),
                addon.rp_dir().join("entity").join(format!("{id}.entity.json")),
                addon.rp_dir().join("models/entity").join(format!("{ns}_{id}.geo.json")),
            ],
            Part::Recipe => vec![addon.bp_dir().join("recipes").join(format!("{id}.json"))],
        };
        for f in files {
            let _ = fs::remove_file(f);
        }
        self.update(slug, |m| {
            match part {
                Part::Item => m.items.retain(|x| x.id != id),
                Part::Block => m.blocks.retain(|x| x.id != id),
                Part::Entity => m.entities.retain(|x| x.id != id),
                Part::Recipe => m.recipes.retain(|x| x.id != id),
            }
            Ok(())
        })
    }

    /// Adds a function that runs every game tick (BP/functions/tick.json).
    pub fn add_tick_function(&mut self, slug: &str, name: &str) -> Result<()> {
        let addon = self.get(slug).cloned().ok_or("That add-on no longer exists.")?;
        let name = identifier(name);
        let functions = addon.bp_dir().join("functions");
        let mut values = read_tick(&addon.bp_dir());
        if values.contains(&name) {
            return Err(format!("\"{name}\" already runs every tick."));
        }
        let file = functions.join(format!("{name}.mcfunction"));
        if !file.exists() {
            fs::create_dir_all(&functions).map_err(io("create functions folder"))?;
            fs::write(&file, format!("# {name}: runs every game tick\n# Put one command per line, e.g.\n# effect @a night_vision 15 0 true\n"))
                .map_err(io("write function"))?;
        }
        values.push(name);
        write_json(&functions.join("tick.json"), &json!({ "values": values }))
    }

    pub fn remove_tick_function(&mut self, slug: &str, name: &str) -> Result<()> {
        let addon = self.get(slug).cloned().ok_or("That add-on no longer exists.")?;
        let mut values = read_tick(&addon.bp_dir());
        values.retain(|v| v != name);
        write_json(&addon.bp_dir().join("functions").join("tick.json"), &json!({ "values": values }))
    }

    pub fn delete_addon(&mut self, slug: &str) -> Result<()> {
        let addon = self.get(slug).cloned().ok_or("That add-on no longer exists.")?;
        // Only ever remove a folder that sits inside our own addons folder.
        if addon.dir.parent() != Some(self.root.join("addons").as_path()) {
            return Err("Refusing to delete a folder outside the workspace.".into());
        }
        fs::remove_dir_all(&addon.dir).map_err(io("delete add-on"))?;
        self.reload()
    }

    /// Zips the behavior and resource pack into `<exports>/<Name>.mcaddon`.
    pub fn export(&self, slug: &str) -> Result<PathBuf> {
        let addon = self.get(slug).ok_or("That add-on no longer exists.")?;
        write_addon(addon)?;
        let base = file_safe(&addon.meta.name);
        let out = self.exports_dir().join(format!("{base}.mcaddon"));
        export_to(addon, &out)?;
        Ok(out)
    }

    pub fn exported_files(&self) -> Vec<(PathBuf, u64)> {
        let mut out = vec![];
        if let Ok(entries) = fs::read_dir(self.exports_dir()) {
            for e in entries.flatten() {
                let p = e.path();
                if p.extension().and_then(|x| x.to_str()) == Some("mcaddon") {
                    let size = e.metadata().map(|m| m.len()).unwrap_or(0);
                    out.push((p, size));
                }
            }
        }
        out.sort();
        out
    }
}

fn read_tick(bp: &Path) -> Vec<String> {
    fs::read_to_string(bp.join("functions").join("tick.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| v.get("values").cloned())
        .and_then(|v| serde_json::from_value::<Vec<String>>(v).ok())
        .unwrap_or_default()
}

pub fn bp_manifest(m: &AddonMeta) -> Value {
    json!({
        "format_version": 2,
        "header": {
            "name": format!("{} BP", m.name),
            "description": m.description,
            "uuid": m.bp_uuid,
            "version": m.version,
            "min_engine_version": m.min_engine
        },
        "modules": [{ "type": "data", "uuid": m.bp_module_uuid, "version": m.version }],
        "dependencies": [{ "uuid": m.rp_uuid, "version": m.version }],
        "metadata": { "authors": if m.author.is_empty() { vec![] } else { vec![m.author.clone()] } }
    })
}

pub fn rp_manifest(m: &AddonMeta) -> Value {
    json!({
        "format_version": 2,
        "header": {
            "name": format!("{} RP", m.name),
            "description": m.description,
            "uuid": m.rp_uuid,
            "version": m.version,
            "min_engine_version": m.min_engine
        },
        "modules": [{ "type": "resources", "uuid": m.rp_module_uuid, "version": m.version }],
        "dependencies": [{ "uuid": m.bp_uuid, "version": m.version }],
        "metadata": { "authors": if m.author.is_empty() { vec![] } else { vec![m.author.clone()] } }
    })
}

pub fn item_json(m: &AddonMeta, item: &ItemDef) -> Value {
    let full = format!("{}:{}", m.namespace, item.id);
    json!({
        "format_version": "1.21.40",
        "minecraft:item": {
            "description": {
                "identifier": full,
                "menu_category": { "category": item.category }
            },
            "components": {
                "minecraft:icon": { "textures": { "default": texture_key(m, item) } },
                "minecraft:display_name": { "value": format!("item.{full}.name") },
                "minecraft:max_stack_size": item.max_stack
            }
        }
    })
}

fn texture_key(m: &AddonMeta, item: &ItemDef) -> String {
    format!("{}_{}", m.namespace, item.id)
}

/// Writes every generated file of an add-on from its `addon.json` data.
pub fn write_addon(addon: &Addon) -> Result<()> {
    let m = &addon.meta;
    let bp = addon.bp_dir();
    let rp = addon.rp_dir();
    fs::create_dir_all(&bp).map_err(io("create behavior pack"))?;
    fs::create_dir_all(&rp).map_err(io("create resource pack"))?;
    write_json(&addon.dir.join("addon.json"), &serde_json::to_value(m).map_err(io("json"))?)?;
    write_json(&bp.join("manifest.json"), &bp_manifest(m))?;
    write_json(&rp.join("manifest.json"), &rp_manifest(m))?;

    let icon = crate::art::pack_icon_png();
    for dir in [&bp, &rp] {
        let p = dir.join("pack_icon.png");
        if !p.exists() {
            fs::write(&p, &icon).map_err(io("write pack icon"))?;
        }
    }

    // Texts
    let mut lang = format!("pack.name={}\npack.description={}\n", m.name, m.description);
    for it in &m.items {
        lang.push_str(&format!("item.{}:{}.name={}\n", m.namespace, it.id, it.display_name));
    }
    for b in &m.blocks {
        lang.push_str(&format!("tile.{}:{}.name={}\n", m.namespace, b.id, b.display_name));
    }
    for e in &m.entities {
        lang.push_str(&format!("entity.{}:{}.name={}\n", m.namespace, e.id, e.display_name));
        lang.push_str(&format!("item.spawn_egg.entity.{}:{}.name=Spawn {}\n", m.namespace, e.id, e.display_name));
    }
    for dir in [&bp, &rp] {
        let texts = dir.join("texts");
        fs::create_dir_all(&texts).map_err(io("create texts"))?;
        fs::write(texts.join("en_US.lang"), &lang).map_err(io("write lang"))?;
        write_json(&texts.join("languages.json"), &json!(["en_US"]))?;
    }

    // Items
    let mut texture_data = serde_json::Map::new();
    for it in &m.items {
        write_json(&bp.join("items").join(format!("{}.json", it.id)), &item_json(m, it))?;
        let key = texture_key(m, it);
        let tex = rp.join("textures").join("items").join(format!("{key}.png"));
        if !tex.exists() {
            fs::create_dir_all(tex.parent().unwrap()).map_err(io("create textures"))?;
            fs::write(&tex, crate::art::item_placeholder_png(&it.id)).map_err(io("write texture"))?;
        }
        texture_data.insert(key.clone(), json!({ "textures": format!("textures/items/{key}") }));
    }
    let item_tex = rp.join("textures").join("item_texture.json");
    if !m.items.is_empty() || item_tex.exists() {
        write_json(
            &item_tex,
            &json!({
                "resource_pack_name": m.name,
                "texture_name": "atlas.items",
                "texture_data": texture_data
            }),
        )?;
    }

    // Blocks
    let ns = &m.namespace;
    let mut terrain = serde_json::Map::new();
    let mut sounds = serde_json::Map::new();
    sounds.insert("format_version".into(), json!([1, 1, 0]));
    for b in &m.blocks {
        write_json(&bp.join("blocks").join(format!("{}.json", b.id)), &content::block_json(ns, b))?;
        let key = format!("{ns}_{}", b.id);
        let tex = rp.join("textures/blocks").join(format!("{key}.png"));
        if !tex.exists() {
            fs::create_dir_all(tex.parent().unwrap()).map_err(io("create textures"))?;
            fs::write(&tex, crate::art::block_placeholder(&b.id).png()).map_err(io("write texture"))?;
        }
        terrain.insert(key.clone(), json!({ "textures": format!("textures/blocks/{key}") }));
        sounds.insert(format!("{ns}:{}", b.id), json!({ "sound": b.sound }));
    }
    let terrain_file = rp.join("textures/terrain_texture.json");
    if !m.blocks.is_empty() || terrain_file.exists() {
        write_json(
            &terrain_file,
            &json!({
                "resource_pack_name": m.name,
                "texture_name": "atlas.terrain",
                "padding": 8,
                "num_mip_levels": 4,
                "texture_data": terrain
            }),
        )?;
        write_json(&rp.join("blocks.json"), &Value::Object(sounds))?;
    }

    // Entities
    for e in &m.entities {
        let key = format!("{ns}_{}", e.id);
        write_json(&bp.join("entities").join(format!("{}.json", e.id)), &content::entity_behavior_json(ns, e))?;
        write_json(&rp.join("entity").join(format!("{}.entity.json", e.id)), &content::entity_client_json(ns, e))?;
        write_json(&rp.join("models/entity").join(format!("{key}.geo.json")), &content::entity_geometry_json(ns, e))?;
        let tex = rp.join("textures/entity").join(format!("{key}.png"));
        if !tex.exists() {
            fs::create_dir_all(tex.parent().unwrap()).map_err(io("create textures"))?;
            fs::write(&tex, crate::art::entity_placeholder(&e.egg_base, &e.egg_spots).png()).map_err(io("write texture"))?;
        }
    }

    // Recipes
    for r in &m.recipes {
        write_json(&bp.join("recipes").join(format!("{}.json", r.id)), &content::recipe_json(ns, r)?)?;
    }
    Ok(())
}

fn add_dir_to_zip<W: Write + std::io::Seek>(
    zip: &mut zip::ZipWriter<W>,
    dir: &Path,
    prefix: &str,
) -> Result<()> {
    let opts = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    let mut entries: Vec<_> = fs::read_dir(dir).map_err(io("read pack"))?.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let path = e.path();
        let name = format!("{prefix}/{}", e.file_name().to_string_lossy());
        if path.is_dir() {
            zip.add_directory(format!("{name}/"), opts).map_err(io("zip"))?;
            add_dir_to_zip(zip, &path, &name)?;
        } else {
            zip.start_file(name, opts).map_err(io("zip"))?;
            zip.write_all(&fs::read(&path).map_err(io("read file"))?).map_err(io("zip"))?;
        }
    }
    Ok(())
}

pub fn export_to(addon: &Addon, out: &Path) -> Result<()> {
    if let Some(p) = out.parent() {
        fs::create_dir_all(p).map_err(io("create exports folder"))?;
    }
    let base = file_safe(&addon.meta.name);
    let tmp = out.with_extension("mcaddon.part");
    {
        let file = fs::File::create(&tmp).map_err(io("create export"))?;
        let mut zip = zip::ZipWriter::new(file);
        add_dir_to_zip(&mut zip, &addon.bp_dir(), &format!("{base} BP"))?;
        add_dir_to_zip(&mut zip, &addon.rp_dir(), &format!("{base} RP"))?;
        zip.finish().map_err(io("finish export"))?;
    }
    fs::rename(&tmp, out).map_err(io("save export"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    fn ws() -> (tempfile::TempDir, Workspace) {
        let t = tempfile::tempdir().unwrap();
        let w = Workspace::open(t.path()).unwrap();
        (t, w)
    }

    fn new(name: &str) -> NewAddon {
        NewAddon { name: name.into(), author: "Ayub".into(), description: "test".into(), ..Default::default() }
    }

    #[test]
    fn identifiers() {
        assert_eq!(identifier("My Cool Mod!"), "my_cool_mod");
        assert_eq!(identifier("  Ruby--Sword "), "ruby_sword");
        assert_eq!(identifier("123"), "a_123");
        assert_eq!(identifier("???"), "a");
        assert_eq!(file_safe("a:b?"), "a_b_");
        assert_eq!(file_safe("  "), "addon");
    }

    #[test]
    fn create_writes_valid_linked_manifests() {
        let (_t, mut w) = ws();
        let slug = w.create_addon(&new("Ruby Tools")).unwrap();
        let a = w.get(&slug).unwrap();
        assert_eq!(a.meta.namespace, "ayub");
        let bp: Value = serde_json::from_str(&fs::read_to_string(a.bp_dir().join("manifest.json")).unwrap()).unwrap();
        let rp: Value = serde_json::from_str(&fs::read_to_string(a.rp_dir().join("manifest.json")).unwrap()).unwrap();
        assert_eq!(bp["format_version"], 2);
        assert_eq!(bp["modules"][0]["type"], "data");
        assert_eq!(rp["modules"][0]["type"], "resources");
        assert_eq!(bp["dependencies"][0]["uuid"], rp["header"]["uuid"]);
        assert_eq!(rp["dependencies"][0]["uuid"], bp["header"]["uuid"]);
        let ids = [&a.meta.bp_uuid, &a.meta.bp_module_uuid, &a.meta.rp_uuid, &a.meta.rp_module_uuid];
        for (i, x) in ids.iter().enumerate() {
            assert!(uuid::Uuid::parse_str(x).is_ok());
            for y in &ids[i + 1..] {
                assert_ne!(x, y);
            }
        }
        assert!(a.bp_dir().join("pack_icon.png").exists());
        assert!(a.rp_dir().join("texts/en_US.lang").exists());
    }

    #[test]
    fn same_name_gets_new_slug() {
        let (_t, mut w) = ws();
        let a = w.create_addon(&new("Ruby")).unwrap();
        let b = w.create_addon(&new("Ruby")).unwrap();
        assert_ne!(a, b);
        assert_eq!(w.addons.len(), 2);
        assert!(w.create_addon(&new("   ")).is_err());
    }

    #[test]
    fn items_and_tick() {
        let (_t, mut w) = ws();
        let slug = w.create_addon(&new("Gems")).unwrap();
        let item = ItemDef { id: "Ruby Gem".into(), display_name: "Ruby".into(), max_stack: 99, category: "items".into() };
        w.add_item(&slug, item.clone()).unwrap();
        assert!(w.add_item(&slug, item).is_err(), "duplicate id must fail");
        let a = w.get(&slug).unwrap().clone();
        assert_eq!(a.meta.items[0].id, "ruby_gem");
        assert_eq!(a.meta.items[0].max_stack, 64);
        let j: Value = serde_json::from_str(&fs::read_to_string(a.bp_dir().join("items/ruby_gem.json")).unwrap()).unwrap();
        assert_eq!(j["minecraft:item"]["description"]["identifier"], "ayub:ruby_gem");
        let tex: Value = serde_json::from_str(&fs::read_to_string(a.rp_dir().join("textures/item_texture.json")).unwrap()).unwrap();
        assert_eq!(tex["texture_data"]["ayub_ruby_gem"]["textures"], "textures/items/ayub_ruby_gem");
        assert!(a.rp_dir().join("textures/items/ayub_ruby_gem.png").exists());
        let lang = fs::read_to_string(a.rp_dir().join("texts/en_US.lang")).unwrap();
        assert!(lang.contains("item.ayub:ruby_gem.name=Ruby"));

        w.add_tick_function(&slug, "main").unwrap();
        assert!(w.add_tick_function(&slug, "main").is_err());
        assert_eq!(w.get(&slug).unwrap().tick_functions(), vec!["main"]);
        assert!(a.bp_dir().join("functions/main.mcfunction").exists());
        w.remove_tick_function(&slug, "main").unwrap();
        assert!(w.get(&slug).unwrap().tick_functions().is_empty());

        w.remove_part(&slug, Part::Item, "ruby_gem").unwrap();
        assert!(!a.bp_dir().join("items/ruby_gem.json").exists());
    }

    #[test]
    fn export_has_both_packs() {
        let (_t, mut w) = ws();
        let slug = w.create_addon(&new("Export Me")).unwrap();
        let out = w.export(&slug).unwrap();
        assert_eq!(out.file_name().unwrap(), "Export Me.mcaddon");
        let mut z = zip::ZipArchive::new(fs::File::open(&out).unwrap()).unwrap();
        let names: Vec<String> = (0..z.len()).map(|i| z.by_index(i).unwrap().name().unwrap().to_string()).collect();
        assert!(names.contains(&"Export Me BP/manifest.json".to_string()), "{names:?}");
        assert!(names.contains(&"Export Me RP/manifest.json".to_string()));
        assert!(names.contains(&"Export Me RP/pack_icon.png".to_string()));
        let mut s = String::new();
        z.by_name("Export Me BP/manifest.json").unwrap().read_to_string(&mut s).unwrap();
        let v: Value = serde_json::from_str(&s).unwrap();
        assert_eq!(v["header"]["name"], "Export Me BP");
        assert_eq!(w.exported_files().len(), 1);
    }

    #[test]
    fn blocks_entities_recipes() {
        use crate::content::*;
        let (_t, mut w) = ws();
        let slug = w.create_addon(&new("Ruby")).unwrap();
        w.add_item(&slug, ItemDef { id: "".into(), display_name: "Ruby".into(), max_stack: 64, category: "items".into() }).unwrap();
        w.add_block(&slug, BlockDef { id: "".into(), display_name: "Ruby Block".into(), destroy_time: 3.0, light: 0, category: "construction".into(), sound: "stone".into() }).unwrap();
        assert!(w.add_block(&slug, BlockDef { id: "ruby".into(), display_name: "x".into(), destroy_time: 1.0, light: 0, category: "construction".into(), sound: "stone".into() }).is_err(), "block id clashes with item id");
        w.add_entity(&slug, EntityDef { id: "".into(), display_name: "Ruby Golem".into(), health: 20, speed: 0.25, hostile: false, damage: 2, egg_base: "#aa2222".into(), egg_spots: "#ffcc00".into() }).unwrap();
        let mut grid = vec![String::new(); 9];
        for i in [0, 1, 2, 3, 4, 5, 6, 7, 8] { grid[i] = "ayub:ruby".into(); }
        w.add_recipe(&slug, RecipeDef { id: "".into(), kind: RecipeKind::Shaped, grid, result: "ayub:ruby_block".into(), count: 1 }).unwrap();
        assert!(w.add_recipe(&slug, RecipeDef { id: "".into(), kind: RecipeKind::Shaped, grid: vec![], result: "x".into(), count: 1 }).is_err());
        let a = w.get(&slug).unwrap().clone();
        assert_eq!(a.meta.part_count(), 4);
        for f in ["BP/blocks/ruby_block.json", "BP/entities/ruby_golem.json", "BP/recipes/ruby_block.json", "RP/entity/ruby_golem.entity.json",
                  "RP/models/entity/ayub_ruby_golem.geo.json", "RP/textures/entity/ayub_ruby_golem.png", "RP/textures/blocks/ayub_ruby_block.png",
                  "RP/textures/terrain_texture.json", "RP/blocks.json"] {
            assert!(a.dir.join(f).exists(), "{f} missing");
        }
        let lang = fs::read_to_string(a.rp_dir().join("texts/en_US.lang")).unwrap();
        assert!(lang.contains("tile.ayub:ruby_block.name=Ruby Block"));
        assert!(lang.contains("entity.ayub:ruby_golem.name=Ruby Golem"));
        let out = w.export(&slug).unwrap();
        let z = zip::ZipArchive::new(fs::File::open(&out).unwrap()).unwrap();
        assert!(z.file_names().any(|n| n.map(|n| n == "Ruby BP/entities/ruby_golem.json").unwrap_or(false)));
        w.remove_part(&slug, Part::Entity, "ruby_golem").unwrap();
        assert!(!a.dir.join("BP/entities/ruby_golem.json").exists());
        assert!(w.get(&slug).unwrap().meta.entities.is_empty());
    }

    #[test]
    fn folders_and_delete() {
        let (_t, mut w) = ws();
        w.create_folder("Weapons").unwrap();
        assert!(w.create_folder("weapons").is_err());
        let slug = w.create_addon(&NewAddon { folder: Some("Weapons".into()), ..new("Sword") }).unwrap();
        assert_eq!(w.get(&slug).unwrap().meta.folder.as_deref(), Some("Weapons"));
        w.delete_folder("Weapons").unwrap();
        assert_eq!(w.get(&slug).unwrap().meta.folder, None);
        let w2 = Workspace::open(&w.root).unwrap();
        assert!(w2.folders.is_empty());
        w.bump_version(&slug).unwrap();
        assert_eq!(w.get(&slug).unwrap().version_string(), "1.0.1");
        w.delete_addon(&slug).unwrap();
        assert!(w.addons.is_empty());
    }
}
