//! `sixmoon play`, and `sixmoon` started with no command at all (a double
//! click): the title with the settings this fork plays with, so that the
//! program alone, put beside the title's `game_scarlett_master.exe`, is all
//! there is to start. What `scripts\play-foxhound.ps1` does, built in.
//!
//! Nothing is written beside the program or into the title's folder: the
//! settings the F1 menu saves (`sixmoon-settings.txt`), the logs and NVIDIA's
//! files are kept under `%LOCALAPPDATA%\sixmoon`, where the caches and the
//! saves already are.
//!
//! NVIDIA's DLSS and frame generation files are NVIDIA's and are not part of
//! this program. Where they are missing, the first start asks once whether to
//! fetch them from NVIDIA's own GitHub (`sixmoon get-dlss` does it later);
//! without them the title runs with its own upscaling.
//!
//! The one thing that goes beside the program: on a PC whose Direct3D 12 runs
//! no shader model 6.6 (Windows 10's own stops at 6.5), Microsoft's newer
//! runtime, `D3D12\D3D12Core.dll` from Microsoft's NuGet package, after asking
//! (`sixmoon get-d3d12`). Windows loads it only from there (main.rs).
//!
//! MFG Unlocker, someone else's mod that unlocks DLSS Frame Generation on RTX
//! 20 and 30 cards, is an option (F1, MFG UNLOCKER; off by default, asked once
//! on such a card): on, it is fetched from its author's GitHub release into
//! `%LOCALAPPDATA%\sixmoon\mfg-unlocker` and loaded by this program at a start
//! with DLSS frame generation on or ready (`sixmoon get-mfg` fetches it by
//! hand). It writes its own logs and settings beside the program.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

/// The title's executable, looked for beside this program.
const GAME: &str = "game_scarlett_master.exe";

/// `scripts\get-nvidia-sdks.ps1`, run by Windows PowerShell.
const FETCH: &str = include_str!("../../../scripts/get-nvidia-sdks.ps1");

/// `scripts\get-d3d12.ps1`, run by Windows PowerShell.
const FETCH_D3D12: &str = include_str!("../../../scripts/get-d3d12.ps1");

/// The settings the title is started with (`scripts\play-foxhound.ps1` has
/// the same, with what each is for).
const SETTINGS: &[(&str, &str)] = &[
    // Submission and copy machinery
    ("SIXMOON_THIN", "1"),
    ("SIXMOON_JOIN_PARTS", "8"),
    ("SIXMOON_RELAY", "2"),
    ("SIXMOON_RELAY_COPY", "1"),
    ("SIXMOON_WIDE_BACK", "1"),
    ("SIXMOON_CARD_REHASH_RUNS", "1"),
    ("SIXMOON_JOIN_COPIES", "1"),
    ("SIXMOON_CARD_STEPS", "2"),
    // Not SIXMOON_CARD_AWAKE (a compute job kept running between the submissions): measured in
    // the game it was slower, 17.4 frames a second against 19.0 on an RTX 4070 Ti SUPER, and it
    // held a menu back (#771). `--set SIXMOON_CARD_AWAKE=1` turns it on.
    ("SIXMOON_CARD_BUFFERS_MIN_KB", "64"),
    ("SIXMOON_INDIRECT_WINDOW", "1"),
    ("SIXMOON_INDIRECT_BATCH", "2"),
    // Off with the memory set below (see SIXMOON_SAMPLED_EVICT): textures go up when drawn.
    ("SIXMOON_UPLOAD_AHEAD", "0"),
    ("SIXMOON_SHOW_AFTER", "1"),
    ("SIXMOON_MAP_THREADS", "1"),
    // A frame's texture passes within 8 ms together; helpers woken at each submission's start
    // (foxhound 0.2.0-pre.4, from its PR #13; its launcher sets 8 and 1)
    ("SIXMOON_TEXSPK_PASS_MS", "8"),
    ("SIXMOON_PASSES_HOT", "1"),
    // The layer's threads a frame waits for, above normal priority (foxhound: cutscene worst second 74.8 -> 63.8 ms)
    ("SIXMOON_HELPER_PRIORITY", "1"),
    // Shader writes into big write-combined copies stay on the card
    ("SIXMOON_WC_NO_BACK", "1"),
    ("SIXMOON_WC_NO_BACK_MIN_KB", "1024"),
    // The title's page-mapping copies kept without Windows views
    ("SIXMOON_SOFT_VIEWS", "copies"),
    // Textures
    ("SIXMOON_TEXTURE_POOL", "1"),
    ("SIXMOON_RIPE_BLOCKS", "0"),
    ("SIXMOON_TEXTURE_NO_WAIT", "1"),
    ("SIXMOON_TEXTURE_CATCHUP", "1"),
    ("SIXMOON_TEXTURE_STAGE_MS", "24"),
    // Off again (2026-11-28) while foliage flickers in play: was "auto".
    ("SIXMOON_LEVELS_ON_DEMAND", "0"),
    // Off while foliage flickers in the combined build (#1006 with wave 1, 2026-11-28).
    ("SIXMOON_PRELUDE_UPLOADS", "1"),
    ("SIXMOON_SHOW_NEW_LATER", "1"),
    // Small textures at 4 KiB in the pool. One switch, RTX 2060, Series S:
    // about 10 fps to 13, about 800 MB less on the card (2026-11-28).
    // The device losses that kept this off are where the switch is read.
    // Off on 2026-11-28 (trees flashed in and out in play); on again with the memory set below,
    // where a playtest of 2026-12-01 saw no flashing (and the build without it did).
    ("SIXMOON_POOL_SMALL", "1"),
    ("SIXMOON_TABLED_REREAD", "1"),
    ("SIXMOON_QUEUE_HOST_TEXTURES", "0"),
    // Descriptor heaps' records
    ("SIXMOON_HEAP_SYNC_FIRST", "1"),
    ("SIXMOON_SYNC_IN_PLACE", "1"),
    ("SIXMOON_SPANS_QUICK", "1"),
    ("SIXMOON_SYNC_FINE", "1"),
    ("SIXMOON_HEAP_SYNC_AT_SUBMIT", "1"),
    // Light without the title's ray tracing
    ("SIXMOON_AMBIENT", "0.8"),
    ("SIXMOON_AMBIENT_AIR", "1"),
    // Particles and smoke indoors no brighter than the light around, as in Darner d3c4b78431
    // (on there). Off from 1.3.0 for its cost (25 to 17.3 fps on the fixed bench); on again on
    // 2026-12-05 at the player's word, after his marks: without it the boat shed and a bar were
    // filled with bright smoke ("era partículas", "copia config do Darner").
    ("SIXMOON_AMBIENT_ALPHA", "1"),
    // (SIXMOON_AMBIENT_SPECULAR off: its stand-in reflections took garbage colours, whole
    // vehicles green or purple, 2026-11-28; F1 REFLECTION ESTIMATE turns it on)
    // Rays miss every node while the structure builder is off (no garbage
    // light from unbuilt structures: purple/magenta plants)
    ("SIXMOON_BVH_MISS", "1"),
    // NaN and infinity in written colours become 0 (no black blobs spread
    // by blur and the temporal upscaler)
    ("SIXMOON_NAN_SCRUB", "1"),
    // Pixel programs keep the console's early depth test
    ("SIXMOON_EARLY_DEPTH", "1"),
    // 默认跳过人脸重定位和热浪过程；启用人脸修复的启动器会只保留热浪跳过。
    // Left out: the face-relocation compute and the heat-haze pass
    ("SIXMOON_LEAVE_OUT", "02384a60fda6f2d0,731a39171b568298"),
    // Pipelines the title makes are written down, for `sixmoon warm`
    ("SIXMOON_PIPELINE_BOOK", "1"),
    // F8 marks the log and saves the picture (logs\marks), and older logs are kept in logs\old:
    // a player who meets a bug can show where (`SIXMOON_PLAYTEST`)
    ("SIXMOON_PLAYTEST", "1"),
    // Memory stack (skornuta): texture slots left unused are given back, old command allocators
    // are taken anew, small buffers share card memory (off since .8; on again 2026-11-28)
    ("SIXMOON_SLOT_EVICT", "1"),
    ("SIXMOON_SAMPLED_MARKS", "1"),
    ("SIXMOON_ALLOCATOR_TRIM", "1"),
    ("SIXMOON_BUDGET_PACK", "1"),
    // The memory set AconteseNvidia v1.0.0 (Rafa23xz) turns on, all of these switches already
    // here and off: textures no shader read for a while let go, the copies of title memory's
    // windows on the card's side through the BAR (4 GB) and none on its own, idle texture copies
    // let go past 5 GB, the texture hashing spread over the frames, waits only for texture blocks,
    // texture landings put only the bytes that differ, and 70 % of the card's budget for textures
    // with frame generation (below). Measured with scripts\bench.ps1 on an RTX 5090, the same walk
    // (2026-12-01): 37 GB of RAM in use down to 29.7 and 20.3 GB on the card down to 15.7, the
    // same draws and frame rate (24.4-24.6 fps against 24.7, 27.5 in the middle band). A playtest
    // saw no flicker with it; textures flickered on the build without it, the same evening.
    // (Their submission switches drew a thousand fewer draws a frame and stuttered more, and
    // their thread counts were slower: not taken. Nor SIXMOON_LIBRARY_KEEP_MB=0, disk only.)
    ("SIXMOON_SAMPLED_EVICT", "1"),
    ("SIXMOON_WINDOWS_BAR_MB", "4096"),
    ("SIXMOON_CARD_WINDOWS_MB", "0"),
    ("SIXMOON_UPLOAD_LOW", "0"),
    ("SIXMOON_TEXTURE_TURN_SPREAD", "1"),
    ("SIXMOON_TEXTURE_SOFT_MB", "5120"),
    ("SIXMOON_WAIT_RESIDENT", "textures"),
    ("SIXMOON_TEXBACK_SAME", "1"),
    // The submitting thread's work, measured with scripts\bench.ps1 on an RTX 5090 at the same
    // walk (2026-11-30): blocks guarded with the guards' lock let go (renderer port 6, from
    // VIctory-NVIDIA ca21195), the title's stores beside the guards, the sending on a thread of
    // its own and the refreshes in front of submissions sifted on all threads. Light places
    // 23.6 -> 27.2 fps (33.8 -> 27.8 ms preparing), heavy ones 17.9 -> 19.9 (44.5 -> 37.1 ms);
    // SIXMOON_REFRESH_CHECK=1 found no copy left stale in 3 minutes with them.
    ("SIXMOON_PORT_GUARD", "1"),
    ("SIXMOON_STORE_BESIDE", "1"),
    ("SIXMOON_SUBMIT_SPLIT", "1"),
    ("SIXMOON_FRONT_SIFT", "1"),
    // The submission's one asking of the write watch begun first, and a helper asking every
    // 2 ms so that the submission finds most pages already asked about: from one frozen save
    // and walk (2026-11-30, RTX 5090), 24.0 -> 26.6 fps in the middle band and 23.4 -> 23.9 in
    // the heaviest, 30.1 -> 28.8 ms preparing; the picture unchanged.
    ("SIXMOON_ASK_FIRST", "1"),
    ("SIXMOON_ASK_EARLY", "2"),
    // A window of title memory covers only what was asked for in its 4 MiB cell and grows when
    // more is, instead of the whole cell and a reach past it, which overlapped their neighbours.
    // Portwatch test (Series X, 4K out of 1440 lines, no frame generation; 3 December 2026,
    // RTX 5090, 3 minutes on the street save): windows 5,370 MB -> 3,666 MB, the card's memory
    // 12,890 MB -> 12,252 MB, 22.5 -> 22.8 fps, the 1 % low 14.5 -> 14.3; the picture unchanged.
    ("SIXMOON_WINDOW_GROW", "1"),
];

/// Settings a start keeps from its surroundings; every other
/// `SIXMOON_...` variable is cleared before the settings are put in (a
/// restart from the menu inherits the last run's).
///
/// `SIXMOON_HOME` and `SIXMOON_ADAPTER` are read again after the clearing:
/// the cache and save folders (`Config::load` in `run`), the restart the F1
/// menu or the warm-up starts (which inherits this environment), and the
/// card the host device is made on. Cleared, the caches and saves went to
/// `%LOCALAPPDATA%` with `SIXMOON_HOME` set (#472), and a named card was
/// passed over for the one with the most memory.
const KEPT: &[&str] = &[
    "SIXMOON_HOME",
    "SIXMOON_ADAPTER",
    "SIXMOON_CONFIG",
    "SIXMOON_GAME_DIR",
    "SIXMOON_CACHE_DIR",
    "SIXMOON_DATA_DIR",
    "SIXMOON_STREAMLINE_DIR",
    "SIXMOON_FIDELITYFX_DIR",
    "SIXMOON_LOG",
    "SIXMOON_ALLOW_MODDED",
    "SIXMOON_MENU_PAD",
    "SIXMOON_NATIVE_MOUSE",
    "SIXMOON_MOUSE_SENS",
    "SIXMOON_MOUSE_INVERT_Y",
    "SIXMOON_WHEEL_SENS",
    "SIXMOON_WHEEL_SCROLL_INVERT",
    "SIXMOON_VEHICLE_AUTO_CENTER",
    "SIXMOON_PROMPTS",
];

/// A `SIXMOON_...` variable (in any case, as Windows reads the names) that is not a kept path.
fn stale_switch(name: &str) -> bool {
    name.get(..8).is_some_and(|p| p.eq_ignore_ascii_case("SIXMOON_")) && !KEPT.iter().any(|kept| name.eq_ignore_ascii_case(kept))
}

/// Frame generation is NVIDIA's DLSS Frame Generation (auto is the same; others are no more).
const FG_TYPES: [&str; 2] = ["auto", "dlss"];
/// Not a switch: what `settings` turned off for want of DLSS, for `prepare` to say and take out.
const NO_DLSS_NOTE: &str = "SIXMOON_MENU_NO_DLSS_NOTE";
/// The default mouse and keyboard bindings, written beside the settings on first use.
const MNK_BINDINGS: &str = include_str!("../../../bindings.ini");

// (900p and 720p scenes at 1440p were tried and left out: the title's temporal pass made
// the clothes shimmer and it ran slower, 2026-11-29; `SIXMOON_RENDER_SCENE` still sets one.)
const RESOLUTIONS: [&str; 3] = ["1440", "1080to1440", "4k"];
const DLSS_MODES: [&str; 6] = ["off", "dlaa", "quality", "balanced", "performance", "ultraperformance"];
/// The Series S scene heights the F1 menu offers and the DLSS mode of each: the picture
/// is 1920x1080, the scene that mode's share of it (720: the game's own size, and what
/// it stays at without DLSS: the title's own FidelityFX path from 540 stopped it at the
/// start, 0xc0000094, a division by zero in the title, 2026-11-28).
/// 360 (ultra performance) is also the one size DLSS takes where a driver-side DLSS override
/// at ultra performance answers 640x360 for every mode (an RTX 3060, 2026-11-28).
/// No 1080: with its scene at DLAA's 1920x1080 the Series S title stops during the boot
/// screens (`Mode::on_console`, #707, #710), so DLAA asked on Series S (the DLSS line,
/// `--dlss dlaa`, a 1080 saved before) is 720's quality.
const S_SIZES: [(&str, &str); 4] = [("720", "quality"), ("626", "balanced"), ("540", "performance"), ("360", "ultraperformance")];

