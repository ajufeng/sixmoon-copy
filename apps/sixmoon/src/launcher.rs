//! The launcher: what a double click on `sixmoon.exe` opens (`sixmoon launcher`). A window of
//! its own (`scripts\launcher.ps1`, built in, run by Windows PowerShell as WPF) with everything
//! of the F1 menu and more before the game starts: play, the settings and the controls, the
//! settings recommended for this PC, preloading the shaders, the saves, the downloads the game
//! can use (NVIDIA's DLSS, Microsoft's newer Direct3D 12, MFG Unlocker), the logs,
//! installing sixmoon as an app of this PC (Start menu, desktop, Windows' list of installed
//! apps) and the project's page. In Portuguese (Brazil), English and Spanish.
//!
//! What it shows of the settings comes from the program itself (`sixmoon launcher-data`: the F1
//! menu's own list, `sixmoon_gpu::launcher_json`), so the two always say the same.
//!
//! The windows of commands stay hidden: a start that has its console to itself (a double click,
//! RecompLauncher, this launcher) hides it ([`hide_own_console`]) unless the launcher's "show
//! the command windows" (`SIXMOON_SHOW_CONSOLE=1` in `sixmoon-settings.txt`) asks for it; a start
//! from a terminal keeps printing there.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::{Context, Result};

/// `scripts\launcher.ps1`.
const SCRIPT: &str = include_str!("../../../scripts/launcher.ps1");
/// `scripts\update.ps1`: the updater `sixmoon update` starts.
const UPDATER: &str = include_str!("../../../scripts/update.ps1");
/// What is new in each version, for the launcher's What's new page: the release's own
/// readmes (Portuguese; English, which the Spanish launcher shows too).
const NOTES_PT: &str = include_str!("../../../docs/release/LEIA-ME.txt");
const NOTES_EN: &str = include_str!("../../../docs/release/README.txt");
/// The project's GitHub repository, for the updater.
const REPO_NAME: &str = "srmooon/sixmoon";
/// The launcher's pictures: sixmoon's own art (`assets\launcher`).
const PICTURES: [(&str, &[u8]); 3] = [
    ("icon.png", include_bytes!("../../../assets/launcher/icon.png")),
    ("logo.png", include_bytes!("../../../assets/launcher/logo.png")),
    ("backdrop.jpg", include_bytes!("../../../assets/launcher/backdrop.jpg")),
];
/// Where the launcher's "Send the log" sends a log the player agreed to send (a Discord
/// webhook of the project's own channel), set when a release is built
/// (`SIXMOON_LOG_HOOK`) and never kept in the repository. Empty: the launcher saves the
/// cleaned log on the desktop for the player to send.
const LOG_HOOK: &str = match option_env!("SIXMOON_LOG_HOOK") {
    Some(hook) => hook,
    None => "",
};
/// The project's page.
pub(crate) const REPO: &str = "https://github.com/srmooon/sixmoon";
/// Where `sixmoon install` puts the program.
const APP: &str = "sixmoon";
/// The key of Windows' list of installed apps.
const UNINSTALL_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\sixmoon";

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

static HIDDEN: AtomicBool = AtomicBool::new(false);

/// Whether a question may be asked in this window: there is one, and it is shown.
pub(crate) fn interactive() -> bool {
    use std::io::IsTerminal;
    std::io::stdin().is_terminal() && !HIDDEN.load(Ordering::Relaxed)
}

/// `%LOCALAPPDATA%\sixmoon` (or `SIXMOON_HOME`).
fn home() -> Option<PathBuf> {
    if let Some(home) = sixmoon_core::config::home_override() {
        return Some(home);
    }
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("sixmoon"))
}

/// `SIXMOON_SHOW_CONSOLE` as `sixmoon-settings.txt` (or the environment) has it.
fn console_asked() -> bool {
    if std::env::var_os("SIXMOON_SHOW_CONSOLE").is_some_and(|v| v == "1") {
        return true;
    }
    let text = home().and_then(|h| std::fs::read_to_string(h.join("sixmoon-settings.txt")).ok()).unwrap_or_default();
    text.lines()
        .filter_map(|l| l.split_once('='))
        .any(|(k, v)| k.trim() == "SIXMOON_SHOW_CONSOLE" && v.trim() == "1")
}

