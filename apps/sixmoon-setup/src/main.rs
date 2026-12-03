//! `sixmoon-setup.exe`: the installer a release carries beside its zip (1.2.2), for a player
//! who downloads sixmoon from the project's GitHub page and would rather not unpack a zip and
//! press "Install as an app" in the launcher. Two clicks, and sixmoon is an app of the PC.
//!
//! It is small on purpose and holds no sixmoon of its own, so it always installs the newest
//! release. It writes its window (`scripts\setup.ps1`, run by Windows PowerShell as WPF, in the
//! launcher's look and with the launcher's pictures) into a folder of its own under %TEMP%, and
//! that window does the rest: it downloads the newest release's zip from GitHub, checks it
//! against the size and SHA-256 GitHub lists for it, unpacks it and runs its
//! `sixmoon.exe install` (the program into `%LOCALAPPDATA%\Programs\sixmoon`, a shortcut in the
//! Start menu and, if asked, on the desktop, an entry in Windows' list of installed apps). The
//! saves, settings and shaders in `%LOCALAPPDATA%\sixmoon` are not touched.
//!
//! Its arguments go to the window as they are: `-Test <folder>` installs into that folder only
//! (no shortcuts, no entry in the list of apps: what the checks before a release use),
//! `-Zip <file>` takes a release zip already on disk instead of the download, `-Lang pt|en|es`
//! picks the language (Windows' own otherwise), and `-Snapshot <folder>` saves each page of the
//! window as a picture there and closes.
#![windows_subsystem = "windows"]

use std::path::{Path, PathBuf};

/// `scripts\setup.ps1`.
const SCRIPT: &str = include_str!("../../../scripts/setup.ps1");
/// The launcher's pictures: sixmoon's own art (`assets\launcher`).
const PICTURES: [(&str, &[u8]); 3] = [
    ("icon.png", include_bytes!("../../../assets/launcher/icon.png")),
    ("logo.png", include_bytes!("../../../assets/launcher/logo.png")),
    ("backdrop.jpg", include_bytes!("../../../assets/launcher/backdrop.jpg")),
];
/// The project's GitHub repository, where the release comes from.
const REPO_NAME: &str = "srmooon/sixmoon";

/// The script as Windows PowerShell reads it: with a byte order mark (without one it is read in
/// the system's code page, and every accent breaks).
fn script_text() -> String {
    if SCRIPT.starts_with('\u{feff}') { SCRIPT.to_owned() } else { format!("\u{feff}{SCRIPT}") }
}

/// The window's files, in a folder of this run's own.
fn unpack(dir: &Path) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    for (name, bytes) in PICTURES {
        std::fs::write(dir.join(name), bytes)?;
    }
    let script = dir.join("setup.ps1");
    std::fs::write(&script, script_text())?;
    Ok(script)
}

#[cfg(windows)]
fn message(text: &str) {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn MessageBoxW(window: *mut core::ffi::c_void, text: *const u16, title: *const u16, kind: u32) -> i32;
    }
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (t, c) = (wide("sixmoon"), wide(text));
    // SAFETY: both strings end in NUL; no owner window; a warning with OK.
    unsafe { MessageBoxW(std::ptr::null_mut(), c.as_ptr(), t.as_ptr(), 0x30) };
}

#[cfg(windows)]
fn main() {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let temp = std::env::temp_dir().join(format!("sixmoon-setup-{}", std::process::id()));
    let script = match unpack(&temp) {
        Ok(s) => s,
        Err(e) => {
            message(&format!("The installer could not write its files into {}: {e}", temp.display()));
            std::process::exit(1);
        }
    };
    let status = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-STA", "-ExecutionPolicy", "Bypass", "-WindowStyle", "Hidden", "-File"])
        .arg(&script)
        .arg("-Pictures")
        .arg(&temp)
        .args(["-Repo", REPO_NAME])
        .args(std::env::args_os().skip(1))
        .creation_flags(CREATE_NO_WINDOW)
        .status();
    let _ = std::fs::remove_dir_all(&temp);
    match status {
        Ok(s) => std::process::exit(s.code().unwrap_or(1)),
        Err(e) => {
            message(&format!(
                "Windows PowerShell did not start ({e}). Download sixmoon's zip from https://github.com/{REPO_NAME}/releases instead."
            ));
            std::process::exit(1);
        }
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("sixmoon-setup installs sixmoon on Windows.");
    std::process::exit(1);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_is_written_with_its_pictures_and_a_byte_order_mark() {
        let dir = std::env::temp_dir().join(format!("sixmoon-setup-test-{}", std::process::id()));
        let script = unpack(&dir).expect("written");
        let bytes = std::fs::read(&script).expect("read back");
        assert!(bytes.starts_with(&[0xEF, 0xBB, 0xBF]), "Windows PowerShell needs the byte order mark");
        assert_eq!(bytes.windows(3).filter(|w| w == &[0xEF, 0xBB, 0xBF]).count(), 1, "one mark, not two");
        for (name, data) in PICTURES {
            assert_eq!(std::fs::read(dir.join(name)).expect("picture").len(), data.len(), "{name}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_window_takes_the_arguments_the_program_gives_it() {
        // The parameters main passes (-Pictures, -Repo) and the ones the docs name.
        for name in ["$Pictures", "$Repo", "$Test", "$Zip", "$Lang", "$Snapshot"] {
            assert!(SCRIPT.contains(&format!("[string]{name}")), "setup.ps1 has no parameter {name}");
        }
    }

    #[test]
    fn it_downloads_only_from_the_projects_own_releases() {
        assert!(SCRIPT.contains("https://api.github.com/repos/$Repo/releases/latest"));
        assert!(SCRIPT.contains("https://github.com/$Repo/releases/download/"));
        assert!(SCRIPT.contains("sixmoon-*-windows.zip"));
    }
}