#[derive(clap::Args, Clone, Debug)]
pub(crate) struct Play {
    /// The title's executable. Without it: `game_scarlett_master.exe` beside
    /// this program, else in the current folder.
    exe: Option<PathBuf>,
    /// The Series S profile (1280x720 inside: faster, softer).
    #[arg(long)]
    series_s: bool,
    /// 1440: output and scene 2560x1440; 1080to1440: scene 1920x1080
    /// upscaled by the title; 4k: the stock 3840x2160 output.
    #[arg(long, default_value = "1440", value_parser = RESOLUTIONS)]
    res: String,
    /// DLSS in place of the title's upscaling (needs NVIDIA's files); dlaa is
    /// quality on Series S, whose game stops at DLAA's scene size.
    #[arg(long, default_value = "quality", value_parser = DLSS_MODES)]
    dlss: String,
    /// DLSS frame generation on from the start: frames shown for each one
    /// rendered, 2 to 6. Without it, it is off (see `--framegen-ready`).
    #[arg(long, value_parser = clap::value_parser!(u32).range(2..=6))]
    framegen: Option<u32>,
    /// Frame generation made ready but off at the start, so that the F1 menu
    /// switches it while playing. Not by default: ready but off, frames go
    /// through Streamline's swap chain, which held an RTX 5070 Ti's first
    /// playable part at 14 a second (20 without).
    #[arg(long)]
    framegen_ready: bool,
    /// (The default now; still taken.)
    #[arg(long)]
    no_framegen_ready: bool,
    /// Which frame generation: DLSS Frame Generation (auto is the same; still taken).
    #[arg(long, default_value = "auto", value_parser = FG_TYPES)]
    fg_type: String,
    /// Frames a second at most (30: the title's own rate; 1000: no cap).
    #[arg(long, default_value_t = 1000, value_parser = clap::value_parser!(u32).range(1..=1000))]
    fps: u32,
    /// Add or override a switch, as often as needed: `--set SIXMOON_X=1`.
    #[arg(long = "set", value_name = "NAME=VALUE")]
    more: Vec<String>,
    /// Make every shader before the title starts (`sixmoon preload`, as the
    /// F1 menu's "PRELOAD SHADERS" does): a while, maybe long.
    #[arg(long)]
    pub(crate) preload: bool,
    /// With `--preload`: the shaders only, then stop (the launcher's "Preload shaders").
    #[arg(long)]
    pub(crate) preload_only: bool,
}

/// What a preload is, said before it begins.
pub(crate) fn explain_preload() {
    println!();
    println!("Preloading shaders: every shader of the title is translated, then the pipelines the game");
    println!("made in earlier runs are built, and those it needs while loading are stored where it loads");
    println!("them from at the start, so it does not stop to make them while you play.");
    println!("This takes a while, and possibly a long time, depending on your hardware (CPU above all).");
    println!("What is done is kept: stopped (close this window), the next preload goes on from there.");
    println!("A later update of this build, or a new graphics driver, may need a new preload.");
    println!();
}

/// The cache's folders `clear_shaders` deletes: the translated shaders, and the
/// pipelines made of them with what was written down of them (the pipeline
/// book, the library, the warm-up's progress). The translated title (`images`)
/// is left: it is not made of shaders, and making it again takes a while.
const SHADER_FOLDERS: [&str; 2] = ["shaders", "pipelines"];

/// The F1 menu's "CLEAR SHADER CACHE" (`SIXMOON_CLEAR_SHADERS=1` at the start
/// it asks for, #496) and `sixmoon clear-shaders`: deletes what the title's
/// shaders were made into so far, so the next start makes them again (as the
/// game goes, or all at once with a preload). Settings, saves and logs are not
/// in the cache and stay; the graphics driver's own copies are in its shader
/// cache, which Windows' Disk Cleanup (DirectX Shader Cache) clears.
pub(crate) fn clear_shaders() -> Result<()> {
    let cfg = sixmoon_core::Config::load()?;
    println!("Clearing the shader cache in {} ...", cfg.cache_dir.display());
    let freed = clear_shaders_in(&cfg.cache_dir)
        .with_context(|| format!("clearing the shader cache in {} (is the game still running?)", cfg.cache_dir.display()))?;
    println!("Shader cache cleared: {:.0} MB freed. Shaders are made again as you play, or all at once with a preload.", freed as f64 / 1e6);
    Ok(())
}

/// Deletes `SHADER_FOLDERS` in `cache` and returns how many bytes their files
/// held. A folder that is not there is not an error.
fn clear_shaders_in(cache: &Path) -> std::io::Result<u64> {
    fn size(dir: &Path) -> u64 {
        let Ok(entries) = std::fs::read_dir(dir) else { return 0 };
        entries
            .flatten()
            .map(|e| match e.file_type() {
                Ok(t) if t.is_dir() => size(&e.path()),
                Ok(t) if t.is_file() => e.metadata().map_or(0, |m| m.len()),
                _ => 0,
            })
            .sum()
    }
    let mut freed = 0;
    for folder in SHADER_FOLDERS {
        let dir = cache.join(folder);
        if !dir.is_dir() {
            continue;
        }
        let held = size(&dir);
        std::fs::remove_dir_all(&dir)?;
        freed += held;
    }
    Ok(freed)
}

/// When 1.3.0 came out (2026-12-05 08:26 UTC), the last change of the translator before the
/// note below was kept: a translation older than that is one no build since reads.
const TRANSLATOR_SINCE_1_3_0: u64 = 1_796_459_170;

/// The note of the translator this cache last served, beside its folders:
/// `<fingerprint> <unix seconds> <pending|done>`, the seconds the time translations made
/// before it are old.
const TRANSLATOR_NOTE: &str = "translator.txt";

/// Lets go of the translations no build reads any more (1.3.9). A translation's key holds the
/// translator's fingerprint, so a new translator makes every shader again beside the old ones,
/// which were never deleted: 17.9 GB in 531,903 files in srmoon's `cache\shaders`, and players
/// asked why C: filled up while they played (TheRealAce, 6 December 2026). When the
/// fingerprint differs from the one noted, the files of `cache\shaders` older than this start
/// are old; without a note (the first start of 1.3.9), those older than 1.3.0, the last change
/// before. They are deleted on a thread of their own at the lowest priority, so the game does
/// not wait; the note says `done` once all are gone, and a start that ends first goes on with
/// it next time. Only translations go: the pipelines and the translated title stay.
pub(crate) fn prune_old_shaders() {
    let Ok(cfg) = sixmoon_core::Config::load() else { return };
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let note_path = cfg.cache_dir.join(TRANSLATOR_NOTE);
    let note = std::fs::read_to_string(&note_path).unwrap_or_default();
    let Some(before) = old_shaders_before(&note, sixmoon_hle::shader_translator(), now) else { return };
    let dir = cfg.cache_dir.join("shaders");
    let translator = sixmoon_hle::shader_translator();
    let _ = std::fs::create_dir_all(&cfg.cache_dir);
    let _ = std::fs::write(&note_path, format!("{translator} {before} pending\n"));
    let _ = std::thread::Builder::new().name("sixmoon-old-shaders".into()).spawn(move || {
        #[cfg(windows)]
        // SAFETY: this thread's own priority.
        unsafe {
            use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_IDLE};
            SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_IDLE);
        }
        let (files, bytes) = delete_older(&dir, before);
        let _ = std::fs::write(&note_path, format!("{translator} {before} done\n"));
        sixmoon_core::logging::info(&format!(
            "old shader translations let go: {files} files, {:.0} MB (made before {before}, the translator then {translator})",
            bytes as f64 / 1e6
        ));
    });
}

/// From the note and the translator now: the time before which translations are old, or
/// `None` when there is nothing to do (the note names this translator and says `done`).
fn old_shaders_before(note: &str, translator: &str, now: u64) -> Option<u64> {
    let mut parts = note.split_whitespace();
    match (parts.next(), parts.next().and_then(|s| s.parse::<u64>().ok()), parts.next()) {
        (Some(t), Some(_), Some("done")) if t == translator => None,
        (Some(t), Some(before), _) if t == translator => Some(before),
        (Some(_), _, _) => Some(now),
        _ => Some(TRANSLATOR_SINCE_1_3_0),
    }
}

/// Deletes the files under `dir` last written before `before` (unix seconds); how many, and
/// their bytes.
fn delete_older(dir: &Path, before: u64) -> (u64, u64) {
    let (mut files, mut bytes) = (0, 0);
    let Ok(entries) = std::fs::read_dir(dir) else { return (0, 0) };
    for e in entries.flatten() {
        let Ok(kind) = e.file_type() else { continue };
        if kind.is_dir() {
            let (f, b) = delete_older(&e.path(), before);
            files += f;
            bytes += b;
            continue;
        }
        let Ok(meta) = e.metadata() else { continue };
        let written = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(u64::MAX, |d| d.as_secs());
        if written < before && std::fs::remove_file(e.path()).is_ok() {
            files += 1;
            bytes += meta.len();
        }
    }
    (files, bytes)
}

/// Runs `sixmoon preload` over the title's folder with this start's settings
/// (the translations depend on them), then lets the start go on, whatever came of it.
pub(crate) fn preload(exe: &Path) {
    let folder = exe.parent().map(Path::to_path_buf).unwrap_or_default();
    let began = std::time::Instant::now();
    // Said in this window and in the start's log (the preload's own lines are in its window).
    let say = |line: String| {
        println!("{line}");
        sixmoon_core::logging::info(&format!("preload: {line}"));
    };
    say(format!("shaders are prepared before the game starts (the first start of this build, or asked for), from {}", folder.display()));
    // In the window of scripts\preload-window.ps1 (built in), where one can be shown;
    // `SIXMOON_PRELOAD_CONSOLE=1`: in this window, as before.
    if std::env::var_os("SIXMOON_PRELOAD_CONSOLE").is_none_or(|v| v != "1")
        && let Some(code) = preload_in_window(&folder)
    {
        let minutes = began.elapsed().as_secs_f64() / 60.0;
        if code == 0 {
            preloaded_so_warm();
        }
        match code {
            0 => say(format!("Shaders preloaded in {minutes:.1} min. Starting the game.")),
            -1 => say(format!("The preload was stopped after {minutes:.1} min; what it did is kept. Starting the game.")),
            c => say(format!("The preload ended with code {c} after {minutes:.1} min; what it did is kept. Starting the game.")),
        }
        return;
    }
    let done = std::env::current_exe().and_then(|program| {
        std::process::Command::new(program)
            .arg("preload")
            .arg(&folder)
            // Its own lines in this window; the start's log is the title's.
            .env_remove("SIXMOON_LOG_FILE")
            .status()
    });
    let minutes = began.elapsed().as_secs_f64() / 60.0;
    if done.as_ref().is_ok_and(|s| s.success()) {
        preloaded_so_warm();
    }
    match done {
        Ok(s) if s.success() => say(format!("Shaders preloaded in {minutes:.1} min. Starting the game.")),
        Ok(s) => say(format!("The preload stopped ({s}) after {minutes:.1} min; what it did is kept. Starting the game.")),
        Err(e) => say(format!("The preload did not start ({e}). Starting the game.")),
    }
}

/// The title in `folder`, or in one of its folders.
fn in_game_folder(folder: &Path) -> Option<PathBuf> {
    let direct = folder.join(GAME);
    if direct.is_file() {
        return Some(direct);
    }
    std::fs::read_dir(folder).ok()?.flatten().map(|e| e.path().join(GAME)).find(|p| p.is_file())
}

/// Where the title was found the last time it was asked for ([`ask_for_game`]).
fn game_path_file() -> Option<PathBuf> {
    home().ok().map(|h| h.join("game-path.txt"))
}

fn remembered_game() -> Option<PathBuf> {
    let text = std::fs::read_to_string(game_path_file()?).ok()?;
    // (A byte order mark first, as Windows PowerShell's UTF-8 writes one, is not part of the path:
    // the game picked in the launcher was never found again.)
    let text = text.trim_start_matches('\u{feff}').trim();
    (!text.is_empty()).then(|| PathBuf::from(text))
}

/// The title's executable as a start would find it, without asking (the launcher's view).
pub(crate) fn game_quietly() -> Option<PathBuf> {
    let program = std::env::current_exe().ok()?;
    let here = program.parent().map(Path::to_path_buf).unwrap_or_default();
    [here.join(GAME), PathBuf::from(GAME)]
        .into_iter()
        .find(|p| p.is_file())
        .or_else(|| in_game_folder(&here.join("game")))
        .or_else(|| remembered_game().filter(|p| p.is_file()))
}

/// Remembers `exe` as the title for later starts (`game-path.txt`).
pub(crate) fn remember_game(exe: &Path) {
    if let Some(file) = game_path_file() {
        if let Some(dir) = file.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(&file, exe.to_string_lossy().as_bytes());
    }
}

/// `bindings.ini` as it comes with sixmoon.
pub(crate) fn default_bindings() -> &'static str {
    MNK_BINDINGS
}

/// `Documents\sixmoon saves`: the launcher finds Windows' Documents itself.
pub(crate) fn documents_saves() -> Option<PathBuf> {
    None
}

/// What can be downloaded for the game, as JSON for the launcher: each one's id, whether it is
/// here, and whether this PC wants it (DLSS on NVIDIA RTX cards, MFG Unlocker on the RTX 20 and
/// 30, Direct3D 12's newer runtime where Windows' own does not run shader model 6.6), and the F4
/// cheats' lists and data (made from GHST Trainer's source, wanted by no PC).
pub(crate) fn downloads() -> String {
    let program = std::env::current_exe().unwrap_or_default();
    let here = program.parent().map(Path::to_path_buf).unwrap_or_default();
    let card = sixmoon_shader::emit::host::hardware_adapter().map(|(_, name, _)| name).unwrap_or_default();
    let nvidia = card.to_ascii_uppercase().contains("NVIDIA");
    let rtx = card.to_ascii_uppercase().contains("RTX");
    let dlss = streamline_dir(&here).is_some();
    let d3d12 = d3d12_dir().is_ok_and(|d| d.join("D3D12Core.dll").is_file());
    let win10 = windows_build().is_some_and(|b| b < 22000);
    let mfg = mfg_home().is_ok_and(|d| d.join(MFG_DLL).is_file());
    let item = |id: &str, have: bool, wanted: bool, mb: u32| format!("{{\"id\":\"{id}\",\"have\":{have},\"wanted\":{wanted},\"mb\":{mb}}}");
    format!(
        "[{},{},{},{}]",
        item("dlss", dlss, nvidia && rtx, 70),
        item("d3d12", d3d12, win10, 22),
        item("mfg", mfg, older_rtx(&card), 5),
        item("cheats", crate::cheat_data::have(), false, 1)
    )
}

