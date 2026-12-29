//! Keeping people's work safe: files are written whole or not at all, add-ons are backed up
//! before anything that removes or replaces their content, and a deleted add-on goes to a
//! "Recently deleted" folder first, from where it can be brought back.
//!
//! Backups live in `<workspace>/backups/<add-on>/`, one zip each, newest kept.
//! Deleted add-ons live in `<workspace>/trash/` for 30 days.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// How many backups each add-on keeps.
pub const KEEP_BACKUPS: usize = 15;
/// Routine backups (when saving) are made at most this often per add-on.
pub const ROUTINE_EVERY_SECS: u64 = 10 * 60;
/// How long deleted add-ons are kept.
pub const TRASH_DAYS: u64 = 30;

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Writes a file so that it is never left half written: the data goes to a file beside it,
/// which then takes the old one's place. Works like `std::fs::write`.
pub fn write_atomic(path: impl AsRef<Path>, data: impl AsRef<[u8]>) -> std::io::Result<()> {
    let path = path.as_ref();
    let dir = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "file".into());
    let tmp = dir.join(format!(".{name}.{}.tmp", std::process::id()));
    let result = (|| {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(data.as_ref())?;
        f.sync_all()?;
        drop(f);
        // On Windows a rename over a file another program holds open can fail for a moment.
        let mut tries = 0;
        loop {
            match fs::rename(&tmp, path) {
                Ok(()) => return Ok(()),
                Err(e) if tries < 5 && cfg!(windows) => {
                    tries += 1;
                    let _ = e;
                    std::thread::sleep(std::time::Duration::from_millis(40));
                }
                Err(e) => return Err(e),
            }
        }
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

#[derive(Clone, Debug, PartialEq)]
pub struct Backup {
    pub path: PathBuf,
    /// Seconds since 1970.
    pub when: u64,
    pub reason: String,
    pub size: u64,
}

fn backups_dir(root: &Path, slug: &str) -> PathBuf {
    root.join("backups").join(slug)
}

fn clean_reason(reason: &str) -> String {
    let r: String = reason.chars().map(|c| if c.is_alphanumeric() || c == ' ' { c } else { ' ' }).collect();
    let r = r.split_whitespace().collect::<Vec<_>>().join(" ");
    r.chars().take(48).collect()
}

/// Zips the add-on folder into its backups, then keeps only the newest ones.
pub fn backup(root: &Path, addon_dir: &Path, slug: &str, reason: &str) -> Result<PathBuf, String> {
    if !addon_dir.is_dir() {
        return Err("There is no add-on folder to back up.".into());
    }
    let dir = backups_dir(root, slug);
    fs::create_dir_all(&dir).map_err(|e| format!("Couldn't make the backups folder: {e}"))?;
    // Each backup gets its own second, so they always sort in the order they were made.
    let mut when = now().max(list_backups(root, slug).first().map(|b| b.when + 1).unwrap_or(0));
    let reason = clean_reason(reason);
    let mut out = dir.join(format!("{when} {reason}.zip"));
    while out.exists() {
        when += 1;
        out = dir.join(format!("{when} {reason}.zip"));
    }
    let tmp = dir.join(format!(".{when}.zip.tmp"));
    let made = (|| -> Result<(), String> {
        let file = fs::File::create(&tmp).map_err(|e| e.to_string())?;
        let mut zip = zip::ZipWriter::new(file);
        let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        for rel in crate::project::list_files(addon_dir) {
            let name = rel.to_string_lossy().replace('\\', "/");
            zip.start_file(name, opts).map_err(|e| e.to_string())?;
            let bytes = fs::read(addon_dir.join(&rel)).map_err(|e| e.to_string())?;
            zip.write_all(&bytes).map_err(|e| e.to_string())?;
        }
        zip.finish().map_err(|e| e.to_string())?;
        fs::rename(&tmp, &out).map_err(|e| e.to_string())
    })();
    if let Err(e) = made {
        let _ = fs::remove_file(&tmp);
        return Err(format!("Couldn't back up the add-on: {e}"));
    }
    for old in list_backups(root, slug).into_iter().skip(KEEP_BACKUPS) {
        let _ = fs::remove_file(old.path);
    }
    Ok(out)
}

/// Makes a routine backup unless one was made recently. Returns whether one was made.
pub fn routine_backup(root: &Path, addon_dir: &Path, slug: &str) -> bool {
    let recent = list_backups(root, slug).first().is_some_and(|b| now().saturating_sub(b.when) < ROUTINE_EVERY_SECS);
    !recent && backup(root, addon_dir, slug, "auto").is_ok()
}

/// The add-on's backups, newest first.
pub fn list_backups(root: &Path, slug: &str) -> Vec<Backup> {
    let mut v: Vec<Backup> = fs::read_dir(backups_dir(root, slug))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let path = e.path();
            if path.extension().and_then(|x| x.to_str()) != Some("zip") {
                return None;
            }
            let stem = path.file_stem()?.to_string_lossy().to_string();
            let (when, reason) = stem.split_once(' ').unwrap_or((stem.as_str(), ""));
            let when: u64 = when.parse().ok()?;
            let size = e.metadata().map(|m| m.len()).unwrap_or(0);
            Some(Backup { path, when, reason: reason.to_string(), size })
        })
        .collect();
    v.sort_by_key(|b| std::cmp::Reverse(b.when));
    v
}

