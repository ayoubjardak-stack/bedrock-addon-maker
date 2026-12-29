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
        // Where Windows says the game is installed (the Store and the Xbox app both register it).
        for name in ["Microsoft.MinecraftUWP", "Microsoft.MinecraftWindowsBeta"] {
            use std::os::windows::process::CommandExt;
            let script = format!("(Get-AppxPackage -Name {name} | Select-Object -First 1).InstallLocation");
            if let Ok(o) =
                std::process::Command::new("powershell").args(["-NoProfile", "-NonInteractive", "-Command", &script]).creation_flags(0x0800_0000).output()
            {
                let p = String::from_utf8_lossy(&o.stdout).trim().to_string();
                if !p.is_empty() {
                    out.push(PathBuf::from(p));
                }
            }
        }
        for d in b'C'..=b'Z' {
            let drive = PathBuf::from(format!("{}:\\", d as char));
            if !drive.exists() {
                continue;
            }
            // The Xbox app's game folder: XboxGames, or the name saved in the drive's .GamingRoot file.
            let mut roots = vec![drive.join("XboxGames")];
            if let Ok(b) = std::fs::read(drive.join(".GamingRoot")) {
                let words: Vec<u16> = b
                    .get(8..)
                    .unwrap_or_default()
                    .chunks(2)
                    .filter(|c| c.len() == 2)
                    .map(|c| u16::from_le_bytes([c[0], c[1]]))
                    .take_while(|w| *w != 0)
                    .collect();
                let name = String::from_utf16_lossy(&words);
                if !name.trim().is_empty() {
                    roots.push(drive.join(name.trim()));
                }
            }
            for root in roots {
                if let Ok(rd) = std::fs::read_dir(&root) {
                    for e in rd.flatten() {
                        if e.file_name().to_string_lossy().to_lowercase().contains("minecraft") {
                            out.push(e.path());
                        }
                    }
                }
            }
        }
        for base in [r"C:\Program Files\WindowsApps", r"C:\Program Files\Microsoft Games", r"C:\Program Files (x86)\Microsoft Games"] {
            if let Ok(rd) = std::fs::read_dir(base) {
                for e in rd.flatten() {
                    if e.file_name().to_string_lossy().to_lowercase().contains("minecraft") {
                        out.push(e.path());
                    }
                }
            }
        }
    }
    out.dedup();
    out
}

/// The vanilla pack inside a folder the user picked, wherever in the game's folders they picked.
pub fn vanilla_in(dir: &Path) -> Option<PathBuf> {
    let tries = [
        dir.to_path_buf(),
        dir.join("vanilla"),
        dir.join("resource_pack"),
        dir.join("resource_packs").join("vanilla"),
        dir.join("data").join("resource_packs").join("vanilla"),
        dir.join("Content").join("data").join("resource_packs").join("vanilla"),
    ];
    tries.into_iter().find(|p| p.join("textures").join("items").is_dir()).or_else(|| search(dir, 6))
}