/// Windows' build number (22000 and up: Windows 11), from the registry.
fn windows_build() -> Option<u32> {
    use std::os::windows::process::CommandExt;
    let out = std::process::Command::new("reg")
        .args(["query", r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion", "/v", "CurrentBuildNumber"])
        .creation_flags(0x0800_0000)
        .output()
        .ok()?;
    String::from_utf8_lossy(&out.stdout).split_whitespace().last()?.parse().ok()
}

/// Asks where the title's executable is, in a Windows file dialog in
/// Windows' own language, when it is neither beside this program nor where
/// it was found before; the answer is remembered (`game-path.txt` in the
/// settings' folder). `None`: no answer.
fn ask_for_game() -> Option<PathBuf> {
    const DIALOG: &str = r#"
Add-Type -AssemblyName System.Windows.Forms
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
$l = (Get-UICulture).Name
$t = if ($l -like 'pt*') { @('sixmoon: onde está o jogo?', 'Escolha o game_scarlett_master.exe do seu dump.', 'Jogo') }
     elseif ($l -like 'es*') { @('sixmoon: ¿dónde está el juego?', 'Elige el game_scarlett_master.exe de tu dump.', 'Juego') }
     else { @('sixmoon: where is the game?', 'Pick the game_scarlett_master.exe of your dump.', 'Game') }
[System.Windows.Forms.MessageBox]::Show($t[1], $t[0]) | Out-Null
$d = New-Object System.Windows.Forms.OpenFileDialog
$d.Title = $t[1]
$d.Filter = $t[2] + ' (game_scarlett_master.exe)|game_scarlett_master.exe'
$d.CheckFileExists = $true
if ($d.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) { [Console]::Out.Write($d.FileName) }
"#;
    let out = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-STA", "-ExecutionPolicy", "Bypass", "-Command", DIALOG])
        .output()
        .ok()?;
    let chosen = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    if chosen.is_empty() {
        return None;
    }
    let path = PathBuf::from(&chosen);
    if !path.is_file() {
        return None;
    }
    if let Some(file) = game_path_file() {
        if let Some(dir) = file.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(&file, &chosen);
    }
    Some(path)
}

/// A preload made every pipeline with this program: its warm-up start (a
/// restart 30 s into the game) is not needed, so its mark is written and this
/// start does without it.
fn preloaded_so_warm() {
    if let Some(mark) = std::env::var_os("SIXMOON_WARMUP_MARK").map(PathBuf::from) {
        if let Some(dir) = mark.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(&mark, "warmed by a preload\r\n");
    }
    // SAFETY: before any thread of ours is started (main.rs: right after `prepare`).
    unsafe {
        std::env::remove_var("SIXMOON_WARMUP_RESTART");
        std::env::remove_var("SIXMOON_WARMUP_MARK");
    }
}

/// `scripts\preload-window.ps1`, run by Windows PowerShell for the preload's window.
const PRELOAD_WINDOW: &str = include_str!("../../../scripts/preload-window.ps1");

/// The preload of `folder` in a window of its own (the F1 menu's style, its
/// language): the preload's exit code (-1: stopped from the window), or
/// `None` when no window could be shown.
fn preload_in_window(folder: &Path) -> Option<i32> {
    const NO_WINDOW: i32 = 9999;
    let program = std::env::current_exe().ok()?;
    let script = std::env::temp_dir().join(format!("sixmoon-preload-window-{}.ps1", std::process::id()));
    // (With its byte order mark: Windows PowerShell reads a file without one in the system's code page.)
    let text = if PRELOAD_WINDOW.starts_with('\u{feff}') { PRELOAD_WINDOW.to_owned() } else { format!("\u{feff}{PRELOAD_WINDOW}") };
    std::fs::write(&script, text).ok()?;
    let quote = |p: &Path| p.to_string_lossy().replace('\'', "''");
    let lang = ["SIXMOON_MENU_UI_LANG", "SIXMOON_MENU_LANG"]
        .iter()
        .find_map(|k| std::env::var(k).ok().filter(|v| !v.trim().is_empty()))
        .map(|l| format!(" -Lang '{}'", l.replace('\'', "")))
        .unwrap_or_default();
    let command = format!(
        ". '{}'; $c = Invoke-PreloadWindow -FilePath '{}' -Arguments @('preload', '{}'){lang}; if ($null -eq $c) {{ exit {NO_WINDOW} }} else {{ exit $c }}",
        quote(&script),
        quote(&program),
        quote(folder),
    );
    let status = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &command])
        // The preload's own lines go to its window's log; the start's log is the title's.
        .env_remove("SIXMOON_LOG_FILE")
        .status();
    let _ = std::fs::remove_file(&script);
    match status.ok()?.code()? {
        NO_WINDOW => None,
        code => Some(code),
    }
}

/// `path` without the verbatim prefix `fs::canonicalize` gives it on Windows:
/// `\\?\C:\x` becomes `C:\x`, and a network share's `\\?\UNC\server\share\x`
/// (or a mapped drive's) becomes `\\server\share\x`.
fn without_verbatim_prefix(path: &Path) -> PathBuf {
    let Some(text) = path.to_str() else {
        return path.to_path_buf();
    };
    match text.strip_prefix(r"\\?\UNC\") {
        Some(rest) => PathBuf::from(format!(r"\\{rest}")),
        None => PathBuf::from(text.strip_prefix(r"\\?\").unwrap_or(text)),
    }
}

/// `%LOCALAPPDATA%\sixmoon`, or the folder `SIXMOON_HOME` names.
fn home() -> Result<PathBuf> {
    if let Some(home) = sixmoon_core::config::home_override() {
        return Ok(home);
    }
    let base = std::env::var_os("LOCALAPPDATA").context("no %LOCALAPPDATA% to keep settings and logs in")?;
    Ok(PathBuf::from(base).join("sixmoon"))
}

/// `sixmoon pads`: the pad settings `sixmoon-settings.txt` holds (`SIXMOON_PAD_BUTTONS`,
/// `SIXMOON_GENERIC_PADS`, `SIXMOON_DUALSENSE`) put into the environment, as a start puts them,
/// so it shows what the game will read. One already in the environment is kept.
pub fn pad_settings() {
    let Ok(home) = home() else { return };
    let text = std::fs::read_to_string(home.join("sixmoon-settings.txt")).unwrap_or_default();
    // The last line of a setting wins, as at a start.
    for (k, v) in parse_menu(&text).into_iter().rev() {
        let pads = k.starts_with("SIXMOON_PAD_") || k == "SIXMOON_GENERIC_PADS" || k == "SIXMOON_DUALSENSE";
        if pads && std::env::var_os(&k).is_none() {
            // SAFETY: called before any other thread is started.
            unsafe { std::env::set_var(k, v) };
        }
    }
}

/// Where `sixmoon get-dlss` puts NVIDIA's files.
fn nvidia_home() -> Result<PathBuf> {
    Ok(home()?.join("nvidia-sdk"))
}

fn has_streamline(dir: &Path) -> bool {
    dir.join("sl.interposer.dll").is_file()
}

/// The folder with NVIDIA's files: the one `SIXMOON_STREAMLINE_DIR` names,
/// where `get-dlss` puts them, or beside this program (a repository's
/// `nvidia-sdk`, or the files themselves).
fn streamline_dir(here: &Path) -> Option<PathBuf> {
    let named = std::env::var_os("SIXMOON_STREAMLINE_DIR").filter(|v| !v.is_empty()).map(PathBuf::from);
    let ours = nvidia_home().ok().map(|d| d.join("Streamline").join("bin").join("x64"));
    let beside = [here.join("nvidia-sdk").join("Streamline").join("bin").join("x64"), here.to_path_buf()];
    named.into_iter().chain(ours).chain(beside).find(|d| has_streamline(d))
}

/// The speed settings and memory saving that left the menu (3 December 2026, the player's
/// choice: all of it always on, in every mode; the modes change only the picture). A value a
/// file still has is not passed: the speed switches keep [`SETTINGS`]' values and memory saving
/// follows the PC ([`auto_lean`]). `--set` still sets them, for measuring.
const FIXED: [&str; 15] = [
    "SIXMOON_LEAN",
    "SIXMOON_WC_NO_BACK",
    "SIXMOON_SOFT_VIEWS",
    "SIXMOON_TEXTURE_NO_WAIT",
    "SIXMOON_RELAY",
    "SIXMOON_CARD_STEPS",
    "SIXMOON_INDIRECT_BATCH",
    "SIXMOON_CARD_BUFFERS_MIN_KB",
    "SIXMOON_PORT_CONSTANTS",
    "SIXMOON_PAINTED_EVERY",
    "SIXMOON_THIN",
    "SIXMOON_JOIN_PARTS",
    "SIXMOON_ASYNC_SUBMIT",
    "SIXMOON_NARROW_BARRIERS",
    "SIXMOON_PLACED_FILLS",
];

/// The PC's RAM and its card's memory, in MB (0 where unknown).
fn pc_memory_mb() -> (u64, u64) {
    let vram = sixmoon_shader::emit::host::hardware_adapter().map_or(0, |(_, _, vram)| vram >> 20);
    (total_ram() >> 20, vram)
}

#[cfg(windows)]
fn total_ram() -> u64 {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    // SAFETY: a zeroed MEMORYSTATUSEX with its length set is what the call takes.
    let mut status: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    status.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
    // SAFETY: `status` is valid and sized.
    if unsafe { GlobalMemoryStatusEx(&mut status) } != 0 { status.ullTotalPhys } else { 0 }
}

#[cfg(not(windows))]
fn total_ram() -> u64 {
    0
}

/// How much memory to save on a PC with `ram_mb` of RAM and `vram_mb` on its card: none with
/// 48 GB of RAM or more (Windows shows 48 GB as a little under), else `low` on a card under
/// 10 GB (its memory is the textures'), else `high`: the copies move to the card while it has
/// room, so the game takes of the card what it needs. Unknown RAM: none.
fn auto_lean((ram_mb, vram_mb): (u64, u64)) -> Option<&'static str> {
    if ram_mb == 0 || ram_mb >= 46 * 1024 {
        None
    } else if vram_mb > 0 && vram_mb < 10 * 1024 {
        Some("low")
    } else {
        Some("high")
    }
}

/// The lines `NAME=value` of the menu's file.
fn parse_menu(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|l| l.split_once('='))
        .map(|(k, v)| (k.trim().to_owned(), v.trim().to_owned()))
        .filter(|(k, _)| {
            k.starts_with("SIXMOON_") && k.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
        })
        .collect()
}

/// The settings of a start and whether it is the Series S profile: the
/// options, what the menu saved over them (`menu`), `--set` over both.
/// `streamline`: the folder with NVIDIA's files, if there is one.
fn settings(o: &Play, menu: &[(String, String)], streamline: Option<&Path>) -> (BTreeMap<String, String>, bool) {
    let saved = |k: &str| menu.iter().rev().find(|(n, _)| n == k).map(|(_, v)| v.as_str());
    let series_s = saved("SIXMOON_MENU_CONSOLE").map_or(o.series_s, |c| c == "series-s");
    let res = saved("SIXMOON_MENU_RES").filter(|r| RESOLUTIONS.contains(r)).unwrap_or(&o.res);
    let saved_dlss = saved("SIXMOON_MENU_DLSS").filter(|d| DLSS_MODES.contains(d));
    let mut dlss = saved_dlss.unwrap_or(&o.dlss);
    // Series S picture: the scene's size, which with DLSS on is its mode (the menu keeps the
    // two matched); not saved yet, it is the DLSS mode's. DLAA has none (`S_SIZES`): 720.
    let s_res = saved("SIXMOON_MENU_S_RES")
        .and_then(|r| S_SIZES.iter().find(|(h, _)| *h == r))
        .or_else(|| S_SIZES.iter().find(|(_, m)| *m == dlss))
        .map_or("720", |(h, _)| *h);
    if series_s
        && dlss != "off"
        && let Some((_, mode)) = S_SIZES.iter().find(|(h, _)| *h == s_res)
    {
        dlss = *mode;
    }
    // 0: off; 2 to 6: that many frames shown for each one rendered (1, from an older file: 2).
    let (mut framegen, mut times) = (o.framegen.is_some(), o.framegen.unwrap_or(2));
    if let Some(saved) = saved("SIXMOON_MENU_FRAMEGEN") {
        // (7: DLSS's dynamic mode, as many as the display's rate asks.)
        let n = saved.parse::<u32>().ok().filter(|n| (1..=7).contains(n));
        framegen = n.is_some();
        if let Some(n) = n.filter(|n| *n >= 2) {
            times = n;
        }
    }
    let fps = saved("SIXMOON_MENU_FPS")
        .and_then(|f| f.parse::<u32>().ok())
        .filter(|f| (1..=1000).contains(f))
        .unwrap_or(o.fps);

    let mut s: BTreeMap<String, String> = SETTINGS.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect();
    let mut set = |k: &str, v: &str| drop(s.insert(k.to_owned(), v.to_owned()));
    if !series_s {
        match res {
            "1440" => set("SIXMOON_NATIVE_1440P", "1"),
            "1080to1440" => set("SIXMOON_RENDER_1080P", "1"),
            _ => {}
        }
    }
    let (mut dlss_on, mut framegen_x) = (false, None);
    if dlss != "off"
        && let Some(dir) = streamline
    {
        dlss_on = true;
        set("SIXMOON_DLSS", "1");
        set("SIXMOON_DLSS_MODE", dlss);
        set("SIXMOON_STREAMLINE_DIR", &dir.to_string_lossy());
        if framegen {
            framegen_x = Some(times);
        } else if o.framegen_ready && !o.no_framegen_ready {
            framegen_x = Some(0); // ready, off
        }
        if let Some(x) = framegen_x {
            set("SIXMOON_FRAMEGEN", "1");
            set("SIXMOON_FRAMEGEN_X", &x.to_string());
            // Frame generation takes 1.5 to 2 GB of the card's memory, which the layer
            // otherwise fills with textures: on from the start it is left 30 % of the
            // budget (the memory set above); ready but off, 14 % is held back.
            set("SIXMOON_TEXTURE_ROOM_PERCENT", if framegen { "70" } else { "86" });
            set("SIXMOON_FRAMEGEN_ROOM_RESERVE", "1");
        }
    }
    let mut set = |k: &str, v: &str| drop(s.insert(k.to_owned(), v.to_owned()));
    set("SIXMOON_FRAME_INTERVAL_US", &(1_000_000.0 / f64::from(fps)).round().to_string());
    // (The languages are both the menu's choices and switches: the layer tells the title the
    // console's locale, and the menu shows in its own.)
    // (Nor the old full ray tracing, `SIXMOON_BVH_BUILDER`: no longer in the menu, a saved 1
    // would stay on with nothing to turn it off; the ray tracing is the menu's `SIXMOON_DXR`.)
    // (Nor the speed settings and memory saving the menu no longer has, `FIXED`: a value an
    // older file kept would hold a speed switch off for good.)
    let passed = |k: &str| {
        (!k.starts_with("SIXMOON_MENU_") || k == "SIXMOON_MENU_LANG" || k == "SIXMOON_MENU_UI_LANG")
            && k != "SIXMOON_BVH_BUILDER"
            && !FIXED.contains(&k)
    };
    for (k, v) in menu.iter().filter(|(k, _)| passed(k)) {
        if k == "SIXMOON_TEXTURE_ROOM_PERCENT" {
            s.remove("SIXMOON_FRAMEGEN_ROOM_RESERVE");
        }
        if v.is_empty() {
            s.remove(k);
        } else {
            s.insert(k.clone(), v.clone());
        }
    }
    // Saving memory ("save memory", once the menu's SIXMOON_LEAN): fewer and smaller host
    // copies, spares trimmed, and the copies of windows of title memory in the card's memory
    // where the card maps it for the CPU (measured: 21 GB of RAM in use down to 16-17 GB). Its
    // levels (1 December 2026): `low` keeps the card's memory as without it (8 GB cards), `1`
    // (medium) puts up to 6 GB of windows there, `high` lets the copies and the textures take
    // the card's memory up to a margin (`crate::residency::card_room_high`: a PC short of RAM
    // whose card has room), each window only while the card has that room. Since 3 December
    // 2026 (the player's choice) the layer picks it from what the PC has ([`auto_lean`]), with
    // no menu line. A value the file sets itself is kept.
    // (`--set SIXMOON_LEAN=low|1|high|0` picks a level for measuring; 0 none.)
    let asked = o.more.iter().filter_map(|m| m.split_once('=')).filter(|(k, _)| k.trim() == "SIXMOON_LEAN").map(|(_, v)| v.trim()).next_back();
    let lean = match asked {
        Some(level @ ("low" | "1" | "high")) => Some(level),
        Some(_) => None,
        None => auto_lean(pc_memory_mb()),
    };
    if let Some(level) = lean {
        for (k, v) in [("SIXMOON_ALLOCATOR_TRIM", "1"), ("SIXMOON_WINDOW_KB", "1024"), ("SIXMOON_KEEP_FREED", "0")] {
            s.entry(k.to_owned()).or_insert_with(|| v.to_owned());
        }
        let set_unless_file = |s: &mut std::collections::BTreeMap<String, String>, k: &str, v: &str| {
            if !menu.iter().any(|(m, _)| m == k) {
                s.insert(k.to_owned(), v.to_owned());
            }
        };
        match level {
            // (`low` once took the windows off the card too, SIXMOON_WINDOWS_BAR_MB=0: with an
            // 8 GB card the card then read every window through the bus, 133 ms of the card a
            // frame and 7.3 fps, against 21.4 with the default's 4 GB, which the card's own line
            // holds to what fits: 0.5 GB of windows there, the card's memory the same. Portwatch
            // test, the card's budget held to 7,000 MB, 3 December 2026.)
            "low" => {}
            "high" => {
                set_unless_file(&mut s, "SIXMOON_WINDOWS_BAR_MB", "65536");
                set_unless_file(&mut s, "SIXMOON_CARD_ROOM_HIGH", "1");
                set_unless_file(&mut s, "SIXMOON_TEXTURE_ROOM_PERCENT", "88");
            }
            // (Over the default's 4 GB: more windows on the card's side.)
            _ => set_unless_file(&mut s, "SIXMOON_WINDOWS_BAR_MB", "6144"),
        }
    }
    for (k, v) in o.more.iter().filter_map(|m| m.split_once('=')) {
        if k.trim() == "SIXMOON_TEXTURE_ROOM_PERCENT" {
            s.remove("SIXMOON_FRAMEGEN_ROOM_RESERVE");
        }
        s.insert(k.trim().to_owned(), v.trim().to_owned());
    }
    // For the menu: what it shows as the current choices.
    let mut set = |k: &str, v: &str| drop(s.insert(k.to_owned(), v.to_owned()));
    set("SIXMOON_MENU_CONSOLE", if series_s { "series-s" } else { "series-x" });
    set("SIXMOON_MENU_RES", res);
    set("SIXMOON_MENU_S_RES", if dlss_on { s_res } else { "720" });
    // A failed SDK download disables the runtime for this start. F1 still edits the saved mode.
    set("SIXMOON_MENU_DLSS", if dlss_on { dlss } else { saved_dlss.unwrap_or("off") });
    set("SIXMOON_MENU_FRAMEGEN", &framegen_x.unwrap_or(0).to_string());
    set("SIXMOON_MENU_FPS", &fps.to_string());
    if !dlss_on {
        let mut off = Vec::new();
        if framegen {
            off.push("FRAME GEN OFF: IT NEEDS DLSS ON");
        }
        if series_s && s_res != "720" {
            off.push("SERIES S PICTURE SET BACK TO 1280X720: OTHER SIZES NEED DLSS");
        }
        if !off.is_empty() {
            set(NO_DLSS_NOTE, &off.join("\n"));
        }
    }
    (s, series_s)
}

