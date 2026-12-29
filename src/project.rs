//! Add-on projects on disk: creating them, editing their parts and exporting a .mcaddon.
//!
//! Workspace layout:
//! ```text
//! <root>/workspace.json            folders the user made
//! <root>/settings.json             author name, Minecraft folder
//! <root>/addons/<slug>/addon.json  what the app knows about one add-on
//! <root>/addons/<slug>/BP/...      behavior pack
//! <root>/addons/<slug>/RP/...      resource pack
//! <root>/exports/<Name>.mcaddon    finished exports
//! ```
//! `addon.json` holds the parts made with the app's forms. Their files are made
//! again from it every time something changes. Files the app didn't make (from an
//! import, or added in the Files view) are left alone; shared files such as the
//! manifests, the lang file and the texture lists are merged, not replaced.

pub use crate::content::ItemDef;
use crate::content::{self, BlockDef, EntityDef, RecipeDef};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

pub type Result<T> = std::result::Result<T, String>;

pub fn io<E: std::fmt::Display>(what: &str) -> impl Fn(E) -> String + '_ {
    move |e| format!("{what}: {e}")
}

pub(crate) fn new_uuid() -> String {
    uuid::Uuid::new_v4().to_string()
}

pub(crate) fn default_script_version() -> String {
    "2.0.0".into()
}

