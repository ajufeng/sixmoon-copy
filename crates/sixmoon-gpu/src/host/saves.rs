//! The F1 menu's save actions: the game's saves copied out to the player's Documents
//! (`Documents\sixmoon saves\save-<date>-<time>`), and one copied back in. A save is put back
//! at the next start, before the game runs (`sixmoon play`, `apply_pending_import`): the game
//! writes its saves while it runs and when it closes, and would write over one put in now.

use std::path::{Path, PathBuf};

/// The title's folder of saves and storage: `SIXMOON_SAVE_DATA` (set by `sixmoon play`, the
/// data folder), its `7952987A`.
fn title_data() -> Option<PathBuf> {
    let data = std::env::var_os("SIXMOON_SAVE_DATA").map(PathBuf::from).or_else(|| {
        std::env::var_os("LOCALAPPDATA").map(|l| PathBuf::from(l).join("sixmoon").join("data"))
    })?;
    Some(data.join("7952987A"))
}

/// `Documents\sixmoon saves`, where Windows keeps this user's Documents.
pub(crate) fn folder() -> Option<PathBuf> {
    static FOLDER: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
    FOLDER
        .get_or_init(|| {
            let asked = std::process::Command::new("powershell")
                .args(["-NoProfile", "-Command", "[Environment]::GetFolderPath('MyDocuments')"])
                .output()
                .ok()
                .and_then(|o| String::from_utf8(o.stdout).ok())
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty());
            let docs = asked
                .map(PathBuf::from)
                .or_else(|| std::env::var_os("USERPROFILE").map(|u| PathBuf::from(u).join("Documents")))?;
            Some(docs.join("sixmoon saves"))
        })
        .clone()
}

fn copy_tree(from: &Path, to: &Path) -> std::io::Result<u64> {
    let mut n = 0;
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            n += copy_tree(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), &target)?;
            n += 1;
        }
    }
    Ok(n)
}

fn stamp() -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    // (UTC; a name, not a clock.)
    let (days, secs) = (now / 86_400, now % 86_400);
    let (y, m, d) = civil(days as i64);
    format!("{y:04}{m:02}{d:02}-{:02}{:02}{:02}", secs / 3600, secs / 60 % 60, secs % 60)
}

/// Days since 1970-01-01 as a date (Howard Hinnant's algorithm).
fn civil(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

/// Copies the saves and the game's stored settings into a new folder of `folder()` named
/// `<prefix>-<date>-<time>`, and returns it.
pub(super) fn export_as(prefix: &str) -> Result<PathBuf, String> {
    let from = title_data().ok_or("no data folder")?;
    let to = folder().ok_or("no Documents folder")?.join(format!("{prefix}-{}", stamp()));
    let mut copied = 0;
    for part in ["saves", "storage"] {
        let source = from.join(part);
        if source.is_dir() {
            copied += copy_tree(&source, &to.join(part)).map_err(|e| e.to_string())?;
        }
    }
    if copied == 0 {
        let _ = std::fs::remove_dir_all(&to);
        return Err("no save yet".into());
    }
    tracing::info!(folder = %to.display(), files = copied, "settings menu: saves exported");
    Ok(to)
}

/// [`export_as`] `save`, and the folder shown in Explorer.
pub(super) fn export() -> Result<PathBuf, String> {
    let to = export_as("save")?;
    let _ = std::process::Command::new("explorer").arg(&to).spawn();
    Ok(to)
}

/// The newest folder of `folder()` that holds saves (an export, or one put there by hand).
pub(super) fn newest() -> Option<PathBuf> {
    let dir = folder()?;
    std::fs::read_dir(&dir)
        .ok()?
        .flatten()
        .filter(|e| e.path().join("saves").is_dir())
        .filter(|e| !e.file_name().to_string_lossy().starts_with("antes-de-importar"))
        .max_by_key(|e| e.metadata().and_then(|m| m.modified()).ok())
        .map(|e| e.path())
}

/// Notes `from` to be put in at the next start (`import-pending.txt` beside the saves).
pub(super) fn queue_import(from: &Path) -> Result<(), String> {
    let data = title_data().ok_or("no data folder")?;
    std::fs::create_dir_all(&data).map_err(|e| e.to_string())?;
    std::fs::write(data.join("import-pending.txt"), from.to_string_lossy().as_bytes()).map_err(|e| e.to_string())?;
    tracing::info!(from = %from.display(), "settings menu: save import queued for the next start");
    Ok(())
}

/// At a start, before the game runs: a save queued by the menu replaces the saves (those there
/// are exported first, `antes-de-importar-<date>`). What happened, for the console.
pub fn apply_pending_import(data: &Path) -> Option<String> {
    let title = data.join("7952987A");
    let marker = title.join("import-pending.txt");
    let from = PathBuf::from(std::fs::read_to_string(&marker).ok()?.trim());
    let _ = std::fs::remove_file(&marker);
    if !from.join("saves").is_dir() {
        return Some(format!("Save import skipped: {} has no saves folder.", from.display()));
    }
    let kept = if title.join("saves").is_dir() {
        let to = folder().map(|f| f.join(format!("antes-de-importar-{}", stamp())));
        match to {
            Some(to) => match ["saves", "storage"].iter().try_for_each(|part| {
                let source = title.join(part);
                if source.is_dir() { copy_tree(&source, &to.join(part)).map(drop) } else { Ok(()) }
            }) {
                Ok(()) => Some(to),
                Err(e) => return Some(format!("Save import skipped: the current save could not be kept first ({e}).")),
            },
            None => return Some("Save import skipped: no Documents folder to keep the current save in.".into()),
        }
    } else {
        None
    };
    for part in ["saves", "storage"] {
        let source = from.join(part);
        if source.is_dir() {
            let target = title.join(part);
            let _ = std::fs::remove_dir_all(&target);
            if let Err(e) = copy_tree(&source, &target) {
                return Some(format!("Save import failed while copying {part}: {e}"));
            }
        }
    }
    Some(match kept {
        Some(k) => format!("Save imported from {} (the one before it is kept in {}).", from.display(), k.display()),
        None => format!("Save imported from {}.", from.display()),
    })
}