/// Looks deeper for a resource pack with item pictures, preferring one called vanilla.
fn search(dir: &Path, depth: usize) -> Option<PathBuf> {
    if depth == 0 {
        return None;
    }
    let mut subs: Vec<PathBuf> = std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    subs.sort_by_key(|p| p.file_name().is_none_or(|n| !n.to_string_lossy().eq_ignore_ascii_case("vanilla")));
    for p in &subs {
        if p.join("textures").join("items").is_dir() && p.join("textures").join("item_texture.json").is_file() {
            return Some(p.clone());
        }
    }
    // Don't wander into big folders that can't hold the pack.
    for p in subs {
        let n = p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
        if ["textures", "sounds", "models", "behavior_packs", "skin_packs", "world_templates", "node_modules", ".git"].contains(&n.as_str()) {
            continue;
        }
        if let Some(f) = search(&p, depth - 1) {
            return Some(f);
        }
    }
    None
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
        if let Some(v) = std::fs::read_to_string(root.join("textures").join("item_texture.json")).ok().and_then(|t| crate::project::parse_json_lenient(&t).ok())
        {
            if let Some(map) = v["texture_data"].as_object() {
                for (name, entry) in map {
                    let t = &entry["textures"];
                    let first = t
                        .as_str()
                        .or_else(|| t.as_array().and_then(|a| a.first()).and_then(|x| x.as_str().or_else(|| x["path"].as_str())))
                        .or_else(|| t["path"].as_str());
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
    #[allow(dead_code)]
    pub fn find(picked: Option<&Path>) -> Option<GameArt> {
        Self::find_with_report(picked).0
    }

    /// Like `find`, and also says what was found in each place it looked.
    pub fn find_with_report(picked: Option<&Path>) -> (Option<GameArt>, Vec<String>) {
        let mut report = vec![];
        for p in picked.map(Path::to_path_buf).into_iter().chain(candidates()) {
            match std::fs::read_dir(&p) {
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => report.push(format!("{}: not there", p.display())),
                Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
                    report.push(format!("{}: Windows doesn't let other apps read this folder", p.display()))
                }
                Err(e) => report.push(format!("{}: can't be read ({e})", p.display())),
                Ok(_) => match GameArt::open(&p) {
                    Some(g) => {
                        report.push(format!("{}: found {} item pictures", g.root.display(), g.item_count()));
                        return (Some(g), report);
                    }
                    None => report.push(format!("{}: the folder is there, but no item pictures were found in it (the game may keep them packed)", p.display())),
                },
            }
        }
        if report.is_empty() {
            report.push("No Minecraft install was found in the usual places.".into());
        }
        (None, report)
    }

    /// Where a picture of the game sits inside its resource pack, like "textures/items/iron_sword",
    /// which is how an add-on can point at it.
    pub fn rel_of(&self, png: &Path) -> Option<String> {
        let rel = png.strip_prefix(&self.root).ok()?;
        let s = rel.with_extension("").to_string_lossy().replace('\\', "/");
        s.starts_with("textures/").then_some(s)
    }

    /// The png of a picture given as such a place, when the game on this PC has it.
    pub fn file(&self, rel: &str) -> Option<PathBuf> {
        if rel.contains("..") || !rel.starts_with("textures/") {
            return None;
        }
        let p = self.root.join(format!("{rel}.png"));
        p.is_file().then_some(p)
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
    crate::safety::write_atomic(&path, bytes)?;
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
    v.sort_by_key(|x| std::cmp::Reverse(x.0));
    v.into_iter().map(|(_, n, p)| (n, p)).collect()
}

// ---------------------------------------------------------------- shared store for the screens

/// What the editors use to draw item pictures. The app fills it in.
#[derive(Default)]
pub struct Store {
    pub game: Option<GameArt>,
    /// True while the game is being looked for.
    pub searching: bool,
    /// Where it looked, and what it found there.
    pub report: Vec<String>,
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

/// Loads an interior UI glyph from the selected Minecraft resource pack.
/// Nothing is copied into the app; if the texture is unavailable, callers can draw a fallback.
pub fn ui_icon(ctx: &egui::Context, id: &str) -> Option<egui::TextureId> {
    let mut s = store();
    let root = s.game.as_ref()?.root.display().to_string();
    let key = format!("ui:{id}|{root}");
    if let Some(t) = s.cache.get(&key) {
        return Some(t.id());
    }
    let path = s.game.as_ref()?.path_for(id)?;
    let bytes = std::fs::read(path).ok()?;
    let px = Pixels::from_png(&bytes)?;
    let texture = texture(ctx, &key, &px);
    let id = texture.id();
    s.cache.insert(key, texture);
    Some(id)
}

/// Looks for the game on its own thread, so the app opens at once.
pub fn start_search(picked: Option<PathBuf>) {
    store().searching = true;
    std::thread::spawn(move || {
        let (game, report) = GameArt::find_with_report(picked.as_deref());
        let mut s = store();
        s.game = game;
        s.report = report;
        s.searching = false;
        s.cache.clear();
    });
}

/// Forgets loaded pictures, after the game folder or an add-on's textures changed.
pub fn forget_icons() {
    store().cache.clear();
}

/// The png on this PC of a game picture an add-on points at, like "textures/items/iron_sword".
pub fn resolve(rel: &str) -> Option<PathBuf> {
    store().game.as_ref()?.file(rel)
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
            crate::safety::write_atomic(v.join("items").join(format!("{n}.png")), &png).unwrap();
        }
        crate::safety::write_atomic(v.join("items/totem.png"), &png).unwrap();
        crate::safety::write_atomic(v.join("blocks/log_oak.png"), &png).unwrap();
        crate::safety::write_atomic(v.join("blocks/glass.png"), &png).unwrap();
        // A comment, like the game's own files have.
        crate::safety::write_atomic(
            v.join("item_texture.json"),
            "// made up\n{ \"texture_data\": { \"totem_of_undying\": { \"textures\": \"textures/items/totem\" } } }",
        )
        .unwrap();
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
        // Picking a folder above the pack, like an unzipped sample pack's parent, works too.
        let outer = tempfile::tempdir().unwrap();
        let pack = outer.path().join("bedrock-samples-main/resource_pack/textures");
        std::fs::create_dir_all(pack.join("items")).unwrap();
        crate::safety::write_atomic(pack.join("items/diamond.png"), crate::art::item_placeholder_png("d")).unwrap();
        crate::safety::write_atomic(pack.join("item_texture.json"), "{\"texture_data\":{}}").unwrap();
        assert!(GameArt::open(outer.path()).is_some(), "found two folders down");
        let (_, report) = GameArt::find_with_report(Some(Path::new("/nonexistent-folder")));
        assert!(report[0].contains("not there"));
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