/// `year-month-day-hour-minute-second` (UTC) of `seconds` since 1970.
fn stamp(seconds: u64) -> String {
    let (days, rest) = (seconds / 86_400, seconds % 86_400);
    // (Howard Hinnant's civil-from-days.)
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (day, month) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}{month:02}{day:02}-{:02}{:02}{:02}", rest / 3600, rest % 3600 / 60, rest % 60)
}

/// A new log file's name under `logs`, the ten newest of ours kept. The
/// process id is part of it: two starts in one second (a test beside a
/// player's own start, 2026-11-26) had the same name, and one of them was
/// left without a log.
/// The log a start that sixmoon made itself carries (`SIXMOON_LOG_FILE`, set by the start
/// before it and inherited): a file of ours in `logs` that is there. A start by the player
/// (a double click, RecompLauncher) has none.
fn carried_log(logs: &Path) -> Option<PathBuf> {
    let log = PathBuf::from(std::env::var_os("SIXMOON_LOG_FILE")?);
    let ours = log.parent().is_some_and(|dir| same_dir(dir, logs))
        && log.file_name().is_some_and(|n| n.to_string_lossy().starts_with(LOG_PREFIX))
        && log.is_file();
    ours.then_some(log)
}

/// Whether two folders are the same, as Windows compares names (case aside).
fn same_dir(a: &Path, b: &Path) -> bool {
    let plain = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf()).to_string_lossy().to_lowercase();
    plain(a) == plain(b)
}

/// A new log's path in `logs`, the older ones but the newest nine let go: deleted, or with
/// `keep` (`SIXMOON_PLAYTEST=1`, a whole game played to find what is wrong) moved into
/// `logs\old`, all of them kept. (RecompLauncher sends the newest `.log` of `logs`.)
fn log_file(logs: &Path, keep: bool) -> Result<PathBuf> {
    std::fs::create_dir_all(logs).with_context(|| format!("creating {}", logs.display()))?;
    let mut old: Vec<PathBuf> = std::fs::read_dir(logs)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        // ("play-": the name before 2026-11-27; it sorts first, so goes first.)
        .filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(LOG_PREFIX) || n.to_string_lossy().starts_with("play-")))
        .collect();
    old.sort();
    for gone in old.iter().rev().skip(9) {
        if keep {
            let dir = logs.join("old");
            let _ = std::fs::create_dir_all(&dir);
            if let Some(name) = gone.file_name() {
                let _ = std::fs::rename(gone, dir.join(name));
            }
        } else {
            let _ = std::fs::remove_file(gone);
        }
    }
    // Kept, but not without end: the newest 60 of `logs\old`, and of those no more than
    // [`OLD_LOGS_BYTES`] past the newest ten (a long game's log is 70-170 MB, and players
    // asked why C: filled up as they played, 6 December 2026).
    if keep {
        let mut kept: Vec<PathBuf> = std::fs::read_dir(logs.join("old")).into_iter().flatten().flatten().map(|e| e.path()).collect();
        kept.sort();
        kept.reverse();
        let sizes: Vec<u64> = kept.iter().map(|p| std::fs::metadata(p).map_or(0, |m| m.len())).collect();
        for i in old_logs_to_delete(&sizes) {
            let _ = std::fs::remove_file(&kept[i]);
        }
    }
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    Ok(logs.join(format!("{LOG_PREFIX}{}-{}.log", stamp(now), std::process::id())))
}

/// How many bytes `logs\old` keeps past its newest ten logs.
const OLD_LOGS_BYTES: u64 = 3 << 30;

/// Of the logs in `logs\old`, newest first with these sizes, which go: past the 60th, and past
/// [`OLD_LOGS_BYTES`] once the newest ten are kept whatever their size.
fn old_logs_to_delete(sizes: &[u64]) -> Vec<usize> {
    let mut total = 0;
    let mut gone = Vec::new();
    for (i, &size) in sizes.iter().enumerate() {
        total += size;
        if i >= 60 || (i >= 10 && total > OLD_LOGS_BYTES) {
            gone.push(i);
        }
    }
    gone
}

/// The start of the built-in launcher's log names (scripts\play-foxhound.ps1's
/// are `sixmoon-nvidia-<date>-<time>.log`, kept apart from these).
const LOG_PREFIX: &str = "sixmoon-nvidia-play-";

/// Runs the fetcher: NVIDIA's files from NVIDIA's GitHub into `to`.
fn fetch(to: &Path) -> Result<()> {
    std::fs::create_dir_all(to).with_context(|| format!("creating {}", to.display()))?;
    let script = to.join("get-nvidia-sdks.ps1");
    std::fs::write(&script, FETCH).with_context(|| format!("writing {}", script.display()))?;
    let status = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(&script)
        .arg("-To")
        .arg(to)
        .status()
        .context("starting Windows PowerShell")?;
    let _ = std::fs::remove_file(&script);
    anyhow::ensure!(
        status.success() && has_streamline(&to.join("Streamline").join("bin").join("x64")),
        "NVIDIA's files did not arrive (see above); the title runs without DLSS and frame generation"
    );
    Ok(())
}

/// `sixmoon get-dlss`.
pub(crate) fn get_dlss() -> Result<()> {
    let to = nvidia_home()?;
    let _ = std::fs::remove_file(to.join("declined"));
    fetch(&to)
}

/// Asks once, at a start without NVIDIA's files, whether to fetch them.
/// `picked`: DLSS was turned on in the F1 menu, which says they are fetched at
/// the next start: they are, without asking, also after an earlier "no"
/// (players who said no and later picked DLSS in F1 saw it turn off again at
/// every start, #514).
fn offer_dlss(picked: bool) {
    let Ok(to) = nvidia_home() else { return };
    if picked {
        println!("DLSS was picked in the F1 menu: fetching NVIDIA's DLSS and frame generation files from");
        println!("github.com/NVIDIA-RTX/Streamline (NVIDIA's own, under NVIDIA's licences; about 70 MB, once).");
        let _ = std::fs::remove_file(to.join("declined"));
        if let Err(e) = fetch(&to) {
            println!("{e:#}");
        }
        return;
    }
    let declined = to.join("declined");
    if declined.exists() || !crate::launcher::interactive() {
        println!("No NVIDIA files: running without DLSS and frame generation (`sixmoon get-dlss` fetches them).");
        return;
    }
    println!("NVIDIA's DLSS and frame generation files are not on this PC yet. They are NVIDIA's own,");
    println!("under NVIDIA's licences, and come from github.com/NVIDIA-RTX/Streamline (about 70 MB, once).");
    print!("Download them now? [Y/n] ");
    let _ = std::io::stdout().flush();
    let mut answer = String::new();
    let _ = std::io::stdin().read_line(&mut answer);
    if answer.trim().to_ascii_lowercase().starts_with('n') {
        let _ = std::fs::create_dir_all(&to);
        let _ = std::fs::write(&declined, "asked once; `sixmoon get-dlss` fetches them\r\n");
        println!("Not downloaded. `sixmoon get-dlss` does it later; the title runs with its own upscaling.");
    } else if let Err(e) = fetch(&to) {
        println!("{e:#}");
    }
}

/// `scripts\get-mfg-unlocker.ps1`, run by Windows PowerShell.
const FETCH_MFG: &str = include_str!("../../../scripts/get-mfg-unlocker.ps1");

/// The mod's DLL, under its own name: loaded by this program (main.rs, [`load_mfg`]), not by
/// Windows in place of one of its own, so nothing is renamed or put beside the game.
const MFG_DLL: &str = "MFGUnlocker.dll";

/// Where `sixmoon get-mfg` puts MFG Unlocker.
fn mfg_home() -> Result<PathBuf> {
    Ok(home()?.join("mfg-unlocker"))
}

/// A GeForce RTX of the 20 or 30 series ("NVIDIA GeForce RTX 3080", "... RTX 2060 SUPER"): DLSS
/// runs, DLSS Frame Generation only with MFG Unlocker. (Its model number is read as the layer
/// reads it, past a mark in the name.) Not the workstation cards: an "RTX 2000 Ada Generation"
/// runs DLSS Frame Generation itself (#312).
fn older_rtx(name: &str) -> bool {
    sixmoon_hle::streamline::rtx_generation(name).is_some_and(|(series, workstation)| !workstation && matches!(series, 20 | 30))
}

/// Runs the fetcher: MFG Unlocker from its author's GitHub release into `to`.
fn fetch_mfg(to: &Path) -> Result<()> {
    std::fs::create_dir_all(to).with_context(|| format!("creating {}", to.display()))?;
    let script = to.join("get-mfg-unlocker.ps1");
    std::fs::write(&script, FETCH_MFG).with_context(|| format!("writing {}", script.display()))?;
    let status = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(&script)
        .arg("-To")
        .arg(to)
        .status()
        .context("starting Windows PowerShell")?;
    let _ = std::fs::remove_file(&script);
    anyhow::ensure!(
        status.success() && to.join(MFG_DLL).is_file(),
        "MFG Unlocker did not arrive (see above); the game runs without it"
    );
    Ok(())
}

/// `sixmoon get-mfg`: fetches it (F1's MFG UNLOCKER turns it on).
pub(crate) fn get_mfg() -> Result<()> {
    let to = mfg_home()?;
    let _ = std::fs::remove_file(to.join("declined"));
    fetch_mfg(&to)?;
    println!("Turn it on in the game: F1, MFG UNLOCKER, ON (or `sixmoon play --set SIXMOON_MFG_UNLOCKER=1`).");
    Ok(())
}

/// Asks once, on an RTX 20 or 30 card, whether to turn MFG Unlocker on. No is the default: it is
/// someone else's mod, NVIDIA does not support what it does, and it was not tested here.
/// `true`: turned on (saved in `menu_file`, as the F1 menu would).
fn offer_mfg(card: &str, menu_file: &Path) -> bool {
    let Ok(to) = mfg_home() else { return false };
    let declined = to.join("declined");
    if declined.exists() || !crate::launcher::interactive() {
        return false;
    }
    println!("This card ({card}) runs DLSS, but NVIDIA's DLSS frame generation only on RTX 40 and later.");
    println!("MFG Unlocker, someone else's mod (github.com/dashdogy/MFG-Unlocker, MIT licence, about 5 MB),");
    println!("unlocks it on RTX 20 and 30 cards. NVIDIA does not support that, and it was not tested with");
    println!("this game. On, it is downloaded now and loaded by sixmoon.exe at every start with DLSS frame");
    println!("generation on or ready; F1, MFG UNLOCKER turns it off again.");
    print!("Turn MFG Unlocker on? [y/N] ");
    let _ = std::io::stdout().flush();
    let mut answer = String::new();
    let _ = std::io::stdin().read_line(&mut answer);
    let _ = std::fs::create_dir_all(&to);
    if !answer.trim().to_ascii_lowercase().starts_with('y') {
        let _ = std::fs::write(&declined, "asked once; F1, MFG UNLOCKER turns it on\r\n");
        println!("Left off. F1, MFG UNLOCKER turns it on later.");
        return false;
    }
    let mut text = std::fs::read_to_string(menu_file).unwrap_or_default();
    if !text.is_empty() && !text.ends_with('\n') {
        text.push_str("\r\n");
    }
    text.push_str("SIXMOON_MFG_UNLOCKER=1\r\n");
    if let Err(e) = std::fs::write(menu_file, text) {
        println!("Could not save the choice ({e}); on for this start only.");
    }
    true
}

/// What FORCE 3X ON RTX 40 turns on in the start's settings: MFG Unlocker, and 3x frame
/// generation where it is on at 2x (off stays off; 4x to 6x stay).
fn force_mfg(s: &mut std::collections::BTreeMap<String, String>) {
    s.insert("SIXMOON_MFG_UNLOCKER".to_owned(), "1".to_owned());
    if s.get("SIXMOON_FRAMEGEN_X").is_some_and(|x| x == "2") {
        s.insert("SIXMOON_FRAMEGEN_X".to_owned(), "3".to_owned());
        s.insert("SIXMOON_MENU_FRAMEGEN".to_owned(), "3".to_owned());
    }
}

/// With MFG Unlocker on: the DLL, fetched first where it is missing (no question: turning it on
/// was the choice). `None`: not there (the reason said).
fn mfg_dll() -> Option<PathBuf> {
    let to = mfg_home().ok()?;
    let dll = to.join(MFG_DLL);
    if !dll.is_file() {
        println!("MFG UNLOCKER is on and not on this PC yet: downloading it.");
        if let Err(e) = fetch_mfg(&to) {
            println!("{e:#}");
            return None;
        }
    }
    Some(dll)
}

/// Whether a start with these settings loads MFG Unlocker: on (F1, MFG UNLOCKER), with DLSS frame
/// generation on or made ready (`SIXMOON_FRAMEGEN=1`), the one thing it unlocks. Without that
/// (off, or no DLSS) it would only be someone else's hooks in the game's
/// DirectX, for nothing: on an RTX 3060 with frame generation off, black and glitching textures
/// went away once it was off (#955).
fn mfg_loaded(s: &BTreeMap<String, String>) -> bool {
    let on = |k: &str| s.get(k).is_some_and(|v| v.trim() == "1");
    on("SIXMOON_MFG_UNLOCKER") && on("SIXMOON_FRAMEGEN")
}

