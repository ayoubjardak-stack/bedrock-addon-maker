//! Item pictures for the app: Minecraft's own textures read from the game installed on this PC,
//! the pictures the user imported (their library), and the app's drawn icons as a fallback.
//! Nothing of Minecraft is shipped with the app: its files are only read where the game keeps them.

use crate::art::Pixels;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};

/// Minecraft's vanilla resource pack on this PC, indexed by name.
#[derive(Clone, Default)]
pub struct GameArt {
    pub root: PathBuf,
    /// item_texture.json names and textures/items file names, to png paths.
    items: HashMap<String, PathBuf>,
    /// textures/blocks file names, to png paths.
    blocks: HashMap<String, PathBuf>,
}

/// The folders where Windows keeps Minecraft Bedrock.
fn candidates() -> Vec<PathBuf> {
    let mut out = vec![];
    if let Some(p) = std::env::var_os("FIRE_MAKER_MINECRAFT_ART") {
        out.push(PathBuf::from(p));
    }
    #[cfg(windows)]
    {
        for d in b'C'..=b'Z' {
            let drive = format!("{}:\\", d as char);
            for game in ["Minecraft for Windows", "Minecraft Preview for Windows"] {
                out.push(PathBuf::from(&drive).join("XboxGames").join(game).join("Content"));
            }
        }
        for base in [r"C:\Program Files\WindowsApps", r"C:\Program Files\Microsoft Games"] {
            if let Ok(rd) = std::fs::read_dir(base) {
                for e in rd.flatten() {
                    let n = e.file_name().to_string_lossy().to_lowercase();
                    if n.starts_with("microsoft.minecraftuwp") || n.contains("minecraft") {
                        out.push(e.path());
                    }
                }
            }
        }
    }
    out
}

/// The vanilla pack inside a folder the user picked, wherever in the game's folders they picked.
pub fn vanilla_in(dir: &Path) -> Option<PathBuf> {
    let tries = [
        dir.to_path_buf(),
        dir.join("vanilla"),
        dir.join("resource_packs").join("vanilla"),
        dir.join("data").join("resource_packs").join("vanilla"),
        dir.join("Content").join("data").join("resource_packs").join("vanilla"),
    ];
    tries.into_iter().find(|p| p.join("textures").join("items").is_dir())
}

fn pngs(dir: &Path) -> HashMap<String, PathBuf> {
    let mut out = HashMap::new();
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.extension().and_then(|x| x.to_str()).is_some_and(|x| x.eq_ignore_ascii_case("png")) {
                if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
                    out.insert(stem.to_lowercase(), p);
                }
            }
        }
    }
    out
}

impl GameArt {
    pub fn open(root: &Path) -> Option<GameArt> {
        let root = vanilla_in(root)?;
        let mut items = pngs(&root.join("textures").join("items"));
        let blocks = pngs(&root.join("textures").join("blocks"));
        // item_texture.json names the pictures of items whose file names differ.
        if let Some(v) = std::fs::read_to_string(root.join("textures").join("item_texture.json")).ok().and_then(|t| crate::project::parse_json_lenient(&t).ok()) {
            if let Some(map) = v["texture_data"].as_object() {
                for (name, entry) in map {
                    let t = &entry["textures"];
                    let first = t.as_str().or_else(|| t.as_array().and_then(|a| a.first()).and_then(|x| x.as_str().or_else(|| x["path"].as_str()))).or_else(|| t["path"].as_str());
                    if let Some(rel) = first {
                        let png = root.join(format!("{rel}.png"));
                        if png.is_file() {
                            items.entry(name.to_lowercase()).or_insert(png);
                        }
                    }
                }
            }
        }
        (!items.is_empty()).then_some(GameArt { root, items, blocks })
    }

    /// Finds the game: the folder from Settings first, then where Windows installs it.
    pub fn find(picked: Option<&Path>) -> Option<GameArt> {
        picked.map(Path::to_path_buf).into_iter().chain(candidates()).find_map(|p| GameArt::open(&p))
    }

    pub fn item_count(&self) -> usize {
        self.items.len()
    }

    /// The png of a Minecraft item or block id, like "minecraft:golden_apple" or "oak_log".
    pub fn path_for(&self, id: &str) -> Option<PathBuf> {
        let id = id.trim().to_lowercase();
        let id = id.strip_prefix("minecraft:").unwrap_or(&id);
        if id.is_empty() || id.contains(':') {
            return None;
        }
        // "golden_apple" is drawn as "apple_golden", "oak_log" as "log_oak" and so on.
        let swapped = id.split_once('_').map(|(a, b)| format!("{b}_{a}"));
        let names: Vec<String> = [Some(id.to_string()), swapped].into_iter().flatten().collect();
        for n in &names {
            if let Some(p) = self.items.get(n) {
                return Some(p.clone());
            }
        }
        for n in &names {
            for k in [n.clone(), format!("{n}_side"), format!("{n}_top"), format!("{n}_front")] {
                if let Some(p) = self.blocks.get(&k) {
                    return Some(p.clone());
                }
            }
        }
        None
    }

    /// Every item picture, by file name, for the texture library.
    pub fn item_pictures(&self) -> Vec<(String, PathBuf)> {
        let dir = self.root.join("textures").join("items");
        let mut v: Vec<(String, PathBuf)> = pngs(&dir).into_iter().collect();
        v.sort();
        v
    }
}

// ---------------------------------------------------------------- the user's library