pub(crate) fn default_script_entry() -> String {
    "scripts/main.js".into()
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
    #[serde(default = "new_uuid")]
    pub script_module_uuid: String,
    #[serde(default)]
    pub scripts: bool,
    #[serde(default = "default_script_version")]
    pub script_version: String,
    #[serde(default = "default_script_entry")]
    pub script_entry: String,
    #[serde(default)]
    pub folder: Option<String>,
    #[serde(default)]
    pub created: u64,
    #[serde(default)]
    pub imported: bool,
    #[serde(default)]
    pub showcase: String,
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
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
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

/// One part with its settings, as the editors pass it around.
#[derive(Clone, Debug, PartialEq)]
#[allow(clippy::large_enum_variant)] // parts are passed around whole on purpose
pub enum PartDef {
    Item(ItemDef),
    Block(BlockDef),
    Entity(EntityDef),
    Recipe(RecipeDef),
}

impl PartDef {
    pub fn part(&self) -> Part {
        match self {
            PartDef::Item(_) => Part::Item,
            PartDef::Block(_) => Part::Block,
            PartDef::Entity(_) => Part::Entity,
            PartDef::Recipe(_) => Part::Recipe,
        }
    }
    pub fn id(&self) -> &str {
        match self {
            PartDef::Item(x) => &x.id,
            PartDef::Block(x) => &x.id,
            PartDef::Entity(x) => &x.id,
            PartDef::Recipe(x) => &x.id,
        }
    }
    pub fn id_mut(&mut self) -> &mut String {
        match self {
            PartDef::Item(x) => &mut x.id,
            PartDef::Block(x) => &mut x.id,
            PartDef::Entity(x) => &mut x.id,
            PartDef::Recipe(x) => &mut x.id,
        }
    }
    pub fn display_name(&self) -> String {
        match self {
            PartDef::Item(x) => x.display_name.clone(),
            PartDef::Block(x) => x.display_name.clone(),
            PartDef::Entity(x) => x.display_name.clone(),
            PartDef::Recipe(x) => format!("{} → {}", x.kind.label(), x.result),
        }
    }
    /// The main JSON file of this part, as it will be written.
    pub fn json(&self, ns: &str) -> Result<Value> {
        match self {
            PartDef::Item(x) => content::item_json(ns, x),
            PartDef::Block(x) => content::block_json(ns, x),
            PartDef::Entity(x) => content::entity_behavior_json(ns, x),
            PartDef::Recipe(x) => content::recipe_json(ns, x),
        }
    }
}

pub fn part_bp_file(part: Part, id: &str) -> String {
    match part {
        Part::Item => format!("items/{id}.json"),
        Part::Block => format!("blocks/{id}.json"),
        Part::Entity => format!("entities/{id}.json"),
        Part::Recipe => format!("recipes/{id}.json"),
    }
}

impl AddonMeta {
    pub fn parts(&self, part: Part) -> Vec<PartDef> {
        match part {
            Part::Item => self.items.iter().cloned().map(PartDef::Item).collect(),
            Part::Block => self.blocks.iter().cloned().map(PartDef::Block).collect(),
            Part::Entity => self.entities.iter().cloned().map(PartDef::Entity).collect(),
            Part::Recipe => self.recipes.iter().cloned().map(PartDef::Recipe).collect(),
        }
    }
    pub fn get_part(&self, part: Part, id: &str) -> Option<PartDef> {
        self.parts(part).into_iter().find(|p| p.id() == id)
    }
    pub fn part_ids(&self, part: Part) -> Vec<String> {
        self.parts(part).iter().map(|p| p.id().to_string()).collect()
    }
    pub fn part_count(&self) -> usize {
        self.items.len() + self.blocks.len() + self.entities.len() + self.recipes.len()
    }
    /// Items and blocks share one id space in the game.
    pub fn id_taken(&self, part: Part, id: &str, except: Option<&str>) -> bool {
        let clash = |p: Part| self.part_ids(p).iter().any(|x| x == id && Some(x.as_str()) != except);
        match part {
            Part::Item | Part::Block => clash(Part::Item) || clash(Part::Block),
            p => clash(p),
        }
    }
    fn remove(&mut self, part: Part, id: &str) {
        match part {
            Part::Item => self.items.retain(|x| x.id != id),
            Part::Block => self.blocks.retain(|x| x.id != id),
            Part::Entity => self.entities.retain(|x| x.id != id),
            Part::Recipe => self.recipes.retain(|x| x.id != id),
        }
    }
    fn put(&mut self, def: PartDef, at: Option<usize>) {
        macro_rules! put {
            ($v:expr, $x:expr) => {
                match at {
                    Some(i) if i <= $v.len() => $v.insert(i, $x),
                    _ => $v.push($x),
                }
            };
        }
        match def {
            PartDef::Item(x) => put!(self.items, x),
            PartDef::Block(x) => put!(self.blocks, x),
            PartDef::Entity(x) => put!(self.entities, x),
            PartDef::Recipe(x) => put!(self.recipes, x),
        }
    }
    fn index_of(&self, part: Part, id: &str) -> Option<usize> {
        self.part_ids(part).iter().position(|x| x == id)
    }
    pub fn version_string(&self) -> String {
        let v = self.version;
        format!("{}.{}.{}", v[0], v[1], v[2])
    }
    /// The ids of this add-on's own items and blocks, for recipes and drops.
    pub fn own_ids(&self) -> Vec<String> {
        let ns = &self.namespace;
        self.items.iter().map(|x| format!("{ns}:{}", x.id)).chain(self.blocks.iter().map(|x| format!("{ns}:{}", x.id))).collect()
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
        self.meta.version_string()
    }
    pub fn tick_functions(&self) -> Vec<String> {
        read_tick(&self.bp_dir())
    }
    pub fn pack_icon(&self) -> PathBuf {
        self.bp_dir().join("pack_icon.png")
    }
    /// Texture files a part uses, in the resource pack.
    pub fn textures_of(&self, def: &PartDef) -> Vec<(String, PathBuf)> {
        let ns = &self.meta.namespace;
        match def {
            PartDef::Item(x) => {
                let mut v = vec![("Texture".to_string(), self.rp_dir().join(format!("textures/items/{ns}_{}.png", x.id)))];
                if !x.armor_slot.is_empty() {
                    v.push(("Worn".into(), self.rp_dir().join(format!("textures/models/armor/{ns}_{}.png", x.id))));
                }
                v
            }
            PartDef::Block(x) => {
                let keys = x.texture_keys(ns);
                let labels = if keys.len() == 3 { vec!["Sides", "Top", "Bottom"] } else { vec!["All sides"] };
                labels.into_iter().zip(keys).map(|(l, k)| (l.to_string(), self.rp_dir().join(format!("textures/blocks/{k}.png")))).collect()
            }
            PartDef::Entity(x) => vec![("Skin".into(), self.rp_dir().join(format!("textures/entity/{ns}_{}.png", x.id)))],
            PartDef::Recipe(_) => vec![],
        }
    }

    /// The picture a part shows for a texture: the game's own one while it points at it and the
    /// game is found on this PC, otherwise its file in the pack.
    pub fn picture_path(&self, def: &PartDef, label: &str) -> Option<PathBuf> {
        if let Some(rel) = game_ref(def, label) {
            if let Some(p) = crate::gameart::resolve(&rel) {
                return Some(p);
            }
        }
        self.textures_of(def).into_iter().find(|(l, _)| l == label).map(|(_, p)| p)
    }

    /// The picture shown for a part's tile: its first texture.
    pub fn first_picture(&self, def: &PartDef) -> Option<PathBuf> {
        let label = self.textures_of(def).first()?.0.clone();
        self.picture_path(def, &label)
    }
}

/// The game picture a part's texture points at instead of a file of its own, if any.
pub fn game_ref(def: &PartDef, label: &str) -> Option<String> {
    let r = match def {
        PartDef::Item(x) if label == "Worn" => x.game_worn.clone(),
        PartDef::Item(x) => x.game_texture.clone(),
        PartDef::Block(x) => {
            let i = match label {
                "Top" => 1,
                "Bottom" => 2,
                _ => 0,
            };
            x.game_textures.get(i).cloned().unwrap_or_default()
        }
        _ => String::new(),
    };
    (!r.is_empty()).then_some(r)
}

/// Stops a texture pointing at the game's picture, once it has a picture of its own.
pub fn clear_game_ref(def: &mut PartDef, label: &str) {
    match def {
        PartDef::Item(x) if label == "Worn" => x.game_worn.clear(),
        PartDef::Item(x) => x.game_texture.clear(),
        PartDef::Block(x) => {
            let i = match label {
                "Top" => 1,
                "Bottom" => 2,
                _ => 0,
            };
            if let Some(s) = x.game_textures.get_mut(i) {
                s.clear();
            }
            if x.game_textures.iter().all(|s| s.is_empty()) {
                x.game_textures.clear();
            }
        }
        _ => {}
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
    /// Add-on folders whose addon.json can't be read: folder name and why.
    pub broken: Vec<(String, String)>,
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
    let cleaned: String = s.trim().chars().map(|c| if "<>:\"/\\|?*".contains(c) || c.is_control() { '_' } else { c }).collect();
    let cleaned = cleaned.trim_end_matches(['.', ' ']).to_string();
    if cleaned.is_empty() {
        "addon".into()
    } else {
        cleaned
    }
}

pub fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

pub fn write_json(path: &Path, value: &Value) -> Result<()> {
    if let Some(p) = path.parent() {
        fs::create_dir_all(p).map_err(io("create folder"))?;
    }
    let text = serde_json::to_string_pretty(value).map_err(io("json"))?;
    crate::safety::write_atomic(path, text + "\n").map_err(io("write file"))
}

/// Reads JSON that may have comments, as Bedrock files often do.
pub fn read_json(path: &Path) -> Option<Value> {
    let text = fs::read_to_string(path).ok()?;
    parse_json_lenient(&text).ok()
}

pub fn parse_json_lenient(text: &str) -> std::result::Result<Value, serde_json::Error> {
    let text = text.trim_start_matches('\u{feff}');
    match serde_json::from_str(text) {
        Ok(v) => Ok(v),
        Err(e) => serde_json::from_str(&strip_comments(text)).map_err(|_| e),
    }
}

/// Removes // and /* */ comments outside strings.
pub fn strip_comments(s: &str) -> String {
    let b: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    let (mut i, mut in_str) = (0, false);
    while i < b.len() {
        let c = b[i];
        if in_str {
            out.push(c);
            if c == '\\' && i + 1 < b.len() {
                out.push(b[i + 1]);
                i += 1;
            } else if c == '"' {
                in_str = false;
            }
        } else if c == '"' {
            in_str = true;
            out.push(c);
        } else if c == '/' && b.get(i + 1) == Some(&'/') {
            while i < b.len() && b[i] != '\n' {
                i += 1;
            }
            continue;
        } else if c == '/' && b.get(i + 1) == Some(&'*') {
            i += 2;
            while i + 1 < b.len() && !(b[i] == '*' && b[i + 1] == '/') {
                i += 1;
            }
            i += 2;
            continue;
        } else {
            out.push(c);
        }
        i += 1;
    }
    out
}

/// Default place for the workspace: Documents\Bedrock Addon Maker.
pub fn default_root() -> PathBuf {
    dirs::document_dir().or_else(dirs::home_dir).unwrap_or_else(|| PathBuf::from(".")).join("Bedrock Addon Maker")
}

impl Workspace {
    pub fn open(root: impl Into<PathBuf>) -> Result<Self> {
        let root = root.into();
        fs::create_dir_all(root.join("addons")).map_err(io("create workspace"))?;
        fs::create_dir_all(root.join("exports")).map_err(io("create exports folder"))?;
        let mut ws = Workspace { root, folders: vec![], addons: vec![], broken: vec![] };
        ws.reload()?;
        crate::safety::empty_old_trash(&ws.root);
        Ok(ws)
    }

    pub fn exports_dir(&self) -> PathBuf {
        self.root.join("exports")
    }

    pub fn reload(&mut self) -> Result<()> {
        let wf: WorkspaceFile = fs::read_to_string(self.root.join("workspace.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        self.folders = wf.folders;
        self.addons.clear();
        self.broken.clear();
        if let Ok(entries) = fs::read_dir(self.root.join("addons")) {
            for e in entries.flatten() {
                let dir = e.path();
                let slug = e.file_name().to_string_lossy().to_string();
                // Hidden folders are the app's own, made while restoring a backup.
                if slug.starts_with('.') || !dir.is_dir() {
                    continue;
                }
                let text = match fs::read_to_string(dir.join("addon.json")) {
                    Ok(t) => t,
                    Err(_) if !dir.join("BP").exists() && !dir.join("RP").exists() => continue,
                    Err(e) => {
                        self.broken.push((slug, format!("addon.json is missing or can't be read ({e})")));
                        continue;
                    }
                };
                match serde_json::from_str::<AddonMeta>(&text) {
                    Ok(meta) => self.addons.push(Addon { slug, dir, meta }),
                    Err(e) => self.broken.push((slug, format!("addon.json is damaged: {e}"))),
                }
            }
        }
        self.broken.sort();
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
        let slugs: Vec<String> = self.addons.iter().filter(|a| a.meta.folder.as_deref() == Some(name)).map(|a| a.slug.clone()).collect();
        for s in slugs {
            self.move_to_folder(&s, None)?;
        }
        Ok(())
    }

    /// A free folder name under addons/ for a new add-on.
    pub(crate) fn free_slug(&self, name: &str) -> String {
        let base = identifier(name);
        let mut slug = base.clone();
        let mut n = 2;
        while self.root.join("addons").join(&slug).exists() {
            slug = format!("{base}_{n}");
            n += 1;
        }
        slug
    }

    pub fn create_addon(&mut self, new: &NewAddon) -> Result<String> {
        let name = new.name.trim();
        if name.is_empty() {
            return Err("Give the add-on a name.".into());
        }
        let slug = self.free_slug(name);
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
            script_module_uuid: new_uuid(),
            scripts: false,
            script_version: default_script_version(),
            script_entry: default_script_entry(),
            folder: new.folder.clone(),
            created: now_secs(),
            imported: false,
            showcase: String::new(),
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

    pub(crate) fn update<F: FnOnce(&mut AddonMeta) -> Result<()>>(&mut self, slug: &str, f: F) -> Result<()> {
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

    /// Saves the pack settings (name, description, author, version, game version, scripts).
    pub fn save_settings(&mut self, slug: &str, new: &AddonMeta) -> Result<()> {
        let name = new.name.trim().to_string();
        if name.is_empty() {
            return Err("Give the add-on a name.".into());
        }
        let ns = identifier(&new.namespace);
        let script_version = new.script_version.trim().to_string();
        if new.scripts && script_version.split('.').count() < 3 {
            return Err("The script API version should look like 2.0.0.".into());
        }
        let n = new.clone();
        self.update(slug, |m| {
            if ns != m.namespace && m.part_count() > 0 {
                return Err("You can't change the namespace after adding parts, because their ids use it.".into());
            }
            m.name = name;
            m.namespace = ns;
            m.description = n.description.trim().to_string();
            m.author = n.author.trim().to_string();
            m.version = n.version;
            m.min_engine = n.min_engine;
            m.scripts = n.scripts;
            m.script_version = script_version;
            Ok(())
        })
    }

    pub fn save_showcase(&mut self, slug: &str, text: &str) -> Result<()> {
        let t = text.to_string();
        self.update(slug, |m| {
            m.showcase = t;
            Ok(())
        })
    }

    /// Adds a new part (`old_id` None) or saves an edited one.
    /// Returns the id it was saved under.
    pub fn save_part(&mut self, slug: &str, old_id: Option<&str>, def: PartDef) -> Result<String> {
        let addon = self.get(slug).cloned().ok_or("That add-on no longer exists.")?;
        if old_id.is_some() {
            // Changing a part that exists: a backup now and then, so older versions can come back.
            crate::safety::routine_backup(&self.root, &addon.dir, slug);
        }
        let part = def.part();
        let mut def = def;
        // Fill in and clean the id.
        let base = match &def {
            PartDef::Recipe(r) if r.id.trim().is_empty() => r.result.split(':').next_back().unwrap_or("recipe").to_string(),
            d if d.id().trim().is_empty() => d.display_name(),
            d => d.id().to_string(),
        };
        *def.id_mut() = identifier(&base);
        match &mut def {
            PartDef::Item(x) => {
                if x.display_name.trim().is_empty() {
                    return Err("Give the item a name.".into());
                }
                x.display_name = x.display_name.trim().to_string();
                x.max_stack = x.max_stack.clamp(1, 64);
            }
            PartDef::Block(x) => {
                if x.display_name.trim().is_empty() {
                    return Err("Give the block a name.".into());
                }
                x.display_name = x.display_name.trim().to_string();
                x.light = x.light.min(15);
                x.light_dampening = x.light_dampening.min(15);
                x.destroy_time = x.destroy_time.clamp(0.0, 100.0);
                if x.drops == "item" && x.drop_item.trim().is_empty() {
                    return Err("Pick which item the block drops.".into());
                }
            }
            PartDef::Entity(x) => {
                if x.display_name.trim().is_empty() {
                    return Err("Give the entity a name.".into());
                }
                x.display_name = x.display_name.trim().to_string();
                x.health = x.health.clamp(1, 1000);
                if x.model == "custom" && x.geometry.trim().is_empty() {
                    return Err("Import a Blockbench model first, or pick the built-in model.".into());
                }
            }
            PartDef::Recipe(x) => x.grid.resize(9, String::new()),
        }
        def.json(&addon.meta.namespace)?; // checks the part is complete
        let mut new_id = def.id().to_string();
        if part == Part::Recipe && old_id.is_none() {
            let base = new_id.clone();
            let mut n = 2;
            while addon.meta.id_taken(part, &new_id, None) || addon.bp_dir().join(part_bp_file(part, &new_id)).exists() {
                new_id = format!("{base}_{n}");
                n += 1;
            }
            *def.id_mut() = new_id.clone();
        }
        if addon.meta.id_taken(part, &new_id, old_id) {
            return Err(match part {
                Part::Item | Part::Block => format!("This add-on already has an item or block with the id \"{new_id}\"."),
                _ => format!("This add-on already has a {} with the id \"{new_id}\".", part.name().to_lowercase()),
            });
        }
        let renamed = old_id.is_some_and(|o| o != new_id);
        if (old_id.is_none() || renamed) && addon.bp_dir().join(part_bp_file(part, &new_id)).exists() {
            return Err(format!(
                "There is already a file BP/{} that the app didn't make. Pick another id, or edit that file in the Files view.",
                part_bp_file(part, &new_id)
            ));
        }
        if let (Some(old), true) = (old_id, renamed) {
            remove_part_files(&addon, part, old);
            // Keep the textures you painted: move them to the new id.
            if let Some(old_def) = addon.meta.get_part(part, old) {
                let olds = addon.textures_of(&old_def);
                let news = addon.textures_of(&def);
                for ((_, from), (_, to)) in olds.iter().zip(news.iter()) {
                    if from.exists() && !to.exists() {
                        let _ = fs::create_dir_all(to.parent().unwrap());
                        let _ = fs::rename(from, to);
                    }
                }
            }
        }
        let needs_scripts = matches!(&def, PartDef::Item(x) if x.uses_script());
        self.update(slug, |m| {
            if needs_scripts {
                m.scripts = true;
            }
            let at = old_id.and_then(|o| m.index_of(part, o));
            if let Some(o) = old_id {
                m.remove(part, o);
            }
            m.put(def, at);
            Ok(())
        })?;
        Ok(new_id)
    }

    /// Removes a part and the files that were made for it (textures are kept).
    pub fn remove_part(&mut self, slug: &str, part: Part, id: &str) -> Result<()> {
        let addon = self.get(slug).cloned().ok_or("That add-on no longer exists.")?;
        // Deleting a part can't be undone in the editor, so keep a copy of the add-on first.
        crate::safety::backup(&self.root, &addon.dir, slug, &format!("before deleting {id}"))?;
        remove_part_files(&addon, part, id);
        self.update(slug, |m| {
            m.remove(part, id);
            Ok(())
        })
    }

    /// Stops the app from managing a part: its files stay, and you edit them in the Files view.
    pub fn detach_part(&mut self, slug: &str, part: Part, id: &str) -> Result<()> {
        self.update(slug, |m| {
            m.remove(part, id);
            Ok(())
        })
    }

    /// Adds a function that runs every game tick (BP/functions/tick.json).
    pub fn add_tick_function(&mut self, slug: &str, name: &str) -> Result<()> {
        let addon = self.get(slug).cloned().ok_or("That add-on no longer exists.")?;
        let name = name.trim().trim_end_matches(".mcfunction").to_lowercase().replace(' ', "_");
        if name.is_empty() || name.contains("..") || name.starts_with('/') || name.contains('\\') {
            return Err("Give the function a name like main or ruby/tick.".into());
        }
        let functions = addon.bp_dir().join("functions");
        let mut values = read_tick(&addon.bp_dir());
        if values.contains(&name) {
            return Err(format!("\"{name}\" already runs every tick."));
        }
        let file = functions.join(format!("{name}.mcfunction"));
        if !file.exists() {
            fs::create_dir_all(file.parent().unwrap()).map_err(io("create functions folder"))?;
            crate::safety::write_atomic(
                &file,
                format!("# {name}: runs every game tick\n# Put one command per line, e.g.\n# effect @a night_vision 15 0 true\n"),
            )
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

    pub fn set_pack_icon(&mut self, slug: &str, png: &[u8]) -> Result<()> {
        let addon = self.get(slug).cloned().ok_or("That add-on no longer exists.")?;
        let img = image::load_from_memory(png).map_err(|e| format!("That picture can't be read: {e}"))?;
        let img = img.resize_exact(256, 256, image::imageops::FilterType::Nearest);
        for dir in [addon.bp_dir(), addon.rp_dir()] {
            img.save(dir.join("pack_icon.png")).map_err(io("save pack icon"))?;
        }
        Ok(())
    }

    pub fn delete_addon(&mut self, slug: &str) -> Result<()> {
        let addon = self.get(slug).cloned().ok_or("That add-on no longer exists.")?;
        // Only ever remove a folder that sits inside our own addons folder.
        if addon.dir.parent() != Some(self.root.join("addons").as_path()) {
            return Err("Refusing to delete a folder outside the workspace.".into());
        }
        // It goes to Recently deleted, from where it can be brought back for 30 days.
        crate::safety::trash(&self.root, &addon.dir)?;
        self.reload()
    }

    /// Backs up an add-on before a change that removes or replaces content.
    pub fn backup(&self, slug: &str, reason: &str) -> Result<PathBuf> {
        let addon = self.get(slug).ok_or("That add-on no longer exists.")?;
        crate::safety::backup(&self.root, &addon.dir, slug, reason)
    }

    pub fn backups(&self, slug: &str) -> Vec<crate::safety::Backup> {
        crate::safety::list_backups(&self.root, slug)
    }

    pub fn restore_backup(&mut self, slug: &str, zip: &Path) -> Result<()> {
        // A damaged add-on isn't in the list, but its folder can still be restored.
        let dir = match self.get(slug) {
            Some(a) => a.dir.clone(),
            None if self.broken.iter().any(|(s, _)| s == slug) => self.root.join("addons").join(slug),
            None => return Err("That add-on no longer exists.".into()),
        };
        crate::safety::restore_backup(&self.root, &dir, slug, zip)?;
        self.reload()
    }

    pub fn deleted(&self) -> Vec<crate::safety::Deleted> {
        crate::safety::list_trash(&self.root)
    }

    /// Brings a deleted add-on back and returns its slug.
    pub fn restore_deleted(&mut self, path: &Path) -> Result<String> {
        let back = crate::safety::restore_deleted(&self.root, path)?;
        self.reload()?;
        Ok(back.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default())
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

fn remove_part_files(addon: &Addon, part: Part, id: &str) {
    let ns = &addon.meta.namespace;
    let mut files = vec![addon.bp_dir().join(part_bp_file(part, id))];
    match part {
        Part::Block => files.push(addon.bp_dir().join(format!("loot_tables/blocks/{id}.json"))),
        Part::Item => {
            files.push(addon.rp_dir().join(format!("attachables/{id}.json")));
            files.push(addon.bp_dir().join(format!("recipes/{id}_crafting.json")));
        }
        Part::Entity => {
            files.push(addon.rp_dir().join(format!("entity/{id}.entity.json")));
            files.push(addon.rp_dir().join(format!("animations/{ns}_{id}.animation.json")));
            if addon.meta.entities.iter().any(|e| e.id == id && e.model != "custom") {
                files.push(addon.rp_dir().join(format!("models/entity/{ns}_{id}.geo.json")));
            }
            files.push(addon.bp_dir().join(format!("loot_tables/entities/{id}.json")));
            files.push(addon.bp_dir().join(format!("spawn_rules/{id}.json")));
        }
        _ => {}
    }
    for f in files {
        let _ = fs::remove_file(f);
    }
}

fn read_tick(bp: &Path) -> Vec<String> {
    read_json(&bp.join("functions").join("tick.json"))
        .and_then(|v| v.get("values").cloned())
        .and_then(|v| serde_json::from_value::<Vec<String>>(v).ok())
        .unwrap_or_default()
}

/// Makes or updates a manifest, keeping anything in it the app doesn't manage.
fn merge_manifest(path: &Path, m: &AddonMeta, bp: bool) -> Result<()> {
    let mut v = read_json(path).filter(|v| v.is_object()).unwrap_or_else(|| json!({ "format_version": 2 }));
    if v.get("format_version").is_none() {
        v["format_version"] = json!(2);
    }
    let strings = v["format_version"] == json!(3) || v["header"]["version"].is_string();
    let ver = if strings { json!(m.version_string()) } else { json!(m.version) };
    let (uuid, module_uuid, module_type, other) =
        if bp { (&m.bp_uuid, &m.bp_module_uuid, "data", &m.rp_uuid) } else { (&m.rp_uuid, &m.rp_module_uuid, "resources", &m.bp_uuid) };
    if !v["header"].is_object() {
        v["header"] = json!({});
    }
    let h = &mut v["header"];
    h["name"] = json!(if m.imported { m.name.clone() } else { format!("{} {}", m.name, if bp { "BP" } else { "RP" }) });
    h["description"] = json!(m.description);
    h["uuid"] = json!(uuid);
    h["version"] = ver.clone();
    let me = match h.get("min_engine_version") {
        Some(Value::String(_)) => json!(format!("{}.{}.{}", m.min_engine[0], m.min_engine[1], m.min_engine[2])),
        _ => json!(m.min_engine),
    };
    h["min_engine_version"] = me;

    // modules: keep others, make sure ours is there
    let mut modules: Vec<Value> = v["modules"].as_array().cloned().unwrap_or_default();
    modules.retain(|x| x["uuid"] != json!(module_uuid) && !(bp && x["uuid"] == json!(m.script_module_uuid)));
    modules.insert(0, json!({ "type": module_type, "uuid": module_uuid, "version": ver }));
    if bp && m.scripts {
        modules.push(json!({
            "type": "script", "language": "javascript", "uuid": m.script_module_uuid,
            "version": ver, "entry": m.script_entry
        }));
    }
    v["modules"] = json!(modules);

    let mut deps: Vec<Value> = v["dependencies"].as_array().cloned().unwrap_or_default();
    deps.retain(|d| d["uuid"] != json!(other) && !(bp && d["module_name"] == json!("@minecraft/server")));
    deps.insert(0, json!({ "uuid": other, "version": ver }));
    if bp && m.scripts {
        deps.push(json!({ "module_name": "@minecraft/server", "version": m.script_version }));
    }
    v["dependencies"] = json!(deps);
    if !m.author.is_empty() {
        if !v["metadata"].is_object() {
            v["metadata"] = json!({});
        }
        v["metadata"]["authors"] = json!([m.author]);
    }
    write_json(path, &v)
}

/// Updates a texture list (item_texture.json, terrain_texture.json), keeping other entries.
fn merge_texture_list(path: &Path, base: Value, ours: Map<String, Value>) -> Result<()> {
    if ours.is_empty() && !path.exists() {
        return Ok(());
    }
    let mut v = read_json(path).filter(|v| v.is_object()).unwrap_or(base);
    if !v["texture_data"].is_object() {
        v["texture_data"] = json!({});
    }
    for (k, val) in ours {
        v["texture_data"][k] = val;
    }
    write_json(path, &v)
}

/// Writes the lang file: lines the app makes, plus any other lines already in it.
/// Lines for this add-on's namespace that no part makes any more are dropped.
fn merge_lang(path: &Path, ours: &[(String, String)], ns: &str) -> Result<()> {
    let old = fs::read_to_string(path).unwrap_or_default();
    let keys: Vec<&str> = ours.iter().map(|(k, _)| k.as_str()).collect();
    let mine = |k: &str| {
        [format!("item.{ns}:"), format!("tile.{ns}:"), format!("entity.{ns}:"), format!("item.spawn_egg.entity.{ns}:")]
            .iter()
            .any(|p| k.starts_with(p.as_str()))
    };
    let mut out = String::new();
    for (k, v) in ours {
        out.push_str(&format!("{k}={v}\n"));
    }
    for line in old.lines() {
        let key = line.split('=').next().unwrap_or("").trim();
        if line.trim().is_empty() || keys.contains(&key) || mine(key) {
            continue;
        }
        out.push_str(line);
        out.push('\n');
    }
    if let Some(p) = path.parent() {
        fs::create_dir_all(p).map_err(io("create texts"))?;
    }
    crate::safety::write_atomic(path, out).map_err(io("write lang"))
}

fn write_png_if_missing(path: &Path, png: impl FnOnce() -> Vec<u8>) -> Result<()> {
    if !path.exists() {
        fs::create_dir_all(path.parent().unwrap()).map_err(io("create textures"))?;
        crate::safety::write_atomic(path, png()).map_err(io("write texture"))?;
    }
    Ok(())
}

pub const SAMPLE_SCRIPT: &str = r#"import { world, system } from "@minecraft/server";

// Runs once when a player joins the world.
world.afterEvents.playerSpawn.subscribe((event) => {
  if (event.initialSpawn) {
    event.player.sendMessage("Hello from my add-on!");
  }
});

// Runs every second (20 ticks).
system.runInterval(() => {
  // Your code here
}, 20);
"#;

pub const ITEM_SCRIPT: &str = "addon_maker_items.js";

/// Writes the script for item abilities (mace smash, spear lunge) next to the
/// main script, and makes sure the main script loads it.
fn write_item_scripts(addon: &Addon) -> Result<()> {
    let m = &addon.meta;
    let ns = &m.namespace;
    let mut table = Map::new();
    for it in m.items.iter().filter(|i| i.uses_script()) {
        let mut e = Map::new();
        match it.ability.as_str() {
            "smash" => {
                e.insert("smash".into(), json!(true));
            }
            "lunge" => {
                e.insert("lunge".into(), json!(true));
            }
            _ => {}
        }
        if !it.hit_effect.is_empty() {
            e.insert("hit".into(), json!([it.hit_effect, it.hit_seconds.max(1) * 20, it.hit_level.max(1) - 1]));
        }
        if !it.use_effect.is_empty() {
            e.insert("use".into(), json!([it.use_effect, it.use_seconds.max(1) * 20, it.use_level.max(1) - 1]));
        }
        table.insert(format!("{ns}:{}", it.id), Value::Object(e));
    }
    let main = addon.bp_dir().join(&m.script_entry);
    let file = main.parent().unwrap_or(&addon.bp_dir()).join(ITEM_SCRIPT);
    if !m.scripts || (table.is_empty() && !file.exists()) {
        return Ok(());
    }
    let items = serde_json::to_string_pretty(&Value::Object(table)).map_err(io("json"))?;
    let text = ITEM_SCRIPT_TEMPLATE.replace("ITEMS_TABLE", &items);
    fs::create_dir_all(file.parent().unwrap()).map_err(io("create scripts"))?;
    crate::safety::write_atomic(&file, text).map_err(io("write item script"))?;
    let line = format!("import \"./{ITEM_SCRIPT}\";");
    let current = fs::read_to_string(&main).unwrap_or_default();
    if !current.contains(ITEM_SCRIPT) {
        crate::safety::write_atomic(&main, format!("{line}\n{current}")).map_err(io("write script"))?;
    }
    Ok(())
}

const ITEM_SCRIPT_TEMPLATE: &str = r#"// Made by Fire Maker for the item abilities and effects you picked. It is
// rewritten each time you save an item, so put your own code in your main script.
import { world, system, EquipmentSlot, EntityDamageCause } from "@minecraft/server";

// Item id -> what it does. hit/use: [effect, ticks, amplifier].
const ITEMS = ITEMS_TABLE;
const lastLunge = new Map();

function heldItem(player) {
  try {
    return player.getComponent("minecraft:equippable")?.getEquipment(EquipmentSlot.Mainhand);
  } catch {
    return undefined;
  }
}

world.afterEvents.entityHitEntity.subscribe((event) => {
  const player = event.damagingEntity;
  if (player?.typeId !== "minecraft:player") return;
  const item = heldItem(player);
  const info = item && ITEMS[item.typeId];
  if (!info) return;
  system.run(() => {
    try {
      // Smash: hitting while falling does extra damage, more the faster you fall.
      if (info.smash) {
        const speed = -player.getVelocity().y;
        if (speed >= 0.3) {
          const bonus = Math.min(40, Math.round(speed * 10));
          event.hitEntity.applyDamage(bonus, { cause: EntityDamageCause.entityAttack, damagingEntity: player });
          // Like the vanilla mace, a smash saves you from the fall.
          player.addEffect("slow_falling", 20, { showParticles: false });
        }
      }
      // Effect on the mob or player you hit.
      if (info.hit) {
        event.hitEntity.addEffect(info.hit[0], info.hit[1], { amplifier: info.hit[2] });
      }
    } catch {}
  });
});

world.afterEvents.itemUse.subscribe((event) => {
  const player = event.source;
  const info = ITEMS[event.itemStack.typeId];
  if (!info) return;
  try {
    // Lunge: using the item pushes you forward. Once a second at most.
    if (info.lunge) {
      const last = lastLunge.get(player.id) ?? -100;
      if (system.currentTick - last >= 20) {
        lastLunge.set(player.id, system.currentTick);
        const dir = player.getViewDirection();
        player.applyKnockback({ x: dir.x * 2.2, z: dir.z * 2.2 }, 0.3);
      }
    }
    // Effect on you when you use it.
    if (info.use) {
      player.addEffect(info.use[0], info.use[1], { amplifier: info.use[2] });
    }
  } catch {}
});
"#;

/// Writes every generated file of an add-on from its `addon.json` data.
pub fn write_addon(addon: &Addon) -> Result<()> {
    let m = &addon.meta;
    let ns = &m.namespace;
    let bp = addon.bp_dir();
    let rp = addon.rp_dir();
    fs::create_dir_all(&bp).map_err(io("create behavior pack"))?;
    fs::create_dir_all(&rp).map_err(io("create resource pack"))?;
    write_json(&addon.dir.join("addon.json"), &serde_json::to_value(m).map_err(io("json"))?)?;
    merge_manifest(&bp.join("manifest.json"), m, true)?;
    merge_manifest(&rp.join("manifest.json"), m, false)?;

    for dir in [&bp, &rp] {
        write_png_if_missing(&dir.join("pack_icon.png"), crate::art::pack_icon_png)?;
    }
    if m.scripts {
        let main = bp.join(&m.script_entry);
        if !main.exists() {
            fs::create_dir_all(main.parent().unwrap()).map_err(io("create scripts"))?;
            crate::safety::write_atomic(&main, SAMPLE_SCRIPT).map_err(io("write script"))?;
        }
    }

    // Texts
    let mut lang = vec![("pack.name".to_string(), m.name.clone()), ("pack.description".to_string(), m.description.clone())];
    for it in &m.items {
        lang.push((format!("item.{ns}:{}.name", it.id), it.display_name.clone()));
    }
    for b in &m.blocks {
        lang.push((format!("tile.{ns}:{}.name", b.id), b.display_name.clone()));
    }
    for e in &m.entities {
        lang.push((format!("entity.{ns}:{}.name", e.id), e.display_name.clone()));
        lang.push((format!("item.spawn_egg.entity.{ns}:{}.name", e.id), format!("Spawn {}", e.display_name)));
    }
    for dir in [&bp, &rp] {
        merge_lang(&dir.join("texts/en_US.lang"), &lang, if m.imported { "\u{0}" } else { ns })?;
        let langs = dir.join("texts/languages.json");
        if !langs.exists() {
            write_json(&langs, &json!(["en_US"]))?;
        }
    }

    // Items
    let mut item_tex = Map::new();
    for it in &m.items {
        write_json(&bp.join(part_bp_file(Part::Item, &it.id)), &content::item_json(ns, it)?)?;
        let key = format!("{ns}_{}", it.id);
        // An item still showing the game's own picture points at it; Minecraft finds it in its
        // own resource pack, so nothing of the game's is copied into the add-on.
        if it.game_texture.is_empty() {
            write_png_if_missing(&rp.join(format!("textures/items/{key}.png")), || crate::templates::icon(it).png())?;
            item_tex.insert(key.clone(), json!({ "textures": format!("textures/items/{key}") }));
        } else {
            item_tex.insert(key.clone(), json!({ "textures": it.game_texture }));
        }
        let attachable = rp.join(format!("attachables/{}.json", it.id));
        match content::armor_attachable_json(ns, it) {
            Some(v) => {
                write_json(&attachable, &v)?;
                if it.game_worn.is_empty() {
                    write_png_if_missing(&rp.join(format!("textures/models/armor/{key}.png")), || crate::templates::armor_layer(it).png())?;
                }
            }
            None => {
                let _ = fs::remove_file(&attachable);
            }
        }
    }
    for it in &m.items {
        let craft = bp.join(format!("recipes/{}_crafting.json", it.id));
        match it.craft_recipe(ns) {
            Some(r) => write_json(&craft, &content::recipe_json(ns, &r)?)?,
            None => {
                let _ = fs::remove_file(&craft);
            }
        }
    }
    write_item_scripts(addon)?;
    merge_texture_list(&rp.join("textures/item_texture.json"), json!({ "resource_pack_name": m.name, "texture_name": "atlas.items" }), item_tex)?;

    // Blocks
    let mut terrain = Map::new();
    let mut sounds = Map::new();
    for b in &m.blocks {
        write_json(&bp.join(part_bp_file(Part::Block, &b.id)), &content::block_json(ns, b)?)?;
        let loot = bp.join(format!("loot_tables/blocks/{}.json", b.id));
        match content::block_loot_json(b) {
            Some(v) => write_json(&loot, &v)?,
            None => {
                let _ = fs::remove_file(&loot);
            }
        }
        for (i, key) in b.texture_keys(ns).into_iter().enumerate() {
            if let Some(rel) = b.game_textures.get(i).filter(|s| !s.is_empty()) {
                terrain.insert(key.clone(), json!({ "textures": rel }));
                continue;
            }
            let seed = format!("{}{}", b.id, ["", "_top", "_bottom"][i]);
            let face = if b.top_bottom { ["Sides", "Top", "Bottom"][i] } else { "All sides" };
            write_png_if_missing(&rp.join(format!("textures/blocks/{key}.png")), || {
                if b.look.is_empty() { crate::art::block_placeholder(&seed) } else { crate::picker::block_face(&b.look, &b.id, face) }.png()
            })?;
            terrain.insert(key.clone(), json!({ "textures": format!("textures/blocks/{key}") }));
        }
        sounds.insert(format!("{ns}:{}", b.id), json!({ "sound": b.sound }));
    }
    merge_texture_list(
        &rp.join("textures/terrain_texture.json"),
        json!({ "resource_pack_name": m.name, "texture_name": "atlas.terrain", "padding": 8, "num_mip_levels": 4 }),
        terrain,
    )?;
    let blocks_json = rp.join("blocks.json");
    if !sounds.is_empty() || blocks_json.exists() {
        let mut v = read_json(&blocks_json).filter(|v| v.is_object()).unwrap_or_else(|| json!({ "format_version": [1, 1, 0] }));
        for (k, s) in sounds {
            v[k] = s;
        }
        write_json(&blocks_json, &v)?;
    }

    // Entities
    for e in &m.entities {
        let key = format!("{ns}_{}", e.id);
        write_json(&bp.join(part_bp_file(Part::Entity, &e.id)), &content::entity_behavior_json(ns, e)?)?;
        write_json(&rp.join(format!("entity/{}.entity.json", e.id)), &content::entity_client_json(ns, e))?;
        let anim = rp.join(format!("animations/{key}.animation.json"));
        match (e.model == "custom").then(|| crate::model_templates::animation_json(&e.motion, ns, &e.id)).flatten() {
            Some(v) => write_json(&anim, &v)?,
            None => {
                let _ = fs::remove_file(&anim);
            }
        }
        if e.model != "custom" {
            write_json(&rp.join(format!("models/entity/{key}.geo.json")), &content::entity_geometry_json(ns, e))?;
        }
        write_png_if_missing(&rp.join(format!("textures/entity/{key}.png")), || crate::art::entity_placeholder(&e.egg_base, &e.egg_spots).png())?;
        let loot = bp.join(format!("loot_tables/entities/{}.json", e.id));
        if e.drops.iter().any(|d| !d.item.trim().is_empty()) {
            write_json(&loot, &content::loot_table(&e.drops))?;
        } else {
            let _ = fs::remove_file(&loot);
        }
        let spawn = bp.join(format!("spawn_rules/{}.json", e.id));
        if e.spawn.enabled {
            write_json(&spawn, &content::spawn_rules_json(ns, e))?;
        } else {
            let _ = fs::remove_file(&spawn);
        }
    }

    // Recipes
    for r in &m.recipes {
        write_json(&bp.join(part_bp_file(Part::Recipe, &r.id)), &content::recipe_json(ns, r)?)?;
    }
    Ok(())
}

fn add_dir_to_zip<W: Write + std::io::Seek>(zip: &mut zip::ZipWriter<W>, dir: &Path, prefix: &str) -> Result<()> {
    let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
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

/// Every file in a pack folder, relative to it, sorted.
pub fn list_files(dir: &Path) -> Vec<PathBuf> {
    fn walk(base: &Path, dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(entries) = fs::read_dir(dir) else { return };
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(base, &p, out);
            } else if let Ok(rel) = p.strip_prefix(base) {
                out.push(rel.to_path_buf());
            }
        }
    }
    let mut out = vec![];
    walk(dir, dir, &mut out);
    out.sort();
    out
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::content::*;
    use std::io::Read;

    pub(crate) fn ws() -> (tempfile::TempDir, Workspace) {
        let t = tempfile::tempdir().unwrap();
        let w = Workspace::open(t.path()).unwrap();
        (t, w)
    }

    pub(crate) fn new(name: &str) -> NewAddon {
        NewAddon { name: name.into(), author: "Ayub".into(), description: "test".into(), ..Default::default() }
    }

    pub(crate) fn item(name: &str) -> PartDef {
        PartDef::Item(ItemDef { display_name: name.into(), ..Default::default() })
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
    fn json_with_comments() {
        let v = parse_json_lenient("// hi\n{ \"a\": \"http://x\", /* b */ \"c\": 1 }").unwrap();
        assert_eq!(v["a"], "http://x");
        assert_eq!(v["c"], 1);
    }

    #[test]
    fn create_writes_valid_linked_manifests() {
        let (_t, mut w) = ws();
        let slug = w.create_addon(&new("Ruby Tools")).unwrap();
        let a = w.get(&slug).unwrap();
        assert_eq!(a.meta.namespace, "ayub");
        let bp = read_json(&a.bp_dir().join("manifest.json")).unwrap();
        let rp = read_json(&a.rp_dir().join("manifest.json")).unwrap();
        assert_eq!(bp["format_version"], 2);
        assert_eq!(bp["header"]["name"], "Ruby Tools BP");
        assert_eq!(bp["modules"][0]["type"], "data");
        assert_eq!(rp["modules"][0]["type"], "resources");
        assert_eq!(bp["dependencies"][0]["uuid"], rp["header"]["uuid"]);
        assert_eq!(rp["dependencies"][0]["uuid"], bp["header"]["uuid"]);
        let ids = [&a.meta.bp_uuid, &a.meta.bp_module_uuid, &a.meta.rp_uuid, &a.meta.rp_module_uuid, &a.meta.script_module_uuid];
        for (i, x) in ids.iter().enumerate() {
            assert!(uuid::Uuid::parse_str(x).is_ok());
            for y in &ids[i + 1..] {
                assert_ne!(x, y);
            }
        }
        assert!(a.pack_icon().exists());
        assert!(a.rp_dir().join("texts/en_US.lang").exists());
    }

    #[test]
    fn scripts_toggle_updates_manifest() {
        let (_t, mut w) = ws();
        let slug = w.create_addon(&new("Scripted")).unwrap();
        let mut m = w.get(&slug).unwrap().meta.clone();
        m.scripts = true;
        m.version = [1, 2, 0];
        w.save_settings(&slug, &m).unwrap();
        let a = w.get(&slug).unwrap().clone();
        let bp = read_json(&a.bp_dir().join("manifest.json")).unwrap();
        assert_eq!(bp["modules"][1]["type"], "script");
        assert_eq!(bp["modules"][1]["entry"], "scripts/main.js");
        assert_eq!(bp["dependencies"][1]["module_name"], "@minecraft/server");
        assert_eq!(bp["header"]["version"], json!([1, 2, 0]));
        assert!(a.bp_dir().join("scripts/main.js").exists());
        m.scripts = false;
        w.save_settings(&slug, &m).unwrap();
        let bp = read_json(&a.bp_dir().join("manifest.json")).unwrap();
        assert_eq!(bp["modules"].as_array().unwrap().len(), 1);
        assert_eq!(bp["dependencies"].as_array().unwrap().len(), 1);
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
    fn edit_and_rename_parts() {
        let (_t, mut w) = ws();
        let slug = w.create_addon(&new("Gems")).unwrap();
        let id = w.save_part(&slug, None, item("Ruby Gem")).unwrap();
        assert_eq!(id, "ruby_gem");
        assert!(w.save_part(&slug, None, item("Ruby Gem")).is_err(), "duplicate id must fail");
        let a = w.get(&slug).unwrap().clone();
        let tex = a.rp_dir().join("textures/items/ayub_ruby_gem.png");
        assert!(tex.exists());
        crate::safety::write_atomic(&tex, crate::art::item_placeholder_png("painted")).unwrap();
        // edit: rename and add durability
        let mut def = ItemDef { id: "ruby".into(), display_name: "Ruby".into(), durability: 100, ..Default::default() };
        let new_id = w.save_part(&slug, Some("ruby_gem"), PartDef::Item(def.clone())).unwrap();
        assert_eq!(new_id, "ruby");
        assert!(!a.bp_dir().join("items/ruby_gem.json").exists());
        let j = read_json(&a.bp_dir().join("items/ruby.json")).unwrap();
        assert_eq!(j["minecraft:item"]["components"]["minecraft:durability"]["max_durability"], 100);
        assert_eq!(fs::read(a.rp_dir().join("textures/items/ayub_ruby.png")).unwrap(), crate::art::item_placeholder_png("painted"), "texture moved");
        let lang = fs::read_to_string(a.rp_dir().join("texts/en_US.lang")).unwrap();
        assert!(lang.contains("item.ayub:ruby.name=Ruby"));
        assert!(!lang.contains("ruby_gem"), "{lang}");
        def.extra = "{nope".into();
        assert!(w.save_part(&slug, Some("ruby"), PartDef::Item(def)).is_err());
        // a file the app didn't make blocks a new part with the same id
        crate::safety::write_atomic(a.bp_dir().join("items/custom.json"), "{}").unwrap();
        assert!(w.save_part(&slug, None, item("Custom")).is_err());
        w.detach_part(&slug, Part::Item, "ruby").unwrap();
        assert!(a.bp_dir().join("items/ruby.json").exists(), "detached files stay");
        assert!(w.get(&slug).unwrap().meta.items.is_empty());
    }

    #[test]
    fn templates_write_armor_and_ability_scripts() {
        let (_d, mut w) = ws();
        let slug = w.create_addon(&new("Gear")).unwrap();
        let mut chest = crate::templates::build("chestplate", "diamond");
        chest.id = "dia_chest".into();
        w.save_part(&slug, None, PartDef::Item(chest)).unwrap();
        let a = w.get(&slug).unwrap().clone();
        assert!(a.rp_dir().join("attachables/dia_chest.json").exists());
        assert!(a.rp_dir().join(format!("textures/models/armor/{}_dia_chest.png", a.meta.namespace)).exists());
        assert!(!a.meta.scripts, "armor needs no script");

        let mut mace = crate::templates::build("mace", "");
        mace.id = "mace".into();
        w.save_part(&slug, None, PartDef::Item(mace)).unwrap();
        let a = w.get(&slug).unwrap().clone();
        assert!(a.meta.scripts, "the smash ability turns scripts on");
        let main = fs::read_to_string(a.bp_dir().join(&a.meta.script_entry)).unwrap();
        assert!(main.starts_with("import \"./addon_maker_items.js\";"));
        let items = fs::read_to_string(a.bp_dir().join("scripts/addon_maker_items.js")).unwrap();
        assert!(items.contains(&format!("\"{}:mace\": {{\n    \"smash\": true", a.meta.namespace)), "{items}");
        // Saving again doesn't add a second import.
        w.save_part(&slug, Some("mace"), PartDef::Item(a.meta.items[1].clone())).unwrap();
        let main = fs::read_to_string(a.bp_dir().join(&a.meta.script_entry)).unwrap();
        assert_eq!(main.matches("addon_maker_items.js").count(), 1);

        w.remove_part(&slug, Part::Item, "dia_chest").unwrap();
        assert!(!a.rp_dir().join("attachables/dia_chest.json").exists());
    }

    #[test]
    fn item_crafting_and_effects() {
        let (_d, mut w) = ws();
        let slug = w.create_addon(&new("Craft")).unwrap();
        let mut sword = crate::templates::build("sword", "iron");
        sword.id = "s".into();
        sword.craft = true;
        sword.craft_grid = vec!["".into(), "iron_ingot".into(), "".into(), "".into(), "iron_ingot".into(), "".into(), "".into(), "stick".into(), "".into()];
        sword.hit_effect = "poison".into();
        w.save_part(&slug, None, PartDef::Item(sword)).unwrap();
        let a = w.get(&slug).unwrap().clone();
        let r = read_json(&a.bp_dir().join("recipes/s_crafting.json")).unwrap();
        assert_eq!(r["minecraft:recipe_shaped"]["result"]["item"], format!("{}:s", a.meta.namespace));
        let js = fs::read_to_string(a.bp_dir().join("scripts/addon_maker_items.js")).unwrap();
        assert!(js.contains("\"poison\""), "{js}");
        assert!(a.meta.scripts);
        let mut it = a.meta.items[0].clone();
        it.craft = false;
        w.save_part(&slug, Some("s"), PartDef::Item(it)).unwrap();
        assert!(!a.bp_dir().join("recipes/s_crafting.json").exists());
    }

    #[test]
    fn tick_functions() {
        let (_t, mut w) = ws();
        let slug = w.create_addon(&new("Ticks")).unwrap();
        w.add_tick_function(&slug, "main").unwrap();
        assert!(w.add_tick_function(&slug, "main").is_err());
        w.add_tick_function(&slug, "ruby/loop").unwrap();
        let a = w.get(&slug).unwrap().clone();
        assert_eq!(a.tick_functions(), vec!["main", "ruby/loop"]);
        assert!(a.bp_dir().join("functions/ruby/loop.mcfunction").exists());
        assert!(w.add_tick_function(&slug, "../x").is_err());
        w.remove_tick_function(&slug, "main").unwrap();
        assert_eq!(w.get(&slug).unwrap().tick_functions(), vec!["ruby/loop"]);
    }

    #[test]
    fn everything_exports() {
        let (_t, mut w) = ws();
        let slug = w.create_addon(&new("Ruby")).unwrap();
        w.save_part(&slug, None, item("Ruby")).unwrap();
        let block = BlockDef {
            display_name: "Ruby Block".into(),
            top_bottom: true,
            drops: "item".into(),
            drop_item: "ayub:ruby".into(),
            drop_max: 3,
            ..Default::default()
        };
        w.save_part(&slug, None, PartDef::Block(block)).unwrap();
        assert!(
            w.save_part(&slug, None, PartDef::Block(BlockDef { id: "ruby".into(), display_name: "x".into(), ..Default::default() })).is_err(),
            "block id clashes with item id"
        );
        let mut golem = EntityDef { display_name: "Ruby Golem".into(), ..Default::default() };
        golem.drops.push(DropDef { item: "ayub:ruby".into(), ..Default::default() });
        golem.spawn.enabled = true;
        w.save_part(&slug, None, PartDef::Entity(golem)).unwrap();
        let mut grid = vec!["ayub:ruby".to_string(); 9];
        grid[4] = "diamond".into();
        let rid = w
            .save_part(
                &slug,
                None,
                PartDef::Recipe(RecipeDef { id: "".into(), kind: RecipeKind::Shaped, grid: grid.clone(), result: "ayub:ruby_block".into(), count: 1 }),
            )
            .unwrap();
        let rid2 = w
            .save_part(&slug, None, PartDef::Recipe(RecipeDef { id: "".into(), kind: RecipeKind::Shaped, grid, result: "ayub:ruby_block".into(), count: 2 }))
            .unwrap();
        assert_ne!(rid, rid2);
        let a = w.get(&slug).unwrap().clone();
        assert_eq!(a.meta.part_count(), 5);
        for f in [
            "BP/blocks/ruby_block.json",
            "BP/loot_tables/blocks/ruby_block.json",
            "BP/entities/ruby_golem.json",
            "BP/loot_tables/entities/ruby_golem.json",
            "BP/spawn_rules/ruby_golem.json",
            "BP/recipes/ruby_block.json",
            "RP/entity/ruby_golem.entity.json",
            "RP/models/entity/ayub_ruby_golem.geo.json",
            "RP/textures/entity/ayub_ruby_golem.png",
            "RP/textures/blocks/ayub_ruby_block.png",
            "RP/textures/blocks/ayub_ruby_block_top.png",
            "RP/textures/terrain_texture.json",
            "RP/blocks.json",
        ] {
            assert!(a.dir.join(f).exists(), "{f} missing");
        }
        let lang = fs::read_to_string(a.rp_dir().join("texts/en_US.lang")).unwrap();
        assert!(lang.contains("tile.ayub:ruby_block.name=Ruby Block"));
        assert!(lang.contains("entity.ayub:ruby_golem.name=Ruby Golem"));
        let out = w.export(&slug).unwrap();
        let mut z = zip::ZipArchive::new(fs::File::open(&out).unwrap()).unwrap();
        let names: Vec<String> = z.file_names().map(|n| n.unwrap().to_string()).collect();
        assert!(names.contains(&"Ruby BP/entities/ruby_golem.json".to_string()), "{names:?}");
        assert!(names.contains(&"Ruby RP/manifest.json".to_string()));
        let mut s = String::new();
        z.by_name("Ruby BP/manifest.json").unwrap().read_to_string(&mut s).unwrap();
        assert!(serde_json::from_str::<Value>(&s).is_ok());
        w.remove_part(&slug, Part::Entity, "ruby_golem").unwrap();
        assert!(!a.dir.join("BP/entities/ruby_golem.json").exists());
        assert!(!a.dir.join("BP/spawn_rules/ruby_golem.json").exists());
        assert_eq!(w.exported_files().len(), 1);
    }

    #[test]
    fn keeps_files_it_did_not_make() {
        let (_t, mut w) = ws();
        let slug = w.create_addon(&new("Mixed")).unwrap();
        let a = w.get(&slug).unwrap().clone();
        // pretend another tool added things
        crate::safety::write_atomic(a.rp_dir().join("texts/en_US.lang"), "pack.name=old\nitem.other:thing.name=Thing\n").unwrap();
        write_json(
            &a.rp_dir().join("textures/item_texture.json"),
            &json!({"resource_pack_name":"x","texture_name":"atlas.items","texture_data":{"other_thing":{"textures":"textures/items/thing"}}}),
        )
        .unwrap();
        let mut man = read_json(&a.bp_dir().join("manifest.json")).unwrap();
        man["capabilities"] = json!(["script_eval"]);
        write_json(&a.bp_dir().join("manifest.json"), &man).unwrap();
        w.save_part(&slug, None, item("Ruby")).unwrap();
        let lang = fs::read_to_string(a.rp_dir().join("texts/en_US.lang")).unwrap();
        assert!(lang.contains("item.other:thing.name=Thing"));
        assert!(lang.contains("pack.name=Mixed"));
        assert!(!lang.contains("pack.name=old"));
        let tex = read_json(&a.rp_dir().join("textures/item_texture.json")).unwrap();
        assert!(tex["texture_data"]["other_thing"].is_object());
        assert!(tex["texture_data"]["ayub_ruby"].is_object());
        let man = read_json(&a.bp_dir().join("manifest.json")).unwrap();
        assert_eq!(man["capabilities"][0], "script_eval");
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
        let png = crate::art::item_placeholder_png("icon");
        w.set_pack_icon(&slug, &png).unwrap();
        assert_eq!(image::open(w.get(&slug).unwrap().pack_icon()).unwrap().width(), 256);
        w.delete_addon(&slug).unwrap();
        assert!(w.addons.is_empty());
    }

    #[test]
    fn damaged_addons_are_reported_and_deleted_ones_come_back() {
        let (_t, mut w) = ws();
        let slug = w.create_addon(&new("Ruby Tools")).unwrap();
        let other = w.create_addon(&new("Jade")).unwrap();
        // A damaged addon.json is listed as broken, not silently hidden.
        let dir = w.get(&other).unwrap().dir.clone();
        crate::safety::write_atomic(dir.join("addon.json"), "{ not json").unwrap();
        w.reload().unwrap();
        assert!(w.get(&other).is_none());
        assert_eq!(w.broken.len(), 1);
        assert_eq!(w.broken[0].0, other);
        // Deleting an add-on moves it to Recently deleted.
        w.save_part(&slug, None, item("Ruby")).unwrap();
        w.delete_addon(&slug).unwrap();
        assert!(w.get(&slug).is_none());
        let gone = w.deleted();
        assert_eq!(gone.len(), 1);
        let back = w.restore_deleted(&gone[0].path).unwrap();
        assert_eq!(w.get(&back).unwrap().meta.items.len(), 1, "it comes back whole");
        // Deleting a part makes a backup first.
        w.remove_part(&back, Part::Item, "ruby").unwrap();
        assert!(w.backups(&back).iter().any(|b| b.reason.starts_with("before deleting")));
        let b = w.backups(&back)[0].path.clone();
        w.restore_backup(&back, &b).unwrap();
        assert_eq!(w.get(&back).unwrap().meta.items.len(), 1, "the backup brings the part back");
    }
}
