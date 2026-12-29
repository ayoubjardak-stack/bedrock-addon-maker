//! Copying an add-on straight into Minecraft's development pack folders.
//!
//! Packs in development_behavior_packs / development_resource_packs are read
//! fresh every time a world loads, so you can test changes without importing.

use crate::project::{file_safe, io, list_files, read_json, Addon, Result};
use std::fs;
use std::path::{Path, PathBuf};

/// Places Minecraft Bedrock keeps its com.mojang folder on Windows, newest first.
pub fn candidates() -> Vec<PathBuf> {
    let mut out = vec![];
    if let Some(roaming) = dirs::config_dir() {
        out.push(roaming.join("Minecraft Bedrock/Users/Shared/games/com.mojang"));
        out.push(roaming.join("Minecraft Bedrock Preview/Users/Shared/games/com.mojang"));
    }
    if let Some(local) = dirs::data_local_dir() {
        out.push(local.join("Packages/Microsoft.MinecraftUWP_8wekyb3d8bbwe/LocalState/games/com.mojang"));
        out.push(local.join("Packages/Microsoft.MinecraftWindowsBeta_8wekyb3d8bbwe/LocalState/games/com.mojang"));
    }
    out
}

/// The com.mojang folder to use: the one set in Settings, or the first that exists.
pub fn find_com_mojang(setting: Option<&Path>) -> Option<PathBuf> {
    if let Some(p) = setting {
        if p.is_dir() {
            return Some(p.to_path_buf());
        }
    }
    candidates().into_iter().find(|p| p.is_dir())
}

fn header_uuid(dir: &Path) -> Option<String> {
    read_json(&dir.join("manifest.json"))?["header"]["uuid"].as_str().map(|s| s.to_lowercase())
}

/// Copies one pack into `packs_dir`, replacing an older copy of the same pack (same uuid).
fn install_pack(src: &Path, packs_dir: &Path, folder: &str, uuid: &str) -> Result<PathBuf> {
    fs::create_dir_all(packs_dir).map_err(io("create pack folder"))?;
    let uuid = uuid.to_lowercase();
    // Remove earlier copies of this exact pack, and only those.
    if let Ok(entries) = fs::read_dir(packs_dir) {
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() && header_uuid(&p).as_deref() == Some(uuid.as_str()) {
                fs::remove_dir_all(&p).map_err(io("remove old copy"))?;
            }
        }
    }
    let mut dest = packs_dir.join(folder);
    let mut n = 2;
    while dest.exists() {
        dest = packs_dir.join(format!("{folder} {n}"));
        n += 1;
    }
    for rel in list_files(src) {
        let target = dest.join(&rel);
        fs::create_dir_all(target.parent().unwrap()).map_err(io("copy"))?;
        fs::copy(src.join(&rel), &target).map_err(io("copy"))?;
    }
    Ok(dest)
}

/// Installs both packs. Returns where they went.
pub fn install(addon: &Addon, com_mojang: &Path) -> Result<(PathBuf, PathBuf)> {
    crate::project::write_addon(addon)?;
    let base = file_safe(&addon.meta.name);
    let bp = install_pack(&addon.bp_dir(), &com_mojang.join("development_behavior_packs"), &format!("{base} BP"), &addon.meta.bp_uuid)?;
    let rp = install_pack(&addon.rp_dir(), &com_mojang.join("development_resource_packs"), &format!("{base} RP"), &addon.meta.rp_uuid)?;
    Ok((bp, rp))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::tests::{item, new, ws};

    #[test]
    fn installs_and_replaces_only_its_own_copy() {
        let (t, mut w) = ws();
        let slug = w.create_addon(&new("Install Me")).unwrap();
        let mojang = t.path().join("com.mojang");
        // someone else's pack with the same folder name must survive
        let other = mojang.join("development_behavior_packs/Install Me BP");
        fs::create_dir_all(&other).unwrap();
        crate::safety::write_atomic(other.join("manifest.json"), r#"{"header":{"uuid":"aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa"}}"#).unwrap();
        let a = w.get(&slug).unwrap().clone();
        let (bp, rp) = install(&a, &mojang).unwrap();
        assert!(other.join("manifest.json").exists());
        assert_ne!(bp, other);
        assert!(bp.join("manifest.json").exists());
        assert!(rp.join("manifest.json").exists());
        // install again after a change: old copy replaced, not duplicated
        w.save_part(&slug, None, item("Ruby")).unwrap();
        let a = w.get(&slug).unwrap().clone();
        let (bp2, _) = install(&a, &mojang).unwrap();
        assert!(bp2.join("items/ruby.json").exists());
        let count = fs::read_dir(mojang.join("development_behavior_packs")).unwrap().count();
        assert_eq!(count, 2, "other pack + ours");
        assert_eq!(find_com_mojang(Some(&mojang)), Some(mojang.clone()));
    }
}
