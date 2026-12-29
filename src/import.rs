//! Opening existing add-ons: .mcaddon, .mcpack, .zip files or pack folders.
//!
//! Every file is copied as it is. The app reads the manifests so it can show the
//! add-on, raise its version and export it again; you edit imported content in
//! the Files view.

use crate::project::{
    default_script_entry, default_script_version, file_safe, identifier, io, list_files, new_uuid, now_secs, read_json, write_addon, Addon, AddonMeta, Result,
    Workspace,
};
use serde_json::Value;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

struct Pack {
    dir: PathBuf,
    manifest: Value,
    kind: Kind,
}

#[derive(PartialEq, Clone, Copy)]
enum Kind {
    Behavior,
    Resource,
}

fn uuid_of(v: &Value) -> String {
    v["header"]["uuid"].as_str().unwrap_or_default().to_lowercase()
}

fn parse_version(v: &Value) -> Option<[u32; 3]> {
    match v {
        Value::Array(a) if a.len() >= 3 => Some([a[0].as_u64()? as u32, a[1].as_u64()? as u32, a[2].as_u64()? as u32]),
        Value::String(s) => {
            let p: Vec<u32> = s.split(['.', '-']).take(3).filter_map(|x| x.parse().ok()).collect();
            (p.len() == 3).then(|| [p[0], p[1], p[2]])
        }
        _ => None,
    }
}

/// Add-ons are small; these limits stop a broken or hostile file from filling the disk.
const MAX_ENTRIES: usize = 50_000;
const MAX_TOTAL: u64 = 1024 * 1024 * 1024;

/// Unzips safely: entries that would land outside `dest` are skipped, and a file that would
/// unpack to more than 1 GB or 50 000 files is refused.
pub fn unzip(file: &Path, dest: &Path) -> Result<()> {
    let f = fs::File::open(file).map_err(io("open file"))?;
    let mut z = zip::ZipArchive::new(f).map_err(|e| format!("That file isn't a zip, .mcaddon or .mcpack: {e}"))?;
    if z.len() > MAX_ENTRIES {
        return Err(format!("That file holds {} files, more than an add-on ever needs, so it wasn't opened.", z.len()));
    }
    let mut total = 0u64;
    for i in 0..z.len() {
        let mut entry = z.by_index(i).map_err(io("read zip"))?;
        let Some(rel) = entry.enclosed_name() else { continue };
        let out = dest.join(rel);
        if entry.is_dir() {
            fs::create_dir_all(&out).map_err(io("unzip"))?;
        } else {
            if let Some(p) = out.parent() {
                fs::create_dir_all(p).map_err(io("unzip"))?;
            }
            let mut w = fs::File::create(&out).map_err(io("unzip"))?;
            // Count what really comes out, not what the zip claims.
            let room = MAX_TOTAL.saturating_sub(total) + 1;
            let n = std::io::copy(&mut (&mut entry).take(room), &mut w).map_err(io("unzip"))?;
            total += n;
            if total > MAX_TOTAL {
                return Err("That file unpacks to more than 1 GB, so it wasn't opened.".into());
            }
        }
    }
    Ok(())
}

fn copy_dir(from: &Path, to: &Path) -> Result<()> {
    for rel in list_files(from) {
        let target = to.join(&rel);
        if let Some(p) = target.parent() {
            fs::create_dir_all(p).map_err(io("copy"))?;
        }
        fs::copy(from.join(&rel), &target).map_err(io("copy"))?;
    }
    Ok(())
}

fn find_packs(root: &Path, depth: usize, out: &mut Vec<Pack>) {
    if depth > 6 {
        return;
    }
    let manifest = root.join("manifest.json");
    if let Some(v) = read_json(&manifest) {
        let types: Vec<String> = v["modules"].as_array().map(|m| m.iter().filter_map(|x| x["type"].as_str().map(String::from)).collect()).unwrap_or_default();
        let kind = if types.iter().any(|t| t == "data" || t == "script") {
            Some(Kind::Behavior)
        } else if types.iter().any(|t| t == "resources") {
            Some(Kind::Resource)
        } else {
            None
        };
        if let Some(kind) = kind {
            out.push(Pack { dir: root.to_path_buf(), manifest: v, kind });
            return;
        }
    }
    let Ok(entries) = fs::read_dir(root) else { return };
    let mut entries: Vec<_> = entries.flatten().map(|e| e.path()).collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            find_packs(&p, depth + 1, out);
        }
    }
}