/// Hides this program's window of commands when it has one to itself (a double click, another
/// launcher; not a terminal it was typed in) and the player did not ask to see it.
///
/// With `always` (the launcher, the updater, the uninstaller: their children all start with
/// no window of their own) it also lets go of that console. Where Windows hands new consoles
/// to Windows Terminal (Windows 11's default), the window found is not the one shown: hiding
/// it left an empty Terminal window beside the launcher for as long as it was open (the
/// player, 5 December 2026). Let go of, the console ends and Terminal closes its window.
/// (Printing afterwards goes nowhere: Rust's standard output takes a lost console as a sink.)
pub(crate) fn hide_own_console(always: bool) {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetConsoleWindow() -> *mut core::ffi::c_void;
        fn GetConsoleProcessList(list: *mut u32, count: u32) -> u32;
        fn FreeConsole() -> i32;
        fn GetStdHandle(which: u32) -> *mut core::ffi::c_void;
        fn SetStdHandle(which: u32, handle: *mut core::ffi::c_void) -> i32;
        fn GetFileType(file: *mut core::ffi::c_void) -> u32;
    }
    #[link(name = "user32")]
    unsafe extern "system" {
        fn ShowWindow(window: *mut core::ffi::c_void, show: i32) -> i32;
    }
    if !always && console_asked() {
        return;
    }
    let mut list = [0u32; 4];
    // SAFETY: plain queries; room for four process ids.
    let (window, sharing) = unsafe { (GetConsoleWindow(), GetConsoleProcessList(list.as_mut_ptr(), list.len() as u32)) };
    if window.is_null() || sharing > 1 {
        return;
    }
    // SAFETY: our own console's window.
    unsafe { ShowWindow(window, 0) };
    if always {
        // The standard handles that were the console's are dead once it is let go of, and a
        // child given them does not start: the first build of this left the launcher closing
        // at once ("starting Windows PowerShell for the launcher's window", exit 1). Set to
        // none, a child starts with none and printing here goes nowhere. (Handles redirected
        // to a file or a pipe are not the console's and stay.)
        const CHAR: u32 = 2;
        for which in [-10i32, -11, -12] {
            let which = which as u32;
            // SAFETY: plain queries and a change of this process's own standard handles.
            unsafe {
                let handle = GetStdHandle(which);
                if !handle.is_null() && handle as isize != -1 && GetFileType(handle) == CHAR {
                    SetStdHandle(which, std::ptr::null_mut());
                }
            }
        }
        // SAFETY: detaches this process from its console, which no other process shares.
        unsafe { FreeConsole() };
    }
    HIDDEN.store(true, Ordering::Relaxed);
}

/// A message in a window of its own (for a start with its window of commands hidden).
pub(crate) fn message(title: &str, text: &str) {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn MessageBoxW(window: *mut core::ffi::c_void, text: *const u16, title: *const u16, kind: u32) -> i32;
    }
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (t, c) = (wide(title), wide(text));
    // SAFETY: both strings end in NUL; no owner window.
    unsafe { MessageBoxW(std::ptr::null_mut(), c.as_ptr(), t.as_ptr(), 0x40) };
}

/// Whether the window of commands was hidden ([`hide_own_console`]).
pub(crate) fn hidden() -> bool {
    HIDDEN.load(Ordering::Relaxed)
}

/// A string as JSON writes it.
fn json(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn json_path(p: Option<&Path>) -> String {
    p.map_or_else(|| "null".to_owned(), |p| json(&p.to_string_lossy()))
}

/// The folder sixmoon is installed into: `%LOCALAPPDATA%\Programs\sixmoon`.
fn install_dir() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Programs").join(APP))
}