/// Loads MFG Unlocker's DLL into this process, before the layer makes its device or loads
/// Streamline: it wraps NVIDIA's frame generation from there, as it would loaded by Windows in
/// place of `winmm.dll`. It writes its own logs and settings (`RTXMFG-...`) beside the program;
/// Backspace opens its menu.
fn load_mfg_dll(dll: &Path) {
    match sixmoon_hle::streamline::load_mod("MFG Unlocker (F1, MFG UNLOCKER)", dll) {
        Ok(()) => println!("MFG Unlocker loaded ({}). Backspace opens its menu.", dll.display()),
        Err(code) => println!("MFG Unlocker did not load (Windows error {code}): running without it."),
    }
}

/// Loads MFG Unlocker (`SIXMOON_MFG_UNLOCKER_DLL`, set by [`prepare`] with the option on).
pub(crate) fn load_mfg() {
    let Some(dll) = std::env::var_os("SIXMOON_MFG_UNLOCKER_DLL").filter(|v| !v.is_empty()).map(PathBuf::from) else {
        return;
    };
    load_mfg_dll(&dll);
}

/// The same for `sixmoon run` (what `scripts\play-foxhound.ps1` and the Steam program that runs
/// it start): that launcher only puts the F1 menu's `SIXMOON_MFG_UNLOCKER=1` into the
/// environment and never named the DLL — that was `sixmoon play`'s doing — so the mod was on in
/// the settings and never loaded in a game started from the script. Loaded under the condition
/// `sixmoon play` uses (#955, #1089: with `SIXMOON_FRAMEGEN=1`, the one thing it unlocks), and
/// with that off it is left out and not fetched either; the reason is said in this window and in
/// the start's log.
pub(crate) fn load_mfg_from_menu() {
    let on = |k: &str| std::env::var(k).is_ok_and(|v| v.trim() == "1");
    if !on("SIXMOON_MFG_UNLOCKER") {
        return;
    }
    if !on("SIXMOON_FRAMEGEN") {
        println!("MFG Unlocker is on but not loaded: this start has no DLSS frame generation (off),");
        println!("the one thing it unlocks. A start with it on or ready loads it.");
        return;
    }
    if let Some(dll) = mfg_dll() {
        load_mfg_dll(&dll);
    }
}

/// Loads every mod DLL of `%LOCALAPPDATA%\sixmoon\mods`, by name, after MFG Unlocker's own
/// slot: mods that are not it, in their own place, each named in the log. A DLL that does not
/// load says so and costs the run nothing.
pub(crate) fn load_mods() {
    // A mod menu beside this program (as `xinput1_4.dll`, which Windows loads in its place)
    // counts as a mod for achievements too.
    let beside = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("xinput1_4.dll")));
    if beside.is_some_and(|p| p.is_file()) {
        sixmoon_hle::cheats::mod_loaded("xinput1_4 (beside sixmoon.exe)");
    }
    let Some(dir) = home().ok().map(|h| h.join("mods")) else {
        return;
    };
    let Ok(listed) = std::fs::read_dir(&dir) else {
        return;
    };
    let mut dlls: Vec<PathBuf> = listed
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|e| e.eq_ignore_ascii_case("dll")))
        .collect();
    dlls.sort();
    for dll in dlls {
        let name = dll.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        match sixmoon_hle::streamline::load_mod(&format!("mod {name} (sixmoon\\mods)"), &dll) {
            Ok(()) => {
                sixmoon_hle::cheats::mod_loaded(&name);
                println!("Mod {name} loaded ({}).", dll.display())
            }
            Err(code) => println!("Mod {name} did not load (Windows error {code}): running without it."),
        }
    }
}

/// `D3D12` beside this program: where Windows looks for Microsoft's newer
/// Direct3D 12 runtime (main.rs's `D3D12SDKPath`).
fn d3d12_dir() -> Result<PathBuf> {
    let program = std::env::current_exe().context("this program's own path")?;
    Ok(program.parent().map(Path::to_path_buf).unwrap_or_default().join("D3D12"))
}

/// The highest shader model the game's GPU runs, and that GPU's name, asked by
/// a process of our own (`sixmoon shader-model`: a process keeps the first
/// Direct3D 12 runtime it loads, and this one is yet to choose). `None`: no
/// answer.
fn shader_model() -> Option<((u32, u32), Option<String>)> {
    let program = std::env::current_exe().ok()?;
    let out = std::process::Command::new(program)
        .arg("shader-model")
        .env_remove("SIXMOON_LOG_FILE")
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
        .ok()?;
    read_shader_model(&String::from_utf8_lossy(&out.stdout))
}

/// What `sixmoon shader-model` printed: the model (the last line with a dot) and the card it
/// asked (its `card ...` line), so that a refusal names the card it measured (#1035).
fn read_shader_model(text: &str) -> Option<((u32, u32), Option<String>)> {
    let (major, minor) = text.lines().rev().find_map(|l| l.trim().split_once('.'))?;
    let card = text.lines().find_map(|l| l.trim().strip_prefix("card ")).map(str::trim).filter(|c| !c.is_empty());
    Some(((major.parse().ok()?, minor.parse().ok()?), card.map(str::to_owned)))
}

/// Runs the fetcher: Microsoft's D3D12Core.dll from nuget.org into `to`.
fn fetch_d3d12(to: &Path) -> Result<()> {
    std::fs::create_dir_all(to).with_context(|| format!("creating {} (beside sixmoon.exe)", to.display()))?;
    let script = std::env::temp_dir().join(format!("sixmoon-get-d3d12-{}.ps1", std::process::id()));
    std::fs::write(&script, FETCH_D3D12).with_context(|| format!("writing {}", script.display()))?;
    let status = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(&script)
        .arg("-To")
        .arg(to)
        .status()
        .context("starting Windows PowerShell")?;
    let _ = std::fs::remove_file(&script);
    anyhow::ensure!(
        status.success() && to.join("D3D12Core.dll").is_file(),
        "Microsoft's Direct3D 12 runtime did not arrive (see above)"
    );
    Ok(())
}

/// `sixmoon get-d3d12`.
pub(crate) fn get_d3d12() -> Result<()> {
    fetch_d3d12(&d3d12_dir()?)
}

/// Makes sure the GPU runs the translated shaders' model (6.6) before the
/// title starts: where Windows' own Direct3D 12 does not (Windows 10),
/// Microsoft's newer runtime is fetched beside this program, after asking.
/// Below 6.6 every pipeline is refused and the title closes within seconds,
/// so a start that still cannot run it stops here, saying why.
///
/// On Windows 10 the runtime is fetched even where its own reports 6.6 or
/// more (an up-to-date driver says 6.8): Windows 10's own Direct3D 12
/// refuses the root signatures the translated shaders need (descriptor
/// heaps indexed directly), and the title closed a second after its first
/// frame (2026-11-27, Windows 10 21H2 LTSC with an RTX 4060, issue #290;
/// #123 and discussion #186 found the same refusal).
///
/// Under Wine and Proton nothing is checked or fetched: Wine says Windows 10,
/// but its Direct3D 12 is vkd3d-proton, which never loads Microsoft's
/// D3D12Core.dll and takes those root signatures (and the fetcher needs a
/// PowerShell that Proton does not have, so it asked at every start).
fn check_shader_model() -> Result<()> {
    if crate::on_wine() {
        return Ok(());
    }
    let needed = sixmoon_hle::streamline::SHADER_MODEL_NEEDED;
    // None: no device was made at all (Windows 10 22H2 with main.rs's D3D12SDKVersion and no
    // D3D12\ beside sixmoon.exe), so there is no shader model to answer: fetch as below 6.6.
    let asked = shader_model();
    let on = asked.as_ref().and_then(|(_, card)| card.as_deref()).map(|c| format!(" on {c}")).unwrap_or_default();
    let found = asked.map(|(model, _)| model);
    let to = d3d12_dir()?;
    let had = to.join("D3D12Core.dll").is_file();
    let windows_10 = !had && crate::windows_build().is_some_and(|build| build < 22000);
    if found.is_some_and(|found| found >= needed) && !windows_10 {
        return Ok(());
    }
    if !had {
        match found {
            Some(found) if found < needed => {
                println!("This PC's Direct3D 12 runs shader model {}.{}{on}, and the game's translated shaders need 6.6.", found.0, found.1);
                println!("Windows 10's own Direct3D 12 stops at 6.5; Microsoft's newer runtime (the D3D12 Agility SDK)");
                println!("runs 6.6.");
            }
            Some(_) => {
                println!("This is Windows 10: its own Direct3D 12 refuses root signatures the game's translated shaders");
                println!("need, and the game would close at the start. Microsoft's newer runtime (the D3D12 Agility SDK)");
                println!("takes them.");
            }
            None => {
                println!("No Direct3D 12 device could be made with this PC's own runtime, and the game's translated");
                println!("shaders need shader model 6.6. Microsoft's newer runtime (the D3D12 Agility SDK) runs 6.6.");
            }
        }
        println!("It is Microsoft's own, under Microsoft's licence, from nuget.org (about 22 MB, once),");
        println!("and goes into {}.", to.display());
        let yes = if crate::launcher::interactive() {
            print!("Download it now? [Y/n] ");
            let _ = std::io::stdout().flush();
            let mut answer = String::new();
            let _ = std::io::stdin().read_line(&mut answer);
            !answer.trim().to_ascii_lowercase().starts_with('n')
        } else {
            true
        };
        if yes {
            match fetch_d3d12(&to) {
                Ok(()) => {
                    // This process is yet to load Direct3D 12: it asks for the file now there.
                    crate::match_d3d12_core();
                    match shader_model().map(|(model, _)| model) {
                        Some(now) if now >= needed => {
                            println!("Shader model {}.{} with Microsoft's runtime. Starting the game.", now.0, now.1);
                            return Ok(());
                        }
                        Some(now) => {
                            println!("With Microsoft's runtime the GPU{on} still runs shader model {}.{}.", now.0, now.1);
                        }
                        None => println!("With Microsoft's runtime still no Direct3D 12 device could be made."),
                    }
                }
                Err(e) => println!("{e:#}"),
            }
        }
    }
    if found.is_some_and(|found| found >= needed) {
        println!("Starting with Windows 10's own Direct3D 12: the game may close at the start.");
        println!("`sixmoon get-d3d12` fetches Microsoft's newer runtime later.");
        return Ok(());
    }
    // No answer either way: the start goes on, as it always did, and the host's log says why.
    let Some(now) = shader_model().map(|(model, _)| model).or(found) else { return Ok(()) };
    if now >= needed {
        return Ok(());
    }
    anyhow::bail!(
        "this PC's Direct3D 12 runs shader model {}.{}{on}, and the game needs 6.6: every shader would be \
         refused and the game would close at once. {}",
        now.0,
        now.1,
        if to.join("D3D12Core.dll").is_file() {
            runtime_in_place_advice(crate::windows_build())
        } else {
            "`sixmoon get-d3d12` fetches Microsoft's newer runtime into D3D12 beside sixmoon.exe; \
             or use Windows 11"
                .to_owned()
        }
    )
}

/// What to do when Microsoft's runtime is beside sixmoon.exe and the card still runs below 6.6,
/// on Windows `build`. Windows 10 loads that runtime only from version 1909 with its updates
/// (build 18363.1350, or 19041.789 for 2004 and 20H2; Microsoft's "Getting started with the
/// Agility SDK"), so there an older Windows is as likely as the driver: #1035 had the runtime
/// fetched and still 6.5, on a card whose driver runs 6.8.
fn runtime_in_place_advice(build: Option<u32>) -> String {
    match build {
        Some(build) if build < 22000 => format!(
            "Microsoft's newer runtime is in place (D3D12 beside sixmoon.exe), and this Windows 10 \
             (build {build}) did not take it. Windows 10 loads it from version 1909 with its updates \
             (build 18363.1350, or 19041.789 for 2004 and 20H2; 1809 and LTSC 2019 not at all): \
             update Windows (Windows Update), or the graphics driver"
        ),
        _ => "Microsoft's newer runtime is in place (D3D12 beside sixmoon.exe), so it is the graphics \
              driver: update it, or use Windows 11"
            .to_owned(),
    }
}

/// DLLs beside this program under the names of Windows' own that it loads (a
/// mod's proxy: MFG Unlocker as `winmm.dll` unlocks DLSS Frame Generation on
/// RTX 20 and 30 cards), for the log: a report then says what else ran.
fn mod_dlls(here: &Path) -> Vec<String> {
    const NAMES: [&str; 7] = ["winmm.dll", "version.dll", "dxgi.dll", "d3d12.dll", "xinput1_4.dll", "dinput8.dll", "winhttp.dll"];
    NAMES.iter().filter(|n| here.join(n).is_file()).map(|n| (*n).to_owned()).collect()
}

/// RAM and page file together, in GB, that the game needs at least: while it runs
/// foxhound's test PC commits about 48 GB in all (31 GB of RAM, the rest in its page
/// file), and past Windows' limit allocations fail and the title stops ("Failed to
/// allocate ...").
const MEMORY_NEEDED_GB: u64 = 52;

/// The most the page files may grow to, in MB, from `PagingFiles` ("path min max"
/// a file, in MB): `None` where Windows manages a size (it grows as needed:
/// `?:\pagefile.sys`, a path alone, or `0 0`) or an entry cannot be read; 0 with no
/// page file.
fn page_files_most_mb(files: &[String]) -> Option<u64> {
    let mut most = 0;
    for file in files {
        if file.starts_with('?') {
            return None;
        }
        // From the end: a path may hold spaces.
        let mut words = file.split_whitespace().rev();
        let (Some(max), Some(min), Some(_path)) = (words.next(), words.next(), words.next()) else { return None };
        let (Ok(min), Ok(max)) = (min.parse::<u64>(), max.parse::<u64>()) else { return None };
        if min == 0 && max == 0 {
            return None;
        }
        most += max;
    }
    Some(most)
}

/// The warning before a start where Windows can give programs less memory than
/// [`MEMORY_NEEDED_GB`] (`ram` bytes, the page files as [`page_files_most_mb`]
/// reads them); `None` where there is enough or Windows manages the page file's size.
/// (foxhound 0.2.0-pre.4's launcher asks before Play; this one says so and starts,
/// since its restarts open a console of their own where a question would wait.)
fn memory_warning(ram: u64, files: &[String]) -> Option<String> {
    let most_mb = page_files_most_mb(files)?;
    let ram_gb = ram as f64 / (1u64 << 30) as f64;
    let total_gb = ram_gb + most_mb as f64 / 1024.0;
    if total_gb >= MEMORY_NEEDED_GB as f64 {
        return None;
    }
    let file = if most_mb == 0 { "no page file".to_owned() } else { format!("a page file of at most {:.0} GB", most_mb as f64 / 1024.0) };
    let needed_mb = (MEMORY_NEEDED_GB as f64 - ram_gb).ceil() * 1024.0;
    Some(format!(
        "Windows can give programs at most {total_gb:.0} GB of memory on this PC: {ram_gb:.0} GB of RAM and {file}.\n\
         While the game runs it can take about 48 GB; when Windows runs out, the game stops, often with \"Failed to allocate\".\n\
         Fix: Start, type \"View advanced system settings\", then Performance: Settings, Advanced, Virtual memory: Change.\n\
         Tick \"Automatically manage paging file size for all drives\" (or set a maximum of at least {needed_mb:.0} MB),\n\
         then restart Windows."
    ))
}

/// The file that says this sixmoon.exe (its bytes) had its first start, where
/// every shader was made before the game ran: `%LOCALAPPDATA%\sixmoon\warmed\<hash>`.
/// `None`: the exe could not be read.
fn warmup_mark(home: &Path, program: &Path) -> Option<PathBuf> {
    let bytes = std::fs::read(program).ok()?;
    let hash = blake3::hash(&bytes).to_hex();
    Some(home.join("warmed").join(&hash.as_str()[..16]))
}