/// Puts a backup back in place of the add-on's folder. The add-on as it is now is backed up
/// first, so a restore can be undone too.
pub fn restore_backup(root: &Path, addon_dir: &Path, slug: &str, backup_zip: &Path) -> Result<(), String> {
    if !backup_zip.starts_with(backups_dir(root, slug)) {
        return Err("That backup belongs to another add-on.".into());
    }
    let parent = addon_dir.parent().ok_or("The add-on folder has no parent folder.")?;
    let fresh = parent.join(format!(".{slug}.restore.{}", now()));
    if let Err(e) = crate::import::unzip(backup_zip, &fresh) {
        let _ = fs::remove_dir_all(&fresh);
        return Err(format!("The backup couldn't be read, so nothing was changed: {e}"));
    }
    if !fresh.join("addon.json").is_file() && !fresh.join("BP").is_dir() && !fresh.join("RP").is_dir() {
        let _ = fs::remove_dir_all(&fresh);
        return Err("That backup doesn't hold an add-on, so nothing was changed.".into());
    }
    if addon_dir.exists() {
        backup(root, addon_dir, slug, "before restore")?;
        // Move the current folder aside rather than deleting it, until the swap is done.
        let aside = parent.join(format!(".{slug}.old.{}", now()));
        fs::rename(addon_dir, &aside).map_err(|e| {
            let _ = fs::remove_dir_all(&fresh);
            format!("The add-on folder is in use, so nothing was changed: {e}")
        })?;
        if let Err(e) = fs::rename(&fresh, addon_dir) {
            let _ = fs::rename(&aside, addon_dir);
            let _ = fs::remove_dir_all(&fresh);
            return Err(format!("Couldn't put the backup in place, so nothing was changed: {e}"));
        }
        let _ = fs::remove_dir_all(&aside);
    } else {
        fs::rename(&fresh, addon_dir).map_err(|e| format!("Couldn't put the backup in place: {e}"))?;
    }
    Ok(())
}

// ---------------------------------------------------------------- recently deleted

#[derive(Clone, Debug, PartialEq)]
pub struct Deleted {
    pub path: PathBuf,
    pub name: String,
    pub slug: String,
    pub when: u64,
}

fn trash_dir(root: &Path) -> PathBuf {
    root.join("trash")
}

/// Moves an add-on folder to Recently deleted.
pub fn trash(root: &Path, addon_dir: &Path) -> Result<PathBuf, String> {
    let slug = addon_dir.file_name().map(|n| n.to_string_lossy().to_string()).ok_or("The add-on folder has no name.")?;
    let dir = trash_dir(root);
    fs::create_dir_all(&dir).map_err(|e| format!("Couldn't make the Recently deleted folder: {e}"))?;
    let mut when = now();
    let mut dest = dir.join(format!("{when} {slug}"));
    while dest.exists() {
        when += 1;
        dest = dir.join(format!("{when} {slug}"));
    }
    fs::rename(addon_dir, &dest).map_err(|e| format!("Couldn't move the add-on to Recently deleted: {e}"))?;
    Ok(dest)
}

/// Everything in Recently deleted, newest first.
pub fn list_trash(root: &Path) -> Vec<Deleted> {
    let mut v: Vec<Deleted> = fs::read_dir(trash_dir(root))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let path = e.path();
            if !path.is_dir() {
                return None;
            }
            let file = path.file_name()?.to_string_lossy().to_string();
            let (when, slug) = file.split_once(' ')?;
            let when: u64 = when.parse().ok()?;
            let name = crate::project::read_json(&path.join("addon.json"))
                .and_then(|v| v["name"].as_str().map(String::from))
                .unwrap_or_else(|| slug.replace('_', " "));
            Some(Deleted { path, name, slug: slug.to_string(), when })
        })
        .collect();
    v.sort_by_key(|d| std::cmp::Reverse(d.when));
    v
}

/// Brings a deleted add-on back into `<root>/addons`, under a free folder name.
pub fn restore_deleted(root: &Path, deleted: &Path) -> Result<PathBuf, String> {
    if deleted.parent() != Some(trash_dir(root).as_path()) {
        return Err("That folder isn't in Recently deleted.".into());
    }
    let file = deleted.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let slug = file.split_once(' ').map(|(_, s)| s.to_string()).unwrap_or(file);
    let addons = root.join("addons");
    fs::create_dir_all(&addons).map_err(|e| e.to_string())?;
    let mut dest = addons.join(&slug);
    let mut n = 2;
    while dest.exists() {
        dest = addons.join(format!("{slug}_{n}"));
        n += 1;
    }
    fs::rename(deleted, &dest).map_err(|e| format!("Couldn't bring the add-on back: {e}"))?;
    Ok(dest)
}