/// The newest file of `dir` whose name passes `keep`: its modification time (seconds since 1970).
fn newest(dir: &Path, keep: impl Fn(&str) -> bool) -> Option<u64> {
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter(|e| keep(&e.file_name().to_string_lossy()))
        .filter_map(|e| e.metadata().ok()?.modified().ok())
        .filter_map(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .max()
}

/// `sixmoon launcher-data`: everything the launcher shows, as one JSON object.
pub(crate) fn data() -> String {
    let program = std::env::current_exe().ok();
    let here = program.as_ref().and_then(|p| p.parent().map(Path::to_path_buf));
    let home = home();
    let game = crate::play::game_quietly();
    let build = game.as_ref().and_then(|g| {
        let bytes = std::fs::read(g).ok()?;
        let hash = blake3::hash(&bytes).to_hex().to_string();
        Some(sixmoon_game::identify(&hash).map_or_else(|| "unknown".to_owned(), |b| b.label.to_owned()))
    });
    let installed = match (install_dir(), here.as_ref()) {
        (Some(i), Some(h)) => {
            let plain = |p: &Path| p.to_string_lossy().to_lowercase().trim_end_matches('\\').to_owned();
            plain(&i) == plain(h)
        }
        _ => false,
    };
    let registered = std::process::Command::new("reg")
        .args(["query", UNINSTALL_KEY])
        .creation_flags_hidden()
        .output()
        .is_ok_and(|o| o.status.success());
    let preloaded = home.as_ref().and_then(|h| newest(&h.join("preloaded"), |n| !n.ends_with(".no")));
    let downloads = crate::play::downloads();
    let docs = crate::play::documents_saves();
    // NVIDIA's cards only (`refused_card`): the launcher's Play is shut on any other.
    let refused = sixmoon_shader::emit::host::refused_card(false);
    let card = sixmoon_shader::emit::host::game_card().map(|(name, _)| name.trim().to_owned());
    let fields = [
        ("version", json(env!("CARGO_PKG_VERSION"))),
        ("repo", json(REPO)),
        ("program", json_path(program.as_deref())),
        ("here", json_path(here.as_deref())),
        ("home", json_path(home.as_deref())),
        ("settings", json_path(home.as_ref().map(|h| h.join("sixmoon-settings.txt")).as_deref())),
        ("bindings", json_path(home.as_ref().map(|h| h.join("bindings.ini")).as_deref())),
        ("data", json_path(home.as_ref().map(|h| h.join("data").join("7952987A")).as_deref())),
        ("logs", json_path(home.as_ref().map(|h| h.join("logs")).as_deref())),
        ("log_hook", json(LOG_HOOK)),
        ("mods", json_path(home.as_ref().map(|h| h.join("mods")).as_deref())),
        ("notes_pt", json(NOTES_PT)),
        ("notes_en", json(NOTES_EN)),
        ("exports", json_path(docs.as_deref())),
        ("game", json_path(game.as_deref())),
        ("build", build.map_or_else(|| "null".to_owned(), |b| json(&b))),
        ("installed", installed.to_string()),
        ("registered", registered.to_string()),
        ("install_dir", json_path(install_dir().as_deref())),
        ("preloaded", preloaded.map_or_else(|| "null".to_owned(), |t| t.to_string())),
        ("recommended_offered", home.as_ref().is_some_and(|h| h.join("recommended").exists()).to_string()),
        ("wine", crate::on_wine().to_string()),
        ("nvidia", refused.is_none().to_string()),
        ("card", card.map_or_else(|| "null".to_owned(), |c| json(&c))),
        ("downloads", downloads),
        ("default_bindings", json(crate::play::default_bindings())),
        ("menu", sixmoon_hle::launcher_json()),
    ];
    let body: Vec<String> = fields.iter().map(|(k, v)| format!("{}:{}", json(k), v)).collect();
    format!("{{{}}}", body.join(","))
}

/// Process creation without a window of commands.
trait Hidden {
    fn creation_flags_hidden(&mut self) -> &mut Self;
}

impl Hidden for std::process::Command {
    fn creation_flags_hidden(&mut self) -> &mut Self {
        use std::os::windows::process::CommandExt;
        self.creation_flags(CREATE_NO_WINDOW)
    }
}

/// `sixmoon launcher`: the launcher's window, until it is closed.
pub(crate) fn open() -> Result<()> {
    hide_own_console(true);
    if crate::on_wine() {
        println!("Wine/Proton: sixmoon is made for Windows and may not work here.");
    }
    let program = std::env::current_exe().context("this program's own path")?;
    let dir = home().context("no %LOCALAPPDATA%")?.join("launcher");
    std::fs::create_dir_all(&dir).with_context(|| format!("creating {}", dir.display()))?;
    for (name, bytes) in PICTURES {
        let path = dir.join(name);
        if std::fs::metadata(&path).map_or(true, |m| m.len() != bytes.len() as u64) {
            std::fs::write(&path, bytes).with_context(|| format!("writing {}", path.display()))?;
        }
    }
    let script = dir.join("launcher.ps1");
    // (With its byte order mark: Windows PowerShell reads a file without one in the system's code page.)
    let text = if SCRIPT.starts_with('\u{feff}') { SCRIPT.to_owned() } else { format!("\u{feff}{SCRIPT}") };
    std::fs::write(&script, text).with_context(|| format!("writing {}", script.display()))?;
    let status = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-STA", "-ExecutionPolicy", "Bypass", "-WindowStyle", "Hidden", "-File"])
        .arg(&script)
        .arg("-Exe")
        .arg(&program)
        .arg("-Pictures")
        .arg(&dir)
        .creation_flags_hidden()
        .status()
        .context("starting Windows PowerShell for the launcher's window")?;
    if !status.success() {
        message("sixmoon", &format!("The launcher's window closed with an error ({status}). sixmoon play starts the game without it."));
    }
    Ok(())
}

/// `sixmoon update`: starts the updater (`scripts\update.ps1`) on its own and returns, so this
/// program (and the launcher that asked) can close before the updater replaces it. The updater
/// waits for every sixmoon.exe of this folder to end, downloads the newest release's zip from
/// the project's GitHub page, checks it against what GitHub lists, unpacks it over this folder
/// and starts the launcher again.
pub(crate) fn update(lang: &str) -> Result<()> {
    hide_own_console(true);
    let program = std::env::current_exe().context("this program's own path")?;
    let dir = home().context("no %LOCALAPPDATA%")?.join("launcher");
    std::fs::create_dir_all(&dir).with_context(|| format!("creating {}", dir.display()))?;
    let script = dir.join("update.ps1");
    let text = if UPDATER.starts_with('\u{feff}') { UPDATER.to_owned() } else { format!("\u{feff}{UPDATER}") };
    std::fs::write(&script, text).with_context(|| format!("writing {}", script.display()))?;
    use std::os::windows::process::CommandExt;
    // In a process group of its own and out of this program's job where Windows lets it (a
    // launcher that started us may end its job, and the updater with it, when we close);
    // otherwise in it. (Detached from any console, Windows PowerShell ended before its first
    // line: the console it gets is a hidden one, as the launcher's.)
    const NEW_GROUP: u32 = 0x0000_0200;
    const BREAKAWAY: u32 = 0x0100_0000;
    let start = |flags: u32| {
        std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-STA", "-ExecutionPolicy", "Bypass", "-File"])
            .arg(&script)
            .arg("-Exe")
            .arg(&program)
            .args(["-Lang", lang, "-Repo", REPO_NAME])
            .creation_flags(flags)
            .spawn()
    };
    start(NEW_GROUP | BREAKAWAY | CREATE_NO_WINDOW)
        .or_else(|_| start(NEW_GROUP | CREATE_NO_WINDOW))
        .context("starting the updater")?;
    Ok(())
}

/// Shortcut `name` (`.lnk`) in `folder` to `target`, through Windows' own shell object.
fn shortcut(folder: &Path, name: &str, target: &Path) -> Result<()> {
    let quote = |p: &Path| p.to_string_lossy().replace('\'', "''");
    let link = folder.join(format!("{name}.lnk"));
    let command = format!(
        "$s = (New-Object -ComObject WScript.Shell).CreateShortcut('{}'); $s.TargetPath = '{}'; $s.WorkingDirectory = '{}'; $s.IconLocation = '{},0'; $s.Description = 'sixmoon'; $s.Save()",
        quote(&link),
        quote(target),
        quote(target.parent().unwrap_or(Path::new("."))),
        quote(target)
    );
    let ok = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-Command", &command])
        .creation_flags_hidden()
        .status()
        .is_ok_and(|s| s.success());
    anyhow::ensure!(ok, "the shortcut {} was not made", link.display());
    Ok(())
}

/// Windows' own folders: the desktop and the Start menu's programs.
fn shell_folder(name: &str) -> Option<PathBuf> {
    let out = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-Command", &format!("[Environment]::GetFolderPath('{name}')")])
        .creation_flags_hidden()
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    (!text.is_empty()).then(|| PathBuf::from(text))
}

/// `reg add` of one value under [`UNINSTALL_KEY`].
fn reg(name: &str, kind: &str, value: &str) -> bool {
    std::process::Command::new("reg")
        .args(["add", UNINSTALL_KEY, "/v", name, "/t", kind, "/d", value, "/f"])
        .creation_flags_hidden()
        .status()
        .is_ok_and(|s| s.success())
}

/// `sixmoon install`: the program (and what comes with it) into `%LOCALAPPDATA%\Programs\sixmoon`,
/// a shortcut in the Start menu (and on the desktop with `desktop`), and an entry in Windows'
/// list of installed apps, from which `sixmoon uninstall` takes it away again. The saves,
/// settings and shaders stay where they are (`%LOCALAPPDATA%\sixmoon`).
pub(crate) fn install(desktop: bool) -> Result<()> {
    let program = std::env::current_exe().context("this program's own path")?;
    let here = program.parent().map(Path::to_path_buf).unwrap_or_default();
    let to = install_dir().context("no %LOCALAPPDATA%")?;
    std::fs::create_dir_all(&to).with_context(|| format!("creating {}", to.display()))?;
    let same = std::fs::canonicalize(&here).ok() == std::fs::canonicalize(&to).ok();
    if !same {
        // the program, the files that come with a release, and the folders it reads beside it
        for entry in std::fs::read_dir(&here).with_context(|| format!("reading {}", here.display()))?.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            let lower = name.to_ascii_lowercase();
            let file = entry.file_type().is_ok_and(|t| t.is_file());
            let wanted_file = lower == "sixmoon.exe"
                || lower.ends_with(".txt") && (lower.starts_with("leia") || lower.starts_with("readme") || lower.starts_with("lea"))
                || lower == "license"
                || lower == "assets.md"
                || lower == "recomplauncher.json";
            let wanted_dir = matches!(lower.as_str(), "pipelines" | "d3d12" | "mods");
            if file && wanted_file {
                std::fs::copy(entry.path(), to.join(&name)).with_context(|| format!("copying {name}"))?;
            } else if !file && wanted_dir {
                copy_tree(&entry.path(), &to.join(&name))?;
            }
        }
    }
    let exe = to.join("sixmoon.exe");
    // The game's folder, remembered for the installed program (it is no longer beside it).
    if let Some(game) = crate::play::game_quietly() {
        crate::play::remember_game(&game);
    }
    if let Some(menu) = shell_folder("Programs") {
        shortcut(&menu, "sixmoon", &exe)?;
    }
    if desktop && let Some(desk) = shell_folder("Desktop") {
        shortcut(&desk, "sixmoon", &exe)?;
    }
    let size_kb: u64 = walk_size(&to) / 1024;
    let quoted = format!("\"{}\"", exe.display());
    let ok = reg("DisplayName", "REG_SZ", "sixmoon")
        && reg("DisplayVersion", "REG_SZ", env!("CARGO_PKG_VERSION"))
        && reg("Publisher", "REG_SZ", "srmoon")
        && reg("DisplayIcon", "REG_SZ", &format!("{},0", exe.display()))
        && reg("InstallLocation", "REG_SZ", &to.to_string_lossy())
        && reg("UninstallString", "REG_SZ", &format!("{quoted} uninstall"))
        && reg("URLInfoAbout", "REG_SZ", REPO)
        && reg("HelpLink", "REG_SZ", &format!("{REPO}/issues"))
        && reg("URLUpdateInfo", "REG_SZ", &format!("{REPO}/releases"))
        && reg("NoModify", "REG_DWORD", "1")
        && reg("NoRepair", "REG_DWORD", "1")
        && reg("EstimatedSize", "REG_DWORD", &size_kb.to_string());
    anyhow::ensure!(ok, "the entry in Windows' list of installed apps was not written");
    println!("sixmoon {} installed into {}", env!("CARGO_PKG_VERSION"), to.display());
    Ok(())
}