/// Keep paths as environment values when PowerShell starts the launcher again.
fn set_restart(
    settings: &mut BTreeMap<String, String>,
    program: &Path,
    exe: &Path,
    options: &Play,
) {
    settings.insert(
        "SIXMOON_MENU_PLAY".to_owned(),
        program.to_string_lossy().into_owned(),
    );
    settings.insert(
        "SIXMOON_MENU_EXE".to_owned(),
        exe.to_string_lossy().into_owned(),
    );
    // The title can change the process directory. Relative config paths must still
    // resolve from the directory in which the launcher was started.
    if let Ok(cwd) = std::env::current_dir() {
        settings.insert(
            "SIXMOON_MENU_CWD".to_owned(),
            cwd.to_string_lossy().into_owned(),
        );
    }
    settings.insert("SIXMOON_MENU_ARGS".to_owned(), restart_args(options));
}

/// What a start needs once its settings are in the environment.
pub(crate) struct Ready {
    pub(crate) exe: PathBuf,
    pub(crate) series_s: bool,
    /// The first start of this sixmoon.exe: every shader is made before the
    /// game runs (`preload`), since the driver has none of them yet.
    pub(crate) preload: bool,
}

/// Finds the title, puts the settings into the environment and names the
/// log file (`SIXMOON_LOG_FILE`). Called first thing, before any thread of
/// ours is started and before logging is set up.
pub(crate) fn prepare(o: &Play) -> Result<Ready> {
    let program = std::env::current_exe().context("this program's own path")?;
    let here = program.parent().map(Path::to_path_buf).unwrap_or_default();
    let exe = match &o.exe {
        Some(exe) => exe.clone(),
        None => [here.join(GAME), PathBuf::from(GAME)]
            .into_iter()
            .find(|p| p.is_file())
            // Where RecompLauncher puts the player's dump: a link named `game` beside this program
            // (its `recomplauncher.json`), the title in it or one folder down.
            .or_else(|| in_game_folder(&here.join("game")))
            .or_else(|| remembered_game().filter(|p| p.is_file()))
            .or_else(ask_for_game)
            .with_context(|| {
                format!(
                    "no {GAME} beside this program ({}): put the program into your own dump's folder, \
                     or name the title's executable (`sixmoon play <path to {GAME}>`)",
                    here.display()
                )
            })?,
    };
    anyhow::ensure!(exe.is_file(), "no {}", exe.display());
    let exe =
        std::fs::canonicalize(&exe).map_or(exe, |canonical| without_verbatim_prefix(&canonical));

    check_shader_model()?;
    if let Some((ram, files)) = sixmoon_hle::streamline::ram_and_page_files()
        && let Some(warning) = memory_warning(ram, &files)
    {
        println!("{warning}");
    }

    let home = home()?;
    std::fs::create_dir_all(&home).with_context(|| format!("creating {}", home.display()))?;
    let menu_file = home.join("sixmoon-settings.txt");
    let menu = parse_menu(&std::fs::read_to_string(&menu_file).unwrap_or_default());
    let picked = menu.iter().rev().find(|(k, _)| k == "SIXMOON_MENU_DLSS").map(|(_, v)| v.as_str());
    let (planned, _) = settings(o, &menu, Some(Path::new(".")));
    if planned.contains_key("SIXMOON_DLSS") && streamline_dir(&here).is_none() {
        offer_dlss(picked.is_some_and(|d| DLSS_MODES.contains(&d)));
    }
    let streamline = streamline_dir(&here);
    let (mut s, series_s) = settings(o, &menu, streamline.as_deref());
    let no_dlss_note = s.remove(NO_DLSS_NOTE).unwrap_or_default();
    // Mouse and keyboard (F1, MOUSE AND KEYBOARD; ItsMK1/VIctory-MnK-patches, GPL-3.0): the
    // bindings in `bindings.ini` here, written with the defaults the first time; a
    // SIXMOON_MNK_BINDINGS already set (--set) names another file.
    if s.get("SIXMOON_MNK").is_some_and(|v| v == "1") && !s.contains_key("SIXMOON_MNK_BINDINGS") {
        let file = home.join("bindings.ini");
        if !file.is_file() {
            let _ = std::fs::write(&file, MNK_BINDINGS);
        }
        if file.is_file() {
            println!("mouse/keyboard on: keys and sensitivity in {}", file.display());
            s.insert("SIXMOON_MNK_BINDINGS".to_owned(), file.to_string_lossy().into_owned());
        }
    }
    // MFG Unlocker (F1, MFG UNLOCKER): DLSS frame generation on RTX 20 and 30 cards. Asked once
    // on such a card with DLSS on, where the choice was never made and no mod DLL is beside us.
    let mods = mod_dlls(&here);
    if s.contains_key("SIXMOON_DLSS")
        && !menu.iter().any(|(k, _)| k == "SIXMOON_MFG_UNLOCKER")
        && !s.contains_key("SIXMOON_MFG_UNLOCKER")
        && mods.is_empty()
        && let Some(card) = sixmoon_hle::streamline::adapter_name().filter(|c| older_rtx(c))
        && offer_mfg(&card, &menu_file)
    {
        s.insert("SIXMOON_MFG_UNLOCKER".to_owned(), "1".to_owned());
    }
    // F1's FORCE 3X ON RTX 40 (`SIXMOON_FORCE_MFG_RTX40=1`): MFG Unlocker on, and frame generation
    // at 3x where it was on at 2x. The layer still asks Streamline how many frames the card gives
    // and keeps 2x if the mod did not raise that (`streamline.rs`, "more frames asked").
    let forced = s.get("SIXMOON_FORCE_MFG_RTX40").map(String::as_str)
        .or_else(|| menu.iter().find(|(k, _)| k == "SIXMOON_FORCE_MFG_RTX40").map(|(_, v)| v.as_str()))
        == Some("1");
    if forced {
        force_mfg(&mut s);
    }
    // Fetched once it is on, as turning it on said; loaded only where it unlocks something.
    if s.get("SIXMOON_MFG_UNLOCKER").is_some_and(|v| v == "1")
        && let Some(dll) = mfg_dll()
    {
        if mfg_loaded(&s) {
            s.insert("SIXMOON_MFG_UNLOCKER_DLL".to_owned(), dll.to_string_lossy().into_owned());
        } else {
            println!("MFG Unlocker is on but not loaded: this start has no DLSS frame generation (off),");
            println!("the one thing it unlocks. A start with it on or ready loads it.");
        }
    }
    // The first start of this sixmoon.exe (no mark for its bytes yet): every shader is made
    // before the game runs (main.rs calls `preload`), so the driver has them all before the
    // title's first frame instead of making them while the world loads.
    // `--set SIXMOON_WARMUP_RESTART=<seconds>`: the warm-up restart instead.
    // Only with DLSS Frame Generation ready or on: its swap chain (Streamline's) is what held
    // a first run at 14 fps (#515, #574); without it a first run plays at full speed.
    // The mark is written here, not by the layer: its `warmup` only runs when
    // SIXMOON_WARMUP_RESTART is above zero, so with that off nothing would ever write it and
    // every start would preload again.
    let mut preload = false;
    if !s.contains_key("SIXMOON_WARMUP_RESTART")
        && s.get("SIXMOON_FRAMEGEN").is_some_and(|v| v == "1")
        && let Some(mark) = warmup_mark(&home, &program)
        && !mark.exists()
    {
        if let Some(dir) = mark.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(&mark, "this sixmoon.exe made every shader on its first start\r\n");
        println!("First start of this version of sixmoon.exe: every shader is made before the game starts,");
        println!("once (this takes a while, and a new version's first run otherwise stays at about 14 fps).");
        preload = true;
    }
    // Where the menu saves, and how it starts the title again: with this start's options.
    s.insert("SIXMOON_MENU_FILE".to_owned(), menu_file.to_string_lossy().into_owned());
    // The data folder, for F1's save actions; a save F1 queued goes in now, before the game runs.
    if let Ok(cfg) = sixmoon_core::Config::load() {
        s.insert("SIXMOON_SAVE_DATA".to_owned(), cfg.data_dir.to_string_lossy().into_owned());
        if let Some(done) = sixmoon_hle::apply_pending_import(&cfg.data_dir) {
            println!("{done}");
        }
    }
    set_restart(&mut s, &program, &exe, o);
    // A start sixmoon makes itself (the warm-up's restart, F1's restart and the preload's)
    // carries the log of the start before it: it goes on in that file, so that the newest
    // `.log`, which RecompLauncher sends with a player's report, holds the whole session and
    // not a few lines of its last start.
    let logs = home.join("logs");
    let carried = carried_log(&logs);
    let log = match &carried {
        Some(log) => log.clone(),
        None => log_file(&logs, s.get("SIXMOON_PLAYTEST").is_some_and(|v| v == "1"))?,
    };
    let console = if series_s { "series-s" } else { "series-x" };
    let line: Vec<String> = s.iter().map(|(k, v)| format!("{k}={v}")).collect();
    let mods_line = if mods.is_empty() {
        String::new()
    } else {
        println!("Beside this program, loaded in its place by Windows: {} (a mod, e.g. MFG Unlocker).", mods.join(", "));
        format!("# beside sixmoon.exe (mods, loaded instead of Windows' own): {}\n", mods.join(" "))
    };
    let note_lines: String = no_dlss_note.lines().map(|l| format!("# {l}
")).collect();
    for l in no_dlss_note.lines() {
        println!("{l}");
    }
    let head = format!("# console={console} build=release switches: {}\n{mods_line}{note_lines}", line.join(" "));
    if carried.is_some() {
        use std::io::Write;
        std::fs::OpenOptions::new()
            .append(true)
            .open(&log)
            .and_then(|mut f| write!(f, "\n# ---- sixmoon started again by itself (the same session) ----\n{head}"))
            .with_context(|| format!("writing {}", log.display()))?;
    } else {
        std::fs::write(&log, head).with_context(|| format!("writing {}", log.display()))?;
    }
    println!("Log: {}", log.display());
    println!("sixmoon is running: the game's lines go to that file (this window shows errors only). Close the game's window to quit.");
    s.insert("SIXMOON_LOG_FILE".to_owned(), log.to_string_lossy().into_owned());

    let leftover = leftovers(std::env::vars_os().filter_map(|(k, _)| k.into_string().ok()));
    // SAFETY: the first thing this process does: no other thread of ours runs yet.
    unsafe {
        for k in leftover {
            std::env::remove_var(k);
        }
        for (k, v) in &s {
            std::env::set_var(k, v);
        }
    }
    keep_ram();
    Ok(Ready { exe, series_s, preload })
}

/// `SIXMOON_KEEP_RAM_GB=<n>` (unset: nothing): a hard minimum of `n` GB for
/// this process's working set, so that Windows does not trim the game's
/// memory out to the page file under pressure. On a 32 GB PC the game
/// commits about 28 GB; when the PC ran low, Windows cut its working set
/// from 15 GB to 2 GB at once and the game ran at half speed for minutes
/// while it read its memory back from disk. Other programs are paged out
/// instead. Too large a number for the PC, and Windows refuses it (logged).
fn keep_ram() {
    let Some(gb) = std::env::var("SIXMOON_KEEP_RAM_GB")
        .ok()
        .and_then(|v| v.trim().parse::<usize>().ok())
        .filter(|gb| *gb > 0)
    else {
        return;
    };
    unsafe extern "system" {
        fn GetCurrentProcess() -> isize;
        fn SetProcessWorkingSetSizeEx(process: isize, min: usize, max: usize, flags: u32) -> i32;
        fn GetLastError() -> u32;
    }
    // QUOTA_LIMITS_HARDWS_MIN_ENABLE: the minimum is kept even under
    // pressure; QUOTA_LIMITS_HARDWS_MAX_DISABLE: the maximum is only a hint.
    const FLAGS: u32 = 0x1 | 0x8;
    let min = gb << 30;
    // SAFETY: our own process's pseudo handle and plain sizes.
    let (ok, error) = unsafe {
        let ok = SetProcessWorkingSetSizeEx(GetCurrentProcess(), min, min.saturating_mul(2), FLAGS) != 0;
        (ok, if ok { 0 } else { GetLastError() })
    };
    if ok {
        println!("Memory: at least {gb} GB of the game's memory is kept in RAM (SIXMOON_KEEP_RAM_GB).");
    } else {
        println!("Memory: Windows refused to keep {gb} GB in RAM (error {error}); running without it.");
    }
}

/// A PowerShell word holding `text` as it is.
fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', "''"))
}

/// The arguments the warm-up and the F1 menu's restarts start the title
/// again with (`SIXMOON_MENU_ARGS`, after `& $env:SIXMOON_MENU_PLAY` in PowerShell):
/// this start's own options, so those given on the command line (`--series-s`,
/// `--dlss`, `--framegen`, `--set` ...) are kept. Values saved in the F1 menu
/// still win over them, as at every start. A preload is not asked again.
fn restart_args(o: &Play) -> String {
    let mut args = vec!["play".to_owned(), "$env:SIXMOON_MENU_EXE".to_owned()];
    if o.series_s {
        args.push("--series-s".to_owned());
    }
    args.extend(["--res".to_owned(), quoted(&o.res), "--dlss".to_owned(), quoted(&o.dlss)]);
    if let Some(x) = o.framegen {
        args.extend(["--framegen".to_owned(), x.to_string()]);
    }
    if o.framegen_ready && !o.no_framegen_ready {
        args.push("--framegen-ready".to_owned());
    }
    args.extend(["--fg-type".to_owned(), quoted(&o.fg_type), "--fps".to_owned(), o.fps.to_string()]);
    for more in &o.more {
        args.extend(["--set".to_owned(), quoted(more)]);
    }
    args.join(" ")
}

/// The `SIXMOON_...` variables to clear: every one but the kept paths.
/// Names compare without case, as Windows reads them: a differently cased
/// leftover would survive the clearing and still answer the settings'
/// lookups.
fn leftovers(names: impl Iterator<Item = String>) -> Vec<String> {
    names.filter(|k| stale_switch(k)).collect()
}

/// After a start that went wrong in a window of its own (a double click):
/// the text stays until a key is pressed.
pub(crate) fn hold_window() {
    if crate::launcher::interactive() {
        print!("Press Enter to close this window.");
        let _ = std::io::stdout().flush();
        let _ = std::io::stdin().read_line(&mut String::new());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clearing_the_shader_cache_leaves_the_translated_title() {
        let cache = std::env::temp_dir().join(format!("sixmoon-clear-shaders-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&cache);
        for (file, bytes) in [("shaders/00/a.bin", 3), ("shaders/01/b.bin", 4), ("pipelines/known-pipelines.bin", 5), ("images/title.dll", 7)] {
            let path = cache.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, vec![0u8; bytes]).unwrap();
        }
        assert_eq!(clear_shaders_in(&cache).unwrap(), 12);
        assert!(!cache.join("shaders").exists());
        assert!(!cache.join("pipelines").exists());
        assert!(cache.join("images/title.dll").is_file());
        // Again, with nothing left to clear.
        assert_eq!(clear_shaders_in(&cache).unwrap(), 0);
        let _ = std::fs::remove_dir_all(&cache);
    }

    #[test]
    fn old_translations_go_when_the_translator_changed() {
        // No note: those older than 1.3.0.
        assert_eq!(old_shaders_before("", "aaa", 900), Some(TRANSLATOR_SINCE_1_3_0));
        // Another translator noted: those older than this start.
        assert_eq!(old_shaders_before("bbb 100 done\n", "aaa", 900), Some(900));
        // This one, still going on: the same time as before.
        assert_eq!(old_shaders_before("aaa 100 pending\n", "aaa", 900), Some(100));
        // This one, done: nothing.
        assert_eq!(old_shaders_before("aaa 100 done\n", "aaa", 900), None);
    }

    #[test]
    fn only_files_older_than_the_time_are_deleted() {
        let dir = std::env::temp_dir().join(format!("sixmoon-old-shaders-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("00")).unwrap();
        std::fs::write(dir.join("00/old.bin"), [0u8; 5]).unwrap();
        std::fs::write(dir.join("00/new.bin"), [0u8; 7]).unwrap();
        let old = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_000);
        std::fs::File::options().write(true).open(dir.join("00/old.bin")).unwrap().set_modified(old).unwrap();
        assert_eq!(delete_older(&dir, 2_000), (1, 5));
        assert!(!dir.join("00/old.bin").exists());
        assert!(dir.join("00/new.bin").is_file());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn old_logs_keep_ten_then_three_gigabytes() {
        let gb = 1u64 << 30;
        // Ten big ones stay whatever their size; the eleventh goes past 3 GB.
        assert_eq!(old_logs_to_delete(&[gb; 12]), vec![10, 11]);
        // Small ones: up to 60.
        let small = vec![1_000_000u64; 62];
        assert_eq!(old_logs_to_delete(&small), vec![60, 61]);
        assert!(old_logs_to_delete(&[gb / 10; 5]).is_empty());
    }

    fn options() -> Play {
        Play {
            exe: None,
            series_s: false,
            res: "1440".to_owned(),
            dlss: "quality".to_owned(),
            framegen: None,
            framegen_ready: false,
            no_framegen_ready: false,
            fg_type: "auto".to_owned(),
            fps: 1000,
            more: Vec::new(),
            preload: false,
            preload_only: false,
        }
    }

    /// The clearing takes every `SIXMOON_...` variable however it is
    /// cased, and leaves the kept paths: Windows reads the names without
    /// case, so `sixmoon_framegen` would answer a `SIXMOON_FRAMEGEN`
    /// lookup and survive the settings.
    #[test]
    fn a_differently_cased_sixmoon_leftover_is_cleared_too() {
        let names = [
            "sixmoon_framegen",
            "Sixmoon_Fps",
            "SIXMOON_GAME_DIR",
            "OTHER_SIXMOON",
            "sixmoon_lowercase",
        ];
        let gone = leftovers(names.into_iter().map(String::from));
        assert_eq!(
            gone,
            ["sixmoon_framegen", "Sixmoon_Fps", "sixmoon_lowercase"]
        );
    }

    #[test]
    fn restart_arguments_keep_the_title_path_out_of_powershell_source() {
        let launcher = Path::new(r"C:\Player’s files\sixmoon.exe");
        let title = Path::new(r"D:\Jeux 雪\Player's game.exe");
        let mut settings = BTreeMap::new();
        for (ready, disabled) in [(false, false), (true, false), (true, true)] {
            let o = Play {
                framegen_ready: ready,
                no_framegen_ready: disabled,
                ..options()
            };
            set_restart(&mut settings, launcher, title, &o);
            assert_eq!(Path::new(&settings["SIXMOON_MENU_PLAY"]), launcher);
            assert_eq!(Path::new(&settings["SIXMOON_MENU_EXE"]), title);
            assert_eq!(
                Path::new(&settings["SIXMOON_MENU_CWD"]),
                std::env::current_dir().unwrap()
            );
            let args = &settings["SIXMOON_MENU_ARGS"];
            assert!(args.starts_with("play $env:SIXMOON_MENU_EXE "));
            assert_eq!(
                args.split_whitespace().any(|arg| arg == "--framegen-ready"),
                ready && !disabled
            );
        }
    }

    #[test]
    fn a_restart_keeps_the_options_of_the_command_line() {
        use clap::Parser;
        #[derive(clap::Parser)]
        struct Line {
            #[command(flatten)]
            play: Play,
        }
        let first = [
            "x", "--series-s", "--dlss", "performance", "--framegen", "2", "--fg-type", "dlss", "--set", "SIXMOON_MFG_UNLOCKER=1", "--set",
            "SIXMOON_X=a b's", "--preload",
        ];
        let o = Line::try_parse_from(first).unwrap().play;
        let args = restart_args(&o);
        assert_eq!(
            args,
            r"play $env:SIXMOON_MENU_EXE --series-s --res '1440' --dlss 'performance' --framegen 2 --fg-type 'dlss' --fps 1000 --set 'SIXMOON_MFG_UNLOCKER=1' --set 'SIXMOON_X=a b''s'"
        );
        // Read back as PowerShell reads it: the same options again, and no preload.
        let mut words: Vec<String> = Vec::new();
        let (mut word, mut open, mut chars) = (String::new(), false, args.chars().peekable());
        while let Some(c) = chars.next() {
            match c {
                '\'' if open && chars.peek() == Some(&'\'') => {
                    word.push('\'');
                    chars.next();
                }
                '\'' => open = !open,
                ' ' if !open => words.push(std::mem::take(&mut word)),
                _ => word.push(c),
            }
        }
        words.push(word);
        assert_eq!(words[1], "$env:SIXMOON_MENU_EXE");
        let again = Line::try_parse_from(std::iter::once("x".to_owned()).chain(words.into_iter().skip(2))).unwrap().play;
        assert_eq!(restart_args(&again), args);
        assert!(o.preload && !again.preload);
        let plain = Line::try_parse_from(["x"]).unwrap().play;
        assert_eq!(
            restart_args(&plain),
            r"play $env:SIXMOON_MENU_EXE --res '1440' --dlss 'quality' --fg-type 'auto' --fps 1000"
        );
    }

    #[test]
    fn the_verbatim_prefix_goes_and_a_share_keeps_its_server() {
        let plain = |p: &str| without_verbatim_prefix(Path::new(p));
        assert_eq!(
            plain(r"\\?\C:\Games\Game\game_scarlett_master.exe"),
            Path::new(r"C:\Games\Game\game_scarlett_master.exe")
        );
        // What `canonicalize` gives a title on a network share or mapped drive: still a share.
        assert_eq!(
            plain(r"\\?\UNC\nas\games\Game\game_scarlett_master.exe"),
            Path::new(r"\\nas\games\Game\game_scarlett_master.exe")
        );
        assert_eq!(
            plain(r"D:\dump\game_scarlett_master.exe"),
            Path::new(r"D:\dump\game_scarlett_master.exe")
        );
    }

    #[test]
    fn play_keeps_the_storage_paths_when_resetting_switches() {
        for name in ["SIXMOON_HOME", "SIXMOON_Home", "SIXMOON_CACHE_DIR", "SIXMOON_DATA_DIR"] {
            assert!(!stale_switch(name), "{name}");
        }
        assert!(stale_switch("SIXMOON_PRELOAD"));
        assert!(stale_switch("SIXMOON_LOG_FILE"));
    }

    #[test]
    fn a_plain_start_is_the_launchers() {
        let dir = Path::new(r"C:\nvidia");
        let (s, series_s) = settings(&options(), &[], Some(dir));
        assert!(!series_s);
        for (k, v) in SETTINGS {
            assert_eq!(s.get(*k).map(String::as_str), Some(*v), "{k}");
        }
        let get = |k: &str| s.get(k).map(String::as_str);
        assert_eq!(get("SIXMOON_NATIVE_1440P"), Some("1"));
        assert_eq!((get("SIXMOON_DLSS"), get("SIXMOON_DLSS_MODE")), (Some("1"), Some("quality")));
        assert_eq!(get("SIXMOON_STREAMLINE_DIR"), Some(r"C:\nvidia"));
        // frame generation off and not made ready: no swap chain of Streamline's, no memory held back
        assert!(!s.contains_key("SIXMOON_FRAMEGEN") && !s.contains_key("SIXMOON_FRAMEGEN_X"));
        assert!(!s.contains_key("SIXMOON_FSR_FRAMEGEN") && !s.contains_key("SIXMOON_TEXTURE_ROOM_PERCENT"));
        // ready, off, with a little memory held back for it, when asked
        let mut o = options();
        o.framegen_ready = true;
        let (s, _) = settings(&o, &[], Some(dir));
        let get = |k: &str| s.get(k).map(String::as_str);
        assert_eq!((get("SIXMOON_FRAMEGEN"), get("SIXMOON_FRAMEGEN_X")), (Some("1"), Some("0")));
        assert_eq!(get("SIXMOON_TEXTURE_ROOM_PERCENT"), Some("86"));
        assert_eq!(get("SIXMOON_FRAMEGEN_ROOM_RESERVE"), Some("1"));
        assert_eq!(get("SIXMOON_FRAME_INTERVAL_US"), Some("1000"));
        assert_eq!((get("SIXMOON_MENU_DLSS"), get("SIXMOON_MENU_FRAMEGEN")), (Some("quality"), Some("0")));
        assert_eq!((get("SIXMOON_MENU_CONSOLE"), get("SIXMOON_MENU_FPS")), (Some("series-x"), Some("1000")));
    }

    #[test]
    fn without_nvidias_files_there_is_no_dlss() {
        let (s, _) = settings(&options(), &[], None);
        let get = |k: &str| s.get(k).map(String::as_str);
        assert!(!s.contains_key("SIXMOON_DLSS") && !s.contains_key("SIXMOON_FRAMEGEN"));
        assert_eq!(get("SIXMOON_MENU_DLSS"), Some("off"));
        // nor frame generation, off and not made ready
        assert!(!s.contains_key("SIXMOON_FRAMEGEN_X"));
        assert!(!s.contains_key("SIXMOON_TEXTURE_ROOM_PERCENT"));
        // nor when asked: made ready without DLSS, the title's own FidelityFX check stopped the
        // game (#331, #459)
        let mut o = options();
        o.framegen_ready = true;
        let (s, _) = settings(&o, &[], None);
        assert!(!s.contains_key("SIXMOON_FSR_FRAMEGEN") && !s.contains_key("SIXMOON_FRAMEGEN_X"));
    }

    #[test]
    fn saved_dlss_is_shown_even_when_the_download_failed() {
        let mut o = options();
        o.dlss = "off".into();
        let menu = parse_menu("SIXMOON_MENU_DLSS=quality\r\nSIXMOON_MENU_DLSS=balanced\r\n");
        let (missing, _) = settings(&o, &menu, None);
        assert_eq!(missing["SIXMOON_MENU_DLSS"], "balanced");
        assert!(!missing.contains_key("SIXMOON_DLSS"));
        assert!(!missing.contains_key("SIXMOON_DLSS_MODE"));
        let (installed, _) = settings(&o, &menu, Some(Path::new("sdk")));
        assert_eq!(installed["SIXMOON_DLSS_MODE"], "balanced");
        assert_eq!(installed["SIXMOON_DLSS"], "1");
    }

    #[test]
    fn what_dlss_off_turns_off_is_said() {
        let note = |o: &Play, menu: &str, dir: Option<&Path>| settings(o, &parse_menu(menu), dir).0.remove(NO_DLSS_NOTE);
        let mut o = options();
        assert_eq!(note(&o, "", None), None);
        (o.series_s, o.framegen, o.dlss) = (true, Some(2), "performance".to_owned());
        let said = note(&o, "", None).unwrap();
        assert!(said.contains("FRAME GEN OFF") && said.contains("SERIES S PICTURE"), "{said}");
        assert_eq!(note(&o, "", Some(Path::new("x"))), None);
        // DLSS off chosen, at the game's own 720: only frame generation is lost
        let said = note(&o, "SIXMOON_MENU_DLSS=off\r\nSIXMOON_MENU_S_RES=720\r\n", Some(Path::new("x"))).unwrap();
        assert!(said.contains("FRAME GEN OFF") && !said.contains("SERIES S PICTURE"), "{said}");
    }

    #[test]
    fn dlaa_keeps_dlss_frame_generation() {
        let mut o = options();
        o.dlss = "dlaa".to_owned();
        o.framegen = Some(3);
        let (s, _) = settings(&o, &[], Some(Path::new("x")));
        let get = |k: &str| s.get(k).map(String::as_str);
        assert_eq!(get("SIXMOON_DLSS"), Some("1"));
        assert_eq!(get("SIXMOON_DLSS_MODE"), Some("dlaa"));
        // DLSS frame generation is fine with DLAA
        assert_eq!(get("SIXMOON_FRAMEGEN"), Some("1"));
    }

    #[test]
    fn what_the_menu_saved_goes_over_the_options() {
        let menu = parse_menu(
            "# Saved by the F1 menu\r\nSIXMOON_MENU_FRAMEGEN=6\r\nSIXMOON_MENU_CONSOLE=series-s\r\n\
             SIXMOON_MENU_DLSS=performance\r\nSIXMOON_MENU_FPS=60\r\nSIXMOON_BVH_BUILDER=1\r\n\
             SIXMOON_AMBIENT=0.5\r\nSIXMOON_EARLY_DEPTH=\r\nnot a setting=1\r\n",
        );
        let (s, series_s) = settings(&options(), &menu, Some(Path::new("x")));
        let get = |k: &str| s.get(k).map(String::as_str);
        assert!(series_s);
        // the Series S profile has no picture size of its own
        assert_eq!(get("SIXMOON_NATIVE_1440P"), None);
        assert_eq!((get("SIXMOON_DLSS_MODE"), get("SIXMOON_FRAMEGEN_X")), (Some("performance"), Some("6")));
        assert_eq!(get("SIXMOON_TEXTURE_ROOM_PERCENT"), Some("70"));
        assert_eq!(get("SIXMOON_FRAME_INTERVAL_US"), Some("16667"));
        // a switch with a value is set, an empty one unset; the menu's own choices are not switches
        assert_eq!((get("SIXMOON_AMBIENT"), get("SIXMOON_EARLY_DEPTH")), (Some("0.5"), None));
        // (the old full ray tracing, saved on, no longer in the menu: not passed)
        assert_eq!(get("SIXMOON_BVH_BUILDER"), None);
        assert_eq!(get("SIXMOON_MENU_FRAMEGEN"), Some("6"));
    }

    #[test]
    fn the_series_s_picture_sets_the_scene() {
        let get = |s: &BTreeMap<String, String>, k: &str| s.get(k).cloned();
        let s_menu = |more: &str| parse_menu(&format!("SIXMOON_MENU_CONSOLE=series-s\r\n{more}"));
        // not saved yet: the DLSS mode's size, and the mode as it was
        let (s, _) = settings(&options(), &s_menu("SIXMOON_MENU_DLSS=balanced\r\n"), Some(Path::new("x")));
        assert_eq!(get(&s, "SIXMOON_MENU_S_RES").as_deref(), Some("626"));
        assert_eq!(get(&s, "SIXMOON_DLSS_MODE").as_deref(), Some("balanced"));
        // 540 with DLSS: its performance mode, whatever the DLSS line held
        let (s, _) = settings(&options(), &s_menu("SIXMOON_MENU_DLSS=quality\r\nSIXMOON_MENU_S_RES=540\r\n"), Some(Path::new("x")));
        assert_eq!(get(&s, "SIXMOON_DLSS_MODE").as_deref(), Some("performance"));
        assert_eq!(get(&s, "SIXMOON_MENU_DLSS").as_deref(), Some("performance"));
        assert_eq!(get(&s, "SIXMOON_FSR_PATH"), None);
        // 360 with DLSS: ultra performance
        let (s, _) = settings(&options(), &s_menu("SIXMOON_MENU_DLSS=quality
SIXMOON_MENU_S_RES=360
"), Some(Path::new("x")));
        assert_eq!(get(&s, "SIXMOON_DLSS_MODE").as_deref(), Some("ultraperformance"));
        assert_eq!(get(&s, "SIXMOON_MENU_S_RES").as_deref(), Some("360"));
        // no DLAA on Series S (its game stops at that scene size): 720 at quality, from the
        // DLSS line, a 1080 saved before, or --dlss dlaa
        for more in ["SIXMOON_MENU_DLSS=dlaa\r\n", "SIXMOON_MENU_DLSS=dlaa\r\nSIXMOON_MENU_S_RES=1080\r\n"] {
            let (s, _) = settings(&options(), &s_menu(more), Some(Path::new("x")));
            assert_eq!(get(&s, "SIXMOON_DLSS_MODE").as_deref(), Some("quality"), "{more}");
            assert_eq!((get(&s, "SIXMOON_MENU_S_RES").as_deref(), get(&s, "SIXMOON_MENU_DLSS").as_deref()), (Some("720"), Some("quality")));
        }
        let mut o = options();
        (o.series_s, o.dlss) = (true, "dlaa".to_owned());
        let (s, series_s) = settings(&o, &[], Some(Path::new("x")));
        assert!(series_s);
        assert_eq!(get(&s, "SIXMOON_DLSS_MODE").as_deref(), Some("quality"));
        // Series X keeps it
        let (s, _) = settings(&options(), &parse_menu("SIXMOON_MENU_DLSS=dlaa\r\n"), Some(Path::new("x")));
        assert_eq!(get(&s, "SIXMOON_DLSS_MODE").as_deref(), Some("dlaa"));
        // without DLSS (off, or no NVIDIA files): the game's 720, never the title's FidelityFX path
        for (more, dir) in [("SIXMOON_MENU_DLSS=off\r\nSIXMOON_MENU_S_RES=540\r\n", Some(Path::new("x"))), ("SIXMOON_MENU_S_RES=540\r\n", None)] {
            let (s, _) = settings(&options(), &s_menu(more), dir);
            assert_eq!((get(&s, "SIXMOON_DLSS"), get(&s, "SIXMOON_FSR_PATH"), get(&s, "SIXMOON_DLSS_MODE")), (None, None, None));
            assert_eq!(get(&s, "SIXMOON_MENU_S_RES").as_deref(), Some("720"));
        }
        // 720 without DLSS: the game as it is
        let (s, _) = settings(&options(), &s_menu("SIXMOON_MENU_DLSS=off\r\nSIXMOON_MENU_S_RES=720\r\n"), None);
        assert_eq!((get(&s, "SIXMOON_FSR_PATH"), get(&s, "SIXMOON_DLSS_MODE")), (None, None));
        // Series X: the Series S size changes nothing
        let (s, series_s) = settings(&options(), &parse_menu("SIXMOON_MENU_S_RES=540\r\n"), Some(Path::new("x")));
        assert!(!series_s);
        assert_eq!((get(&s, "SIXMOON_DLSS_MODE").as_deref(), get(&s, "SIXMOON_FSR_PATH")), (Some("quality"), None));
    }

    #[test]
    fn options_and_set_are_applied() {
        let mut o = options();
        (o.res, o.dlss, o.framegen, o.fps) = ("1080to1440".to_owned(), "off".to_owned(), Some(4), 30);
        o.more = vec!["SIXMOON_AMBIENT=0".to_owned(), "SIXMOON_NEW = 2".to_owned()];
        let (s, _) = settings(&o, &[], Some(Path::new("x")));
        let get = |k: &str| s.get(k).map(String::as_str);
        assert_eq!((get("SIXMOON_RENDER_1080P"), get("SIXMOON_NATIVE_1440P")), (Some("1"), None));
        // no DLSS, so no frame generation either
        assert_eq!((get("SIXMOON_DLSS"), get("SIXMOON_FRAMEGEN")), (None, None));
        assert_eq!(get("SIXMOON_FRAME_INTERVAL_US"), Some("33333"));
        assert_eq!((get("SIXMOON_AMBIENT"), get("SIXMOON_NEW")), (Some("0"), Some("2")));
    }

    #[test]
    fn an_explicit_texture_room_limit_is_not_marked_as_a_frame_generation_reserve() {
        let mut o = options();
        o.more = vec!["SIXMOON_TEXTURE_ROOM_PERCENT=92".to_owned()];
        let (s, _) = settings(&o, &[], Some(Path::new(r"C:\nvidia")));
        assert_eq!(s.get("SIXMOON_TEXTURE_ROOM_PERCENT").map(String::as_str), Some("92"));
        assert!(!s.contains_key("SIXMOON_FRAMEGEN_ROOM_RESERVE"));
    }

    /// The cards DLSS Frame Generation runs on.
    #[test]
    fn cards_with_dlss_frame_generation() {
        use sixmoon_hle::streamline::dlss_framegen_card as fg;
        assert!(fg("NVIDIA GeForce RTX 5070") && fg("NVIDIA GeForce RTX 4070 SUPER") && fg("NVIDIA GeForce RTX 5090 Laptop GPU"));
        assert!(!fg("NVIDIA GeForce RTX 3080 Ti") && !fg("NVIDIA GeForce RTX 2060") && !fg("NVIDIA GeForce GTX 1080"));
        assert!(!fg("AMD Radeon RX 7900 XTX") && !fg("Intel(R) Arc(TM) A770 Graphics") && !fg(""));
        // Workstation cards: the name says the generation, not the number (#312).
        assert!(fg("NVIDIA RTX PRO 4000 Blackwell SFF Edition") && fg("NVIDIA RTX PRO 6000 Blackwell Workstation Edition"));
        assert!(fg("NVIDIA RTX 2000 Ada Generation") && fg("NVIDIA RTX 6000 Ada Generation") && fg("NVIDIA RTX 3500 Ada Generation Laptop GPU"));
        assert!(!fg("Quadro RTX 5000") && !fg("NVIDIA Quadro RTX 4000") && !fg("NVIDIA RTX A4500") && !fg("NVIDIA RTX A500 Laptop GPU"));
    }

    #[test]
    fn rtx_generations_from_names() {
        use sixmoon_hle::streamline::rtx_generation as rg;
        assert_eq!(rg("NVIDIA GeForce RTX 3070"), Some((30, false)));
        assert_eq!(rg("NVIDIA GeForce RTX 5090 Laptop GPU"), Some((50, false)));
        assert_eq!(rg("NVIDIA RTX PRO 4000 Blackwell SFF Edition"), Some((50, true)));
        assert_eq!(rg("NVIDIA RTX 2000E Ada Generation"), Some((40, true)));
        assert_eq!(rg("NVIDIA RTX A2000 12GB"), Some((30, true)));
        assert_eq!(rg("Quadro RTX 8000"), Some((20, true)));
        assert_eq!((rg("NVIDIA GeForce GTX 1080"), rg("AMD Radeon RX 7900 XTX"), rg("")), (None, None, None));
    }

    /// With Microsoft's runtime in place and still below 6.6, Windows 10 is told its floor for
    /// that runtime, not only the driver.
    #[test]
    fn the_runtime_in_place_advice_names_windows_10s_floor() {
        // Windows 10: its version is as likely as the driver (#1035).
        let ten = runtime_in_place_advice(Some(17763));
        assert!(ten.contains("build 17763") && ten.contains("1909") && ten.contains("18363.1350"), "{ten}");
        assert!(ten.contains("update Windows") && ten.contains("graphics driver"), "{ten}");
        // Windows 11, or the build unknown: the driver, as before.
        for build in [Some(22631), None] {
            let other = runtime_in_place_advice(build);
            assert!(other.contains("so it is the graphics driver") && !other.contains("1909"), "{other}");
        }
    }

    /// MFG Unlocker is offered only to RTX 20 and 30 cards.
    #[test]
    fn cards_offered_mfg_unlocker() {
        assert!(older_rtx("NVIDIA GeForce RTX 3080 Ti") && older_rtx("NVIDIA GeForce RTX 2060 SUPER") && older_rtx("NVIDIA GeForce RTX 3050 Laptop GPU"));
        assert!(!older_rtx("NVIDIA GeForce RTX 5070") && !older_rtx("NVIDIA GeForce RTX 4090") && !older_rtx("NVIDIA GeForce GTX 1080"));
        assert!(!older_rtx("NVIDIA RTX A2000") && !older_rtx("AMD Radeon RX 7900 XTX") && !older_rtx(""));
        assert!(!older_rtx("NVIDIA RTX 2000 Ada Generation") && !older_rtx("NVIDIA RTX 3500 Ada Generation Laptop GPU"));
        assert!(!older_rtx("NVIDIA RTX PRO 2000 Blackwell") && !older_rtx("Quadro RTX 5000"));
        // A mark in the name (#1028).
        assert!(older_rtx("NVIDIA GeForce RTX\u{2122} 3080") && !older_rtx("NVIDIA GeForce RTX\u{2122} 5080"));
        // Ada workstation cards numbered 2000 and 3000 have DLSS Frame Generation of their own.
        assert!(!older_rtx("NVIDIA RTX 2000 Ada Generation") && !older_rtx("NVIDIA RTX 3000 Ada Generation Laptop GPU"));
    }

    /// `sixmoon shader-model`'s answer is read as the model and the card asked, so that a
    /// refusal names the card it measured (#1035); an answer without a card line still reads.
    #[test]
    fn the_shader_model_answer_names_its_card() {
        let answer = "card NVIDIA GeForce RTX 5070 Ti\r\nruntime C:\\WINDOWS\\SYSTEM32\\D3D12Core.dll\r\n6.8\r\n";
        assert_eq!(read_shader_model(answer), Some(((6, 8), Some("NVIDIA GeForce RTX 5070 Ti".to_owned()))));
        let older = "runtime C:\\Games\\D3D12\\D3D12Core.dll\r\n6.5\r\n";
        assert_eq!(read_shader_model(older), Some(((6, 5), None)));
        // no model: no answer, whatever else was printed
        let none = "card Intel(R) UHD Graphics 630\r\nruntime C:\\WINDOWS\\SYSTEM32\\D3D12Core.dll\r\nnone\r\n";
        assert_eq!(read_shader_model(none), None);
        assert_eq!(read_shader_model(""), None);
    }

    /// MFG Unlocker on is loaded only in a start with DLSS frame generation on or ready, the one
    /// thing it unlocks: not with it off, as in #955's run.
    #[test]
    fn mfg_unlocker_is_loaded_only_with_dlss_frame_generation() {
        let dir = Path::new(r"C:\nvidia");
        let on = parse_menu("SIXMOON_MFG_UNLOCKER=1\r\n");
        let loaded = |o: &Play, menu: &[(String, String)]| mfg_loaded(&settings(o, menu, Some(dir)).0);
        let mut o = options();
        // frame generation off and not made ready, the default
        assert!(!loaded(&o, &on));
        o.framegen = Some(2);
        assert!(loaded(&o, &on));
        // the option off: never asked, or turned off in the menu
        assert!(!loaded(&o, &[]));
        assert!(!loaded(&o, &parse_menu("SIXMOON_MFG_UNLOCKER=1\r\nSIXMOON_MFG_UNLOCKER=\r\n")));
        // ready but off: the F1 menu switches it on while playing, so the mod is there for it
        o.framegen = None;
        o.framegen_ready = true;
        assert!(loaded(&o, &on));
        // without NVIDIA's files there is no DLSS, nor its frame generation
        assert!(!mfg_loaded(&settings(&o, &on, None).0));
    }

    /// Settings read again after `prepare` clears the others survive it.
    #[test]
    fn paths_and_the_named_card_are_kept() {
        for k in ["SIXMOON_HOME", "SIXMOON_ADAPTER", "SIXMOON_CACHE_DIR", "SIXMOON_DATA_DIR"] {
            assert!(KEPT.contains(&k), "{k}");
        }
    }

    #[test]
    fn controller_menu_mode_survives_startup_cleanup() {
        assert!(KEPT.contains(&"SIXMOON_MENU_PAD"));
        assert!(!KEPT.contains(&"SIXMOON_MENU_ARGS"));
    }

    #[test]
    fn stamps_are_dates() {
        assert_eq!(stamp(0), "19700101-000000");
        assert_eq!(stamp(1_795_753_200), "20261127-042000");
        assert_eq!(stamp(951_782_400), "20000229-000000");
    }

    /// The page files' most, as Windows keeps them; a size Windows manages is none.
    #[test]
    fn page_files_as_windows_keeps_them() {
        let files = |f: &[&str]| f.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        assert_eq!(page_files_most_mb(&[]), Some(0), "no page file");
        assert_eq!(page_files_most_mb(&files(&[r"C:\pagefile.sys 16384 32768"])), Some(32768));
        assert_eq!(page_files_most_mb(&files(&[r"C:\pagefile.sys 1024 2048", r"D:\page files\pagefile.sys 4096 8192"])), Some(10240));
        // Managed by Windows: on every drive, for a drive, or "System managed size".
        assert_eq!(page_files_most_mb(&files(&[r"?:\pagefile.sys"])), None);
        assert_eq!(page_files_most_mb(&files(&[r"C:\pagefile.sys"])), None);
        assert_eq!(page_files_most_mb(&files(&[r"C:\pagefile.sys 0 0"])), None);
        assert_eq!(page_files_most_mb(&files(&[r"C:\pagefile.sys 1024 2048", r"D:\pagefile.sys 0 0"])), None);
        // Not read: no warning.
        assert_eq!(page_files_most_mb(&files(&[r"C:\pagefile.sys some 2048"])), None);
    }

    /// The warning before a start: RAM and page file under 52 GB, a size Windows manages never.
    #[test]
    fn memory_warned_under_52_gb() {
        const GB: u64 = 1 << 30;
        let files = |f: &[&str]| f.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        let warning = memory_warning(32 * GB, &files(&[r"C:\pagefile.sys 4096 8192"])).expect("40 GB in all");
        assert!(warning.contains("at most 40 GB") && warning.contains("32 GB of RAM and a page file of at most 8 GB"), "{warning}");
        assert!(warning.contains("at least 20480 MB"), "{warning}");
        assert!(memory_warning(16 * GB, &[]).expect("16 GB in all").contains("no page file"));
        assert_eq!(memory_warning(32 * GB, &files(&[r"C:\pagefile.sys 16384 20480"])), None, "52 GB");
        assert_eq!(memory_warning(64 * GB, &[]), None);
        assert_eq!(memory_warning(16 * GB, &files(&[r"?:\pagefile.sys"])), None);
    }

    /// Memory saving follows the PC, and a speed setting or memory level an older file kept is
    /// not passed (all of it is always on now).
    #[test]
    fn memory_saving_follows_the_pc_and_old_speed_lines_are_ignored() {
        assert_eq!(auto_lean((64 * 1024, 32 * 1024)), None);
        assert_eq!(auto_lean((32 * 1024, 12 * 1024)), Some("high"));
        assert_eq!(auto_lean((10 * 1024, 12 * 1024)), Some("high"));
        assert_eq!(auto_lean((16 * 1024, 8 * 1024)), Some("low"));
        assert_eq!(auto_lean((0, 12 * 1024)), None);
        // `low` keeps the windows the card can hold on the card (7.3 fps without them).
        let mut low = options();
        low.more.push("SIXMOON_LEAN=low".into());
        let (s, _) = settings(&low, &[], None);
        assert_eq!(s.get("SIXMOON_WINDOWS_BAR_MB").map(String::as_str), Some("4096"));
        assert_eq!(s.get("SIXMOON_WINDOW_KB").map(String::as_str), Some("1024"));
        let menu = parse_menu("SIXMOON_THIN=\r\nSIXMOON_LEAN=1\r\nSIXMOON_NARROW_BARRIERS=1\r\nSIXMOON_RELAY=0\r\n");
        let (s, _) = settings(&options(), &menu, None);
        assert_eq!(s.get("SIXMOON_THIN").map(String::as_str), Some("1"));
        assert_eq!(s.get("SIXMOON_RELAY").map(String::as_str), Some("2"));
        assert!(!s.contains_key("SIXMOON_LEAN") && !s.contains_key("SIXMOON_NARROW_BARRIERS"));
    }
}