/// Extracts .mcpack / .zip files found inside an import, next to themselves.
fn unpack_nested(root: &Path) -> Result<()> {
    for rel in list_files(root) {
        let ext = rel.extension().and_then(|x| x.to_str()).unwrap_or("").to_lowercase();
        if ["mcpack", "zip", "mcaddon"].contains(&ext.as_str()) {
            let file = root.join(&rel);
            let dest = file.with_extension("unpacked");
            fs::create_dir_all(&dest).map_err(io("unzip"))?;
            unzip(&file, &dest)?;
        }
    }
    Ok(())
}

fn clean_name(name: &str) -> String {
    let mut n = name.trim().to_string();
    for suffix in [" Behavior Pack", " Resource Pack", " Behaviour Pack", " [BP]", " [RP]", " (BP)", " (RP)", " BP", " RP", "_BP", "_RP", "-BP", "-RP"] {
        if n.len() > suffix.len() && n.to_lowercase().ends_with(&suffix.to_lowercase()) {
            n.truncate(n.len() - suffix.len());
            break;
        }
    }
    n.trim().to_string()
}

fn lang_value(pack: &Path, key: &str) -> Option<String> {
    let text = fs::read_to_string(pack.join("texts/en_US.lang")).ok()?;
    text.lines().find_map(|l| l.strip_prefix(&format!("{key}=")).map(|v| v.split('\t').next().unwrap_or(v).trim().to_string()))
}

fn header_text(p: &Pack, field: &str, lang_key: &str) -> String {
    let raw = p.manifest["header"][field].as_str().unwrap_or("").to_string();
    if raw == lang_key || raw.is_empty() {
        lang_value(&p.dir, lang_key).unwrap_or(raw)
    } else {
        raw
    }
}

fn guess_namespace(bp: Option<&Path>) -> Option<String> {
    let bp = bp?;
    for sub in ["items", "blocks", "entities"] {
        for rel in list_files(&bp.join(sub)) {
            let v = read_json(&bp.join(sub).join(&rel))?;
            let obj = v.as_object()?;
            for (k, val) in obj {
                if k.starts_with("minecraft:") {
                    if let Some(id) = val["description"]["identifier"].as_str() {
                        if let Some((ns, _)) = id.split_once(':') {
                            if ns != "minecraft" {
                                return Some(ns.to_string());
                            }
                        }
                    }
                }
            }
        }
    }
    None
}