/// Copies an imported picture into the library folder, unless the same picture is there.
/// Returns its place in the library.
pub fn add_to_library(dir: &Path, name: &str, bytes: &[u8]) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    for e in std::fs::read_dir(dir)?.flatten() {
        if std::fs::read(e.path()).is_ok_and(|b| b == bytes) {
            return Ok(e.path());
        }
    }
    let base: String = name.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' || c == ' ' { c } else { '_' }).collect();
    let base = if base.trim().is_empty() { "picture".to_string() } else { base.trim().to_string() };
    let mut path = dir.join(format!("{base}.png"));
    let mut n = 2;
    while path.exists() {
        path = dir.join(format!("{base} {n}.png"));
        n += 1;
    }
    std::fs::write(&path, bytes)?;
    Ok(path)
}

/// The pictures in the library folder, newest first.
pub fn library_pictures(dir: &Path) -> Vec<(String, PathBuf)> {
    let mut v: Vec<(std::time::SystemTime, String, PathBuf)> = pngs(dir)
        .into_values()
        .map(|p| {
            let t = std::fs::metadata(&p).and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH);
            let name = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            (t, name, p)
        })
        .collect();
    v.sort_by(|a, b| b.0.cmp(&a.0));
    v.into_iter().map(|(_, n, p)| (n, p)).collect()
}

// ---------------------------------------------------------------- shared store for the screens

/// What the editors use to draw item pictures. The app fills it in.
#[derive(Default)]
pub struct Store {
    pub game: Option<GameArt>,
    /// The library folder (inside the workspace).
    pub library: PathBuf,
    /// Goes up each time the library changes, so screens reload it.
    pub library_gen: u64,
    /// This add-on's own item ids ("ns:id") to their texture files.
    pub own: HashMap<String, PathBuf>,
    cache: HashMap<String, egui::TextureHandle>,
}

pub static STORE: LazyLock<Mutex<Store>> = LazyLock::new(|| Mutex::new(Store::default()));

pub fn store() -> std::sync::MutexGuard<'static, Store> {
    STORE.lock().unwrap_or_else(|e| e.into_inner())
}

/// A sharp texture for any picture.
pub fn texture(ctx: &egui::Context, key: &str, px: &Pixels) -> egui::TextureHandle {
    ctx.load_texture(key, egui::ColorImage::from_rgba_unmultiplied([px.w, px.h], &px.flat()), egui::TextureOptions::NEAREST)
}

/// The picture of an item id: the add-on's own texture, Minecraft's from this PC, or a drawn one.
pub fn icon(ctx: &egui::Context, id: &str) -> egui::TextureId {
    let mut s = store();
    let key = format!("{}|{}", id, s.game.as_ref().map(|g| g.root.display().to_string()).unwrap_or_default());
    if let Some(t) = s.cache.get(&key) {
        return t.id();
    }
    let from_file = s.own.get(id).cloned().or_else(|| s.game.as_ref().and_then(|g| g.path_for(id)));
    let px = from_file.and_then(|p| std::fs::read(p).ok()).and_then(|b| Pixels::from_png(&b)).unwrap_or_else(|| crate::templates::vanilla_icon(id));
    let t = texture(ctx, &format!("icon:{key}"), &px);
    let tid = t.id();
    s.cache.insert(key, t);
    tid
}

/// Forgets loaded pictures, after the game folder or an add-on's textures changed.
pub fn forget_icons() {
    store().cache.clear();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A made-up game folder with pictures drawn by the app (no Minecraft files).
    fn fake_game() -> tempfile::TempDir {
        let t = tempfile::tempdir().unwrap();
        let v = t.path().join("Content/data/resource_packs/vanilla/textures");
        std::fs::create_dir_all(v.join("items")).unwrap();
        std::fs::create_dir_all(v.join("blocks")).unwrap();
        let png = crate::art::item_placeholder_png("x");
        for n in ["diamond", "apple_golden", "stick"] {
            std::fs::write(v.join("items").join(format!("{n}.png")), &png).unwrap();
        }
        std::fs::write(v.join("items/totem.png"), &png).unwrap();
        std::fs::write(v.join("blocks/log_oak.png"), &png).unwrap();
        std::fs::write(v.join("blocks/glass.png"), &png).unwrap();
        // A comment, like the game's own files have.
        std::fs::write(v.join("item_texture.json"), "// made up\n{ \"texture_data\": { \"totem_of_undying\": { \"textures\": \"textures/items/totem\" } } }").unwrap();
        t
    }

    #[test]
    fn finds_textures_for_ids() {
        let t = fake_game();
        let g = GameArt::find(Some(t.path())).expect("found from the game folder");
        assert!(g.path_for("minecraft:diamond").unwrap().ends_with("diamond.png"));
        assert!(g.path_for("golden_apple").unwrap().ends_with("apple_golden.png"));
        assert!(g.path_for("totem_of_undying").unwrap().ends_with("totem.png"));
        assert!(g.path_for("oak_log").unwrap().ends_with("log_oak.png"));
        assert!(g.path_for("glass").unwrap().ends_with("glass.png"));
        assert!(g.path_for("ruby:sword").is_none());
        assert!(g.path_for("netherite_ingot").is_none());
        // Picking a deeper folder works too.
        assert!(GameArt::open(&t.path().join("Content/data")).is_some());
        assert!(GameArt::open(Path::new("/nonexistent")).is_none());
    }

    #[test]
    fn library_keeps_one_copy() {
        let t = tempfile::tempdir().unwrap();
        let dir = t.path().join("library");
        let a = crate::art::item_placeholder_png("a");
        let b = crate::art::item_placeholder_png("bbb");
        let p1 = add_to_library(&dir, "ruby/sword", &a).unwrap();
        let p2 = add_to_library(&dir, "other", &a).unwrap();
        assert_eq!(p1, p2, "the same picture isn't added twice");
        let p3 = add_to_library(&dir, "ruby_sword", &b).unwrap();
        assert_ne!(p1, p3);
        assert_eq!(library_pictures(&dir).len(), 2);
    }
}