fn copy_tree(from: &Path, to: &Path) -> Result<()> {
    std::fs::create_dir_all(to).with_context(|| format!("creating {}", to.display()))?;
    for entry in std::fs::read_dir(from).with_context(|| format!("reading {}", from.display()))?.flatten() {
        let target = to.join(entry.file_name());
        if entry.file_type().is_ok_and(|t| t.is_dir()) {
            copy_tree(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), &target).with_context(|| format!("copying {}", entry.path().display()))?;
        }
    }
    Ok(())
}

fn walk_size(dir: &Path) -> u64 {
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| match e.file_type() {
            Ok(t) if t.is_dir() => walk_size(&e.path()),
            _ => e.metadata().map_or(0, |m| m.len()),
        })
        .sum()
}

/// `sixmoon uninstall`: asks, then takes away the shortcuts, the entry in Windows' list of
/// installed apps and the installed program's folder (once this process has ended). The saves,
/// settings and shaders in `%LOCALAPPDATA%\sixmoon` stay.
pub(crate) fn uninstall(quiet: bool) -> Result<()> {
    hide_own_console(true);
    #[link(name = "user32")]
    unsafe extern "system" {
        fn MessageBoxW(window: *mut core::ffi::c_void, text: *const u16, title: *const u16, kind: u32) -> i32;
    }
    if !quiet {
        let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
        let (t, c) = (
            wide("sixmoon"),
            wide("Uninstall sixmoon? / Desinstalar o sixmoon? / ¿Desinstalar sixmoon?\n\nYour saves and settings stay in %LOCALAPPDATA%\\sixmoon.\nOs saves e as configurações ficam em %LOCALAPPDATA%\\sixmoon.\nLas partidas y los ajustes quedan en %LOCALAPPDATA%\\sixmoon."),
        );
        // SAFETY: both strings end in NUL; Yes/No, a question.
        if unsafe { MessageBoxW(std::ptr::null_mut(), c.as_ptr(), t.as_ptr(), 0x4 | 0x20) } != 6 {
            return Ok(());
        }
    }
    // The launcher's shortcut and the launcher's "play straight away" ones, in each language.
    for folder in ["Programs", "Desktop"] {
        if let Some(f) = shell_folder(folder) {
            for name in ["sixmoon", "sixmoon - jogar direto", "sixmoon - play now", "sixmoon - jugar directo"] {
                let _ = std::fs::remove_file(f.join(format!("{name}.lnk")));
            }
        }
    }
    let _ = std::process::Command::new("reg").args(["delete", UNINSTALL_KEY, "/f"]).creation_flags_hidden().status();
    if let Some(dir) = install_dir().filter(|d| d.is_dir()) {
        // This program may be in it: a process of its own removes the folder once this one ended.
        // (Given to cmd as it is: Rust's quoting of an argument puts backslashes before the
        // quotes, which cmd does not read, and the folder was never removed.)
        use std::os::windows::process::CommandExt;
        let command = format!("/c ping -n 3 127.0.0.1 >nul & rmdir /s /q \"{}\"", dir.display());
        let _ = std::process::Command::new("cmd.exe").raw_arg(&command).creation_flags_hidden().spawn();
    }
    if !quiet {
        message("sixmoon", "sixmoon was uninstalled. / O sixmoon foi desinstalado. / sixmoon se desinstaló.");
    }
    Ok(())
}