/// Imports a file or folder. Returns the new add-ons' slugs and notes for the user.
pub fn import(ws: &mut Workspace, src: &Path) -> Result<(Vec<String>, Vec<String>)> {
    let tmp = tempfile::Builder::new().prefix(".import").tempdir_in(&ws.root).map_err(io("make temp folder"))?;
    let root = if src.is_dir() {
        src.to_path_buf()
    } else {
        unzip(src, tmp.path())?;
        unpack_nested(tmp.path())?;
        tmp.path().to_path_buf()
    };
    let mut packs = vec![];
    find_packs(&root, 0, &mut packs);
    if packs.is_empty() {
        return Err("No behavior or resource pack was found in it (no manifest.json with data or resources modules).".into());
    }

    // Pair each behavior pack with the resource pack it depends on (or that depends on it).
    let mut used = vec![false; packs.len()];
    let mut pairs: Vec<(Option<usize>, Option<usize>)> = vec![];
    for (i, p) in packs.iter().enumerate() {
        if p.kind != Kind::Behavior {
            continue;
        }
        let deps: Vec<String> =
            p.manifest["dependencies"].as_array().map(|d| d.iter().filter_map(|x| x["uuid"].as_str().map(|s| s.to_lowercase())).collect()).unwrap_or_default();
        let rp = packs.iter().enumerate().position(|(j, r)| {
            r.kind == Kind::Resource
                && !used[j]
                && (deps.contains(&uuid_of(&r.manifest)) || {
                    let rdeps: Vec<String> = r.manifest["dependencies"]
                        .as_array()
                        .map(|d| d.iter().filter_map(|x| x["uuid"].as_str().map(|s| s.to_lowercase())).collect())
                        .unwrap_or_default();
                    rdeps.contains(&uuid_of(&p.manifest))
                })
        });
        used[i] = true;
        if let Some(j) = rp {
            used[j] = true;
        }
        pairs.push((Some(i), rp));
    }
    for (j, r) in packs.iter().enumerate() {
        if r.kind == Kind::Resource && !used[j] {
            pairs.push((None, Some(j)));
        }
    }

    let mut slugs = vec![];
    let mut notes = vec![];
    for (bi, ri) in pairs {
        let bp = bi.map(|i| &packs[i]);
        let rp = ri.map(|i| &packs[i]);
        let main = bp.or(rp).unwrap();
        let name = clean_name(&header_text(main, "name", "pack.name"));
        let name = if name.is_empty() { "Imported add-on".to_string() } else { name };
        let description = header_text(main, "description", "pack.description");
        let first_module = |p: Option<&Pack>, ty: &str| -> Option<String> {
            p?.manifest["modules"].as_array()?.iter().find(|m| m["type"] == ty)?["uuid"].as_str().map(String::from)
        };
        let script = bp.and_then(|p| p.manifest["modules"].as_array()?.iter().find(|m| m["type"] == "script").cloned());
        let script_version = bp
            .and_then(|p| {
                p.manifest["dependencies"].as_array()?.iter().find(|d| d["module_name"] == "@minecraft/server")?["version"].as_str().map(String::from)
            })
            .unwrap_or_else(default_script_version);
        let meta = AddonMeta {
            name: name.clone(),
            namespace: guess_namespace(bp.map(|p| p.dir.as_path())).unwrap_or_else(|| identifier(&name)),
            description,
            author: main.manifest["metadata"]["authors"].get(0).and_then(|a| a.as_str()).unwrap_or("").to_string(),
            version: parse_version(&main.manifest["header"]["version"]).unwrap_or([1, 0, 0]),
            min_engine: parse_version(&main.manifest["header"]["min_engine_version"]).unwrap_or([1, 21, 0]),
            bp_uuid: bp.map(|p| uuid_of(&p.manifest)).filter(|s| !s.is_empty()).unwrap_or_else(new_uuid),
            bp_module_uuid: first_module(bp, "data").unwrap_or_else(new_uuid),
            rp_uuid: rp.map(|p| uuid_of(&p.manifest)).filter(|s| !s.is_empty()).unwrap_or_else(new_uuid),
            rp_module_uuid: first_module(rp, "resources").unwrap_or_else(new_uuid),
            script_module_uuid: script.as_ref().and_then(|s| s["uuid"].as_str().map(String::from)).unwrap_or_else(new_uuid),
            scripts: script.is_some(),
            script_version,
            script_entry: script.as_ref().and_then(|s| s["entry"].as_str().map(String::from)).unwrap_or_else(default_script_entry),
            folder: None,
            created: now_secs(),
            imported: true,
            showcase: String::new(),
            items: vec![],
            blocks: vec![],
            entities: vec![],
            recipes: vec![],
        };
        let slug = ws.free_slug(&name);
        let dir = ws.root.join("addons").join(&slug);
        if let Some(p) = bp {
            copy_dir(&p.dir, &dir.join("BP"))?;
        }
        if let Some(p) = rp {
            copy_dir(&p.dir, &dir.join("RP"))?;
        }
        if bp.is_none() {
            notes.push(format!("{name} had only a resource pack, so I added an empty behavior pack."));
        }
        if rp.is_none() {
            notes.push(format!("{name} had only a behavior pack, so I added an empty resource pack."));
        }
        let addon = Addon { slug: slug.clone(), dir, meta };
        write_addon(&addon)?;
        slugs.push(slug);
    }
    ws.reload()?;
    let _ = file_safe;
    Ok((slugs, notes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::tests::{item, new, ws};
    use crate::project::write_json;
    use serde_json::json;

    #[test]
    fn round_trip_export_then_import() {
        let (_t, mut w) = ws();
        let slug = w.create_addon(&new("Round Trip")).unwrap();
        w.save_part(&slug, None, item("Ruby")).unwrap();
        let out = w.export(&slug).unwrap();
        let (slugs, notes) = import(&mut w, &out).unwrap();
        assert_eq!(slugs.len(), 1);
        assert!(notes.is_empty());
        let a = w.get(&slugs[0]).unwrap().clone();
        assert!(a.meta.imported);
        assert_eq!(a.meta.name, "Round Trip");
        assert_eq!(a.meta.namespace, "ayub");
        let orig = w.get(&slug).unwrap().clone();
        assert_eq!(a.meta.bp_uuid, orig.meta.bp_uuid);
        assert_eq!(a.meta.rp_uuid, orig.meta.rp_uuid);
        assert!(a.bp_dir().join("items/ruby.json").exists());
        assert!(a.meta.items.is_empty(), "imported parts stay as files");
        let lang = fs::read_to_string(a.rp_dir().join("texts/en_US.lang")).unwrap();
        assert!(lang.contains("item.ayub:ruby.name=Ruby"), "imported lang lines are kept");
    }

    #[test]
    fn imports_format_3_with_scripts_and_comments() {
        let (t, mut w) = ws();
        let src = t.path().join("src_pack");
        let bp = src.join("My Pack BP");
        fs::create_dir_all(bp.join("scripts")).unwrap();
        crate::safety::write_atomic(
            bp.join("manifest.json"),
            r#"// made by hand
{ "format_version": 3,
  "header": { "name": "pack.name", "description": "pack.description", "uuid": "11111111-1111-4111-8111-111111111111", "version": "2.1.0", "min_engine_version": [1, 21, 50] },
  "modules": [ { "type": "data", "uuid": "22222222-2222-4222-8222-222222222222", "version": "2.1.0" },
               { "type": "script", "language": "javascript", "uuid": "33333333-3333-4333-8333-333333333333", "version": "2.1.0", "entry": "scripts/index.js" } ],
  "dependencies": [ { "module_name": "@minecraft/server", "version": "1.17.0" } ] }"#,
        )
        .unwrap();
        fs::create_dir_all(bp.join("texts")).unwrap();
        crate::safety::write_atomic(bp.join("texts/en_US.lang"), "pack.name=Guns Plus\npack.description=Lots of guns\n").unwrap();
        crate::safety::write_atomic(bp.join("scripts/index.js"), "// mine").unwrap();
        write_json(
            &bp.join("items/pistol.json"),
            &json!({"format_version":"1.20.80","minecraft:item":{"description":{"identifier":"guns:pistol"},"components":{}}}),
        )
        .unwrap();
        let (slugs, notes) = import(&mut w, &src).unwrap();
        assert_eq!(notes.len(), 1, "notes that a resource pack was added");
        let a = w.get(&slugs[0]).unwrap().clone();
        assert_eq!(a.meta.name, "Guns Plus");
        assert_eq!(a.meta.namespace, "guns");
        assert_eq!(a.meta.version, [2, 1, 0]);
        assert_eq!(a.meta.min_engine, [1, 21, 50]);
        assert!(a.meta.scripts);
        assert_eq!(a.meta.script_version, "1.17.0");
        let m = read_json(&a.bp_dir().join("manifest.json")).unwrap();
        assert_eq!(m["header"]["version"], "2.1.0", "format 3 keeps string versions");
        assert_eq!(m["modules"][1]["entry"], "scripts/index.js");
        assert_eq!(m["modules"].as_array().unwrap().len(), 2);
        assert_eq!(fs::read_to_string(a.bp_dir().join("scripts/index.js")).unwrap(), "// mine");
        assert!(!a.bp_dir().join("scripts/main.js").exists());
        assert!(a.rp_dir().join("manifest.json").exists());
        // and it exports
        w.export(&slugs[0]).unwrap();
    }

    #[test]
    fn rejects_non_packs() {
        let (t, mut w) = ws();
        let junk = t.path().join("junk.txt");
        crate::safety::write_atomic(&junk, "hi").unwrap();
        assert!(import(&mut w, &junk).is_err());
        let empty = t.path().join("emptydir");
        fs::create_dir_all(&empty).unwrap();
        assert!(import(&mut w, &empty).is_err());
        assert_eq!(clean_name("Cars BP"), "Cars");
        assert_eq!(clean_name("Cars [RP]"), "Cars");
    }
}