/// Removes deleted add-ons older than `TRASH_DAYS`. Returns how many went.
pub fn empty_old_trash(root: &Path) -> usize {
    let limit = TRASH_DAYS * 24 * 60 * 60;
    let mut n = 0;
    for d in list_trash(root) {
        if now().saturating_sub(d.when) > limit && d.path.starts_with(trash_dir(root)) && fs::remove_dir_all(&d.path).is_ok() {
            n += 1;
        }
    }
    n
}

/// "just now", "5 minutes ago", "3 hours ago", "2 days ago".
pub fn ago(when: u64) -> String {
    let s = now().saturating_sub(when);
    match s {
        0..=59 => "just now".into(),
        60..=3599 => plural(s / 60, "minute"),
        3600..=86_399 => plural(s / 3600, "hour"),
        _ => plural(s / 86_400, "day"),
    }
}

fn plural(n: u64, word: &str) -> String {
    format!("{n} {word}{} ago", if n == 1 { "" } else { "s" })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_addon(root: &Path, slug: &str, text: &str) -> PathBuf {
        let dir = root.join("addons").join(slug);
        fs::create_dir_all(dir.join("BP/items")).unwrap();
        fs::write(dir.join("addon.json"), format!("{{\"name\": \"{slug} pack\"}}")).unwrap();
        fs::write(dir.join("BP/items/sword.json"), text).unwrap();
        dir
    }

    #[test]
    fn atomic_write_replaces_whole_file_and_leaves_no_temp() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("a.json");
        write_atomic(&p, "one").unwrap();
        write_atomic(&p, "two").unwrap();
        assert_eq!(fs::read_to_string(&p).unwrap(), "two");
        assert_eq!(fs::read_dir(t.path()).unwrap().count(), 1, "no temporary file left behind");
        // A folder that doesn't exist fails cleanly.
        assert!(write_atomic(t.path().join("missing/b.json"), "x").is_err());
    }

    #[test]
    fn backups_restore_and_keep_the_newest() {
        let t = tempfile::tempdir().unwrap();
        let dir = fake_addon(t.path(), "ruby", "old");
        let b = backup(t.path(), &dir, "ruby", "before delete part").unwrap();
        fs::write(dir.join("BP/items/sword.json"), "broken").unwrap();
        fs::write(dir.join("BP/items/extra.json"), "new").unwrap();
        restore_backup(t.path(), &dir, "ruby", &b).unwrap();
        assert_eq!(fs::read_to_string(dir.join("BP/items/sword.json")).unwrap(), "old");
        assert!(!dir.join("BP/items/extra.json").exists());
        // The restore made its own backup of what was there.
        let list = list_backups(t.path(), "ruby");
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].reason, "before restore");
        // Another add-on's backup is refused.
        let other = fake_addon(t.path(), "jade", "x");
        assert!(restore_backup(t.path(), &other, "jade", &b).is_err());
        // Only the newest are kept.
        for _ in 0..(KEEP_BACKUPS + 3) {
            backup(t.path(), &dir, "ruby", "auto").unwrap();
        }
        assert_eq!(list_backups(t.path(), "ruby").len(), KEEP_BACKUPS);
        // A routine backup isn't made twice in a row.
        assert!(!routine_backup(t.path(), &dir, "ruby"));
    }

    #[test]
    fn a_bad_backup_changes_nothing() {
        let t = tempfile::tempdir().unwrap();
        let dir = fake_addon(t.path(), "ruby", "keep me");
        let bdir = t.path().join("backups/ruby");
        fs::create_dir_all(&bdir).unwrap();
        let bad = bdir.join("1 broken.zip");
        fs::write(&bad, "not a zip").unwrap();
        assert!(restore_backup(t.path(), &dir, "ruby", &bad).is_err());
        assert_eq!(fs::read_to_string(dir.join("BP/items/sword.json")).unwrap(), "keep me");
    }

    #[test]
    fn deleted_addons_can_come_back() {
        let t = tempfile::tempdir().unwrap();
        let dir = fake_addon(t.path(), "ruby", "x");
        trash(t.path(), &dir).unwrap();
        assert!(!dir.exists());
        let list = list_trash(t.path());
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].name, "ruby pack");
        // A new add-on took the old name meanwhile: the restored one gets another.
        fake_addon(t.path(), "ruby", "y");
        let back = restore_deleted(t.path(), &list[0].path).unwrap();
        assert!(back.ends_with("ruby_2"));
        assert_eq!(fs::read_to_string(back.join("BP/items/sword.json")).unwrap(), "x");
        assert!(list_trash(t.path()).is_empty());
        assert!(restore_deleted(t.path(), &t.path().join("addons/ruby")).is_err(), "only from Recently deleted");
        assert_eq!(empty_old_trash(t.path()), 0);
    }
}
