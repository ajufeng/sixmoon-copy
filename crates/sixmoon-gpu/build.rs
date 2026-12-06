//! Fingerprints the shader translator, so that cached translations
//! (`src/shader_cache.rs`) last until the translator itself changes and not
//! only until the next build of anything.

use std::path::{Path, PathBuf};

fn files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            files(&path, out);
        } else {
            out.push(path);
        }
    }
}

/// `Cargo.lock` with this workspace's own packages (`sixmoon*`, `xtask`) at version 1.0.0
/// whatever theirs is: a release that only raised the version (1.0.0 to 1.0.1, 2026-11-30)
/// changes no translation, and the players' shader caches stay. (1.0.0 is what they were at
/// when this was written, so the fingerprint of 1.0.0 is the one it had before.)
///
/// The installer (`apps/sixmoon-setup`, 1.2.2) is left out of it altogether: it has no
/// dependencies and translates nothing, and its entry in the lock would otherwise have thrown
/// away every player's shader cache the day it was added.
///
/// So are the dependencies the `sixmoon` program itself took on later for what translates
/// nothing ([`APP_ONLY`]): the cheats' data it builds (1.2.4) would have done the same.
fn same_own_versions(lock: &[u8]) -> Vec<u8> {
    let text = String::from_utf8_lossy(lock);
    let text = without_package(&text, "sixmoon-setup");
    let text = without_dependencies(&text, "sixmoon", APP_ONLY);
    let text = without_dependencies(&text, "sixmoon-core", CORE_ONLY);
    let mut out = String::with_capacity(text.len());
    let mut own = false;
    for line in text.split_inclusive('\n') {
        if let Some(name) = line.strip_prefix("name = \"") {
            own = name.starts_with("sixmoon") || name.starts_with("xtask\"");
        } else if own && line.starts_with("version = \"") {
            own = false;
            out.push_str("version = \"1.0.0\"\n");
            continue;
        }
        out.push_str(line);
    }
    out.into_bytes()
}

/// Dependencies of the `sixmoon` program that no translation depends on: `regex-automata`, for
/// reading the cheats' source (`apps/sixmoon/src/cheat_data.rs`, 1.2.4).
const APP_ONLY: &[&str] = &["regex-automata"];

/// Dependencies `sixmoon-core` took on for what translates nothing: `tracing`, for
/// `logging::error` (1.3.8, a start's failure written in the log). Counted, it changed the
/// fingerprint in 1.3.8 and every player's shaders were translated again; left out, 1.3.9's
/// fingerprint is 1.3.7's again and the caches made before 1.3.8 serve again.
const CORE_ONLY: &[&str] = &["tracing"];

/// `lock` with the lines naming `deps` taken out of the dependencies of the `[[package]]`
/// entry of `name`.
fn without_dependencies(lock: &str, name: &str, deps: &[&str]) -> String {
    let start = format!("[[package]]\nname = \"{name}\"\n");
    let Some(at) = lock.find(&start) else { return lock.to_owned() };
    let end = lock[at..].find("\n\n").map_or(lock.len(), |n| at + n);
    let entry: String = lock[at..end]
        .split_inclusive('\n')
        .filter(|line| !deps.iter().any(|d| line.trim() == format!("\"{d}\",") || line.trim() == format!("\"{d}\"")))
        .collect();
    format!("{}{}{}", &lock[..at], entry, &lock[end..])
}

/// `lock` without the `[[package]]` entry of `name` (and the blank line after it).
fn without_package(lock: &str, name: &str) -> String {
    let start = format!("[[package]]\nname = \"{name}\"\n");
    let Some(at) = lock.find(&start) else { return lock.to_owned() };
    match lock[at..].find("\n\n") {
        Some(n) => format!("{}{}", &lock[..at], &lock[at + n + 2..]),
        // the last entry: the blank line before it goes with it
        None => lock[..at.saturating_sub(1)].to_owned(),
    }
}

fn main() {
    let here = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap_or_default());
    let crates = here.join("..");
    let root = crates.join("..");
    // The translator, what it is built from, and the form entries are kept in.
    let mut all = vec![
        crates.join("sixmoon-shader/Cargo.toml"),
        here.join("src/shader_cache.rs"),
        root.join("Cargo.lock"),
        root.join("rust-toolchain.toml"),
    ];
    let source = crates.join("sixmoon-shader/src");
    println!("cargo:rerun-if-changed={}", source.display());
    files(&source, &mut all);
    all.sort();
    let mut hash = blake3::Hasher::new();
    for path in &all {
        println!("cargo:rerun-if-changed={}", path.display());
        // Names and line endings as they are in every checkout.
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let mut bytes: Vec<u8> = std::fs::read(path).unwrap_or_default().into_iter().filter(|&b| b != 13).collect();
        if name == "Cargo.lock" {
            bytes = same_own_versions(&bytes);
        }
        hash.update(name.as_bytes());
        hash.update(&(bytes.len() as u64).to_le_bytes());
        hash.update(&bytes);
    }
    println!("cargo:rerun-if-changed=build.rs");
    // The build the F3 panel names: `SIXMOON_BUILD_NAME` when set, else the
    // release tag it was built at (v2026.11.28.03), with the commits since
    // when it was built later (v2026.11.28.03-290), else the commit.
    println!("cargo:rerun-if-env-changed=SIXMOON_BUILD_NAME");
    let git = |args: &[&str]| {
        std::process::Command::new("git")
            .args(args)
            .current_dir(&here)
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
            .filter(|s| !s.is_empty())
    };
    for path in ["HEAD", "logs/HEAD", "packed-refs", "refs/tags"] {
        if let Some(p) = git(&["rev-parse", "--path-format=absolute", "--git-path", path]) {
            println!("cargo:rerun-if-changed={p}");
        }
    }
    let build = std::env::var("SIXMOON_BUILD_NAME").ok().filter(|v| !v.trim().is_empty()).unwrap_or_else(|| {
        match git(&["describe", "--tags", "--match", "v20*", "--long", "HEAD"]) {
            // tag-commits-gHASH
            Some(d) => {
                let mut parts = d.rsplitn(3, '-');
                let (_, since, tag) = (parts.next(), parts.next().unwrap_or("0"), parts.next().unwrap_or(&d));
                if since == "0" { tag.to_owned() } else { format!("{tag}-{since}") }
            }
            None => git(&["rev-parse", "--short=8", "HEAD"]).unwrap_or_else(|| "unknown".to_owned()),
        }
    });
    println!("cargo:rustc-env=SIXMOON_BUILD={build}");
    println!("cargo:rustc-env=SIXMOON_TRANSLATOR={}", hash.finalize().to_hex());
}
