//! `sixmoon get-cheat-data`: the F4 cheats' lists (`trainer-lists.txt`) and the trainer engine's
//! data (`trainer-sites.txt`), made on the player's own PC.
//!
//! Both files hold the game's own names, hashes, byte patterns and offsets, so neither may be in
//! this repository (`docs/asset-policy.md`). They are read here from GHST Trainer's public source
//! (github.com/yrndeen/ghst-trainer, GPL-3.0-or-later, like sixmoon), at the one commit they were
//! tested with: each file it reads must have the BLAKE3 recorded below, or nothing is written. The
//! code here holds the shapes of GHST's Rust source and the names of its constants, nothing of the
//! title: every value comes from the downloaded files.
//!
//! What it reads, in GHST's workspace (the menu and sites crates are found by their `-menu` and
//! `-sites` suffix in its `Cargo.toml`):
//! - the menu crate's `catalog.rs` (vehicles, weapons), `classes.rs` (boats and aircraft),
//!   `peds.rs` (the characters, from the NativeDB of ScriptHook VI, CC BY 4.0, as GHST credits);
//! - the sites crate's `engine.rs` and `sites.rs` (the patterns, offsets and layouts);
//! - `crates/ghst-trainer/src/game_actions.rs` and its `viper_port.rs`, `ground.rs`, `risky.rs`
//!   and `risky/wallet.rs` (the vehicle handler's shape, the mission scripts' bytes, money).
//!
//! And one file of the NativeDB of ScriptHook VI (github.com/modpapi/scripthook-vi, CC BY 4.0), also
//! at a fixed commit and checked: its loadout names, for the loadouts that carry a suppressed
//! weapon (GHST has none of them).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail, ensure};
use regex_automata::meta::Regex;

/// GHST Trainer's repository, the release and the commit the files were tested with.
pub(crate) const REPO: &str = "yrndeen/ghst-trainer";
pub(crate) const RELEASE: &str = "v0.4.5";
pub(crate) const COMMIT: &str = "149759fe0557694382bbcc7ab6df3af6253a466b";

/// ScriptHook VI's NativeDB: the repository, the commit tested, its loadouts' table and its BLAKE3.
pub(crate) const NATIVEDB_REPO: &str = "modpapi/scripthook-vi";
pub(crate) const NATIVEDB_COMMIT: &str = "78032d49a1e67941f370962707bb324670f82ca1";
const LOADOUTS: (&str, &str) = ("nativedb/db/1794606036/names/loadouts.tsv", "cb1b1a663179e741e7aab5d9496b03e72482f6b8a537bee6dfc70a56fe8f47b1");

/// The lists' file and the engine's file, in `%SIXMOON_HOME%` (else `%LOCALAPPDATA%\sixmoon`).
pub(crate) const LISTS_FILE: &str = "trainer-lists.txt";
pub(crate) const SITES_FILE: &str = "trainer-sites.txt";

/// What each file is for, where it is in GHST's workspace (`{menu}` and `{sites}` are its two
/// crates' folders), and the BLAKE3 of the copy tested.
const FILES: [(&str, &str, &str); 11] = [
    ("workspace", "Cargo.toml", "3ae30170d1d2cd71f3595cc4f7b435c39dbc7888901c1a0ea1ef3e16f738dbce"),
    ("catalog", "{menu}/src/catalog.rs", "6920e96e662d5603ff9e610a14eff02f929d6a295ed33669a27a66268490c44e"),
    ("classes", "{menu}/src/classes.rs", "c9f3e762bcecbc13fda03e7d2f8d3fc8bb57dcbc2ad703be7aafcc37305e26c5"),
    ("peds", "{menu}/src/peds.rs", "a45f3c6654157bbf1faa2ab805ae16453bdbbf39e18e773fb80a9de3bc527225"),
    ("engine", "{sites}/src/engine.rs", "6f67d591db1ca84dda3b26c258ffcd2a31fa8e4d3f0e91812723b5964467e88d"),
    ("sites", "{sites}/src/sites.rs", "ea44655082a97e5be509bf60ddaae42b4f2872f7220da6b36ffd4f92fd01fd60"),
    ("actions", "crates/ghst-trainer/src/game_actions.rs", "46600da118e6ce7f747861a1b66aaf78ced348eedf14b2016c4318ccaf8fc946"),
    ("port", "crates/ghst-trainer/src/game_actions/viper_port.rs", "2d968801407325ca7dac226a9bd463f2279d2e9e6ce50baa2e79430e27d0b1ba"),
    ("ground", "crates/ghst-trainer/src/game_actions/ground.rs", "45f4bbdea005b7ff59b4ce496c4526332be66224586d7fa3e6ee16ec9bb15160"),
    ("risky", "crates/ghst-trainer/src/game_actions/risky.rs", "1a731906ccc22762ce33341db1aeb7617683a1814fbdbf530ddc96f3f02ff780"),
    ("wallet", "crates/ghst-trainer/src/game_actions/risky/wallet.rs", "265e4de11a1e0813bdb02eb03d72815fc30d3509e476c6280a1dc37c6369ca43"),
];

/// GHST's source files, by what each is for.
pub(crate) struct Source {
    files: BTreeMap<&'static str, String>,
}

impl Source {
    fn get(&self, what: &str) -> &str {
        self.files.get(what).map(String::as_str).unwrap_or("")
    }

    /// Reads them with `read` (a path in GHST's workspace to its text) and the NativeDB's loadouts
    /// with `nativedb`, checking each.
    fn read(mut read: impl FnMut(&str) -> Result<String>, nativedb: impl FnOnce(&str) -> Result<String>) -> Result<Source> {
        let workspace = read("Cargo.toml")?;
        let menu = crate_dir(&workspace, "menu")?;
        let sites = crate_dir(&workspace, "sites")?;
        let mut files = BTreeMap::new();
        for (what, path, blake) in FILES {
            let path = path.replace("{menu}", &menu).replace("{sites}", &sites);
            let text = if what == "workspace" { workspace.clone() } else { read(&path)? };
            let got = blake3::hash(text.as_bytes()).to_hex().to_string();
            ensure!(
                got == blake,
                "{path} is not the copy of GHST Trainer {RELEASE} this sixmoon was tested with (BLAKE3 {got}); nothing written"
            );
            files.insert(what, text.replace("\r\n", "\n"));
        }
        let (path, blake) = LOADOUTS;
        let text = nativedb(path)?;
        let got = blake3::hash(text.as_bytes()).to_hex().to_string();
        ensure!(got == blake, "{path} is not the copy of ScriptHook VI's NativeDB this sixmoon was tested with (BLAKE3 {got}); nothing written");
        files.insert("loadouts", text.replace("\r\n", "\n"));
        Ok(Source { files })
    }
}

/// The folder of GHST's crate whose name ends in `-<suffix>`, from its workspace's dependencies.
fn crate_dir(workspace: &str, suffix: &str) -> Result<String> {
    let found = every(&format!(r#"(?m)^[A-Za-z0-9_]+(?:-[A-Za-z0-9_]+)*-{suffix}\s*=\s*\{{\s*path\s*=\s*"([^"]+)""#), workspace);
    match found.as_slice() {
        [one] => Ok(one[1].to_owned()),
        _ => bail!("GHST's Cargo.toml names no single crate ending in -{suffix}; nothing written"),
    }
}

// ------------------------------------------------------------------------------ fetching ----

/// `https://raw.githubusercontent.com/<repo>/<commit>/<path>`, by curl.exe (in Windows since
/// Windows 10 1803).
fn download(repo: &str, commit: &str, path: &str) -> Result<String> {
    let url = format!("https://raw.githubusercontent.com/{repo}/{commit}/{path}");
    let out = std::process::Command::new("curl.exe")
        .args(["--location", "--fail", "--silent", "--show-error", "--retry", "2", "--max-time", "60"])
        .arg(&url)
        .output()
        .context("starting curl.exe (Windows 10 1803 and later have it)")?;
    ensure!(out.status.success(), "could not get {url}: {}", String::from_utf8_lossy(&out.stderr).trim());
    String::from_utf8(out.stdout).with_context(|| format!("{url} is not text"))
}

/// `%SIXMOON_HOME%`, else `%LOCALAPPDATA%\sixmoon`.
fn home() -> Result<PathBuf> {
    if let Some(home) = sixmoon_core::config::home_override() {
        return Ok(home);
    }
    let base = std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty()).context("no %LOCALAPPDATA%")?;
    Ok(PathBuf::from(base).join("sixmoon"))
}

/// Whether this PC has both files.
pub(crate) fn have() -> bool {
    home().is_ok_and(|h| h.join(LISTS_FILE).is_file() && h.join(SITES_FILE).is_file())
}

/// `sixmoon get-cheat-data [--from <GHST's folder>] [--loadouts <file>] [--to <folder>]`.
pub(crate) fn get(from: Option<&Path>, loadouts: Option<&Path>, to: Option<&Path>) -> Result<()> {
    let nativedb = |p: &str| match loadouts {
        Some(file) => std::fs::read_to_string(file).with_context(|| format!("reading {}", file.display())),
        None => {
            println!("ScriptHook VI's NativeDB (github.com/{NATIVEDB_REPO}, CC BY 4.0):\n  {p}");
            download(NATIVEDB_REPO, NATIVEDB_COMMIT, p)
        }
    };
    let source = match from {
        Some(dir) => {
            println!("GHST Trainer's source from {}", dir.display());
            Source::read(|p| std::fs::read_to_string(dir.join(p)).with_context(|| format!("reading {}", dir.join(p).display())), nativedb)?
        }
        None => {
            println!("GHST Trainer {RELEASE}'s source (github.com/{REPO}, GPL-3.0-or-later), about 0.5 MB:");
            Source::read(
                |p| {
                    println!("  {p}");
                    download(REPO, COMMIT, p)
                },
                nativedb,
            )?
        }
    };
    let lists = make_lists(&source)?;
    let sites = make_sites(&source)?;
    let to = match to {
        Some(to) => to.to_path_buf(),
        None => home()?,
    };
    std::fs::create_dir_all(&to).with_context(|| format!("creating {}", to.display()))?;
    put(&to.join(LISTS_FILE), &lists.text)?;
    put(&to.join(SITES_FILE), &sites.text)?;
    println!(
        "{} vehicles, {} weapons, {} suppressed-weapon loadouts, {} characters and the cheats' {} values, in {}",
        lists.vehicles,
        lists.weapons,
        lists.loadouts,
        lists.characters,
        sites.values,
        to.display()
    );
    Ok(())
}

/// Writes `text` to `path` whole: through a `.part` file, keeping a different one before as `.old`.
fn put(path: &Path, text: &str) -> Result<()> {
    if let Ok(before) = std::fs::read(path) {
        if before == text.as_bytes() {
            return Ok(());
        }
        let _ = std::fs::write(path.with_extension("txt.old"), before);
    }
    let part = path.with_extension("txt.part");
    std::fs::write(&part, text).with_context(|| format!("writing {}", part.display()))?;
    std::fs::rename(&part, path).with_context(|| format!("writing {}", path.display()))
}

// ------------------------------------------------------------------------------- reading ----

/// `pattern`, read without Unicode (`\w`, `\d`, `\s` and `\b` are ASCII's): what it reads is
/// Rust source, and the program carries no Unicode tables for it (they made `sixmoon.exe` half a
/// megabyte bigger in its zip). Every match begins and ends beside an ASCII character, so it is a
/// slice of the text as it is.
fn regex(pattern: &str) -> Regex {
    Regex::builder()
        .syntax(regex_automata::util::syntax::Config::new().unicode(false).utf8(false))
        .build(pattern)
        .unwrap_or_else(|e| panic!("{pattern}: {e}"))
}

/// Every match of `pattern` in `text`, each as its groups (0 the whole match; one that took no
/// part is empty).
fn every<'h>(pattern: &str, text: &'h str) -> Vec<Vec<&'h str>> {
    let re = regex(pattern);
    re.captures_iter(text)
        .map(|c| (0..c.group_len()).map(|i| c.get_group(i).map_or("", |s| &text[s.range()])).collect())
        .collect()
}

/// The first match of `pattern` in `text`, or an error naming `what`.
fn one<'h>(pattern: &str, text: &'h str, what: &str) -> Result<Vec<&'h str>> {
    match every(pattern, text).into_iter().next() {
        Some(m) => Ok(m),
        None => bail!("{what} was not found in GHST's source; nothing written"),
    }
}

/// `text` with every match of `pattern` taken out.
fn without(pattern: &str, text: &str) -> String {
    let re = regex(pattern);
    let (mut out, mut at) = (String::new(), 0);
    for m in re.find_iter(text) {
        out.push_str(&text[at..m.start()]);
        at = m.end();
    }
    out.push_str(&text[at..]);
    out
}

/// A Rust number literal's value.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Num {
    Int(i128),
    Float(f64),
}

impl Num {
    fn int(self) -> Result<i128> {
        match self {
            Num::Int(v) => Ok(v),
            Num::Float(f) => bail!("{f} is not a whole number in GHST's source; nothing written"),
        }
    }
}

/// `0x1A_2B`, `12u32`, `-3`, `32.0f32`.
fn num(text: &str) -> Result<Num> {
    let mut t = text.trim().replace('_', "");
    for suffix in ["usize", "u8", "u16", "u32", "u64", "i32", "i64", "f32"] {
        if let Some(rest) = t.strip_suffix(suffix) {
            t = rest.to_owned();
            break;
        }
    }
    let bad = || anyhow::anyhow!("{text:?} is not a number in GHST's source; nothing written");
    if t.contains('.') {
        return t.parse().map(Num::Float).map_err(|_| bad());
    }
    let (negative, digits) = match t.strip_prefix('-') {
        Some(d) => (true, d),
        None => (false, t.as_str()),
    };
    let value = if let Some(h) = digits.strip_prefix("0x").or_else(|| digits.strip_prefix("0X")) {
        i128::from_str_radix(h, 16)
    } else if let Some(b) = digits.strip_prefix("0b") {
        i128::from_str_radix(b, 2)
    } else if let Some(o) = digits.strip_prefix("0o") {
        i128::from_str_radix(o, 8)
    } else {
        digits.parse()
    }
    .map_err(|_| bad())?;
    Ok(Num::Int(if negative { -value } else { value }))
}

/// A hexadecimal number written `0x...` (or bare).
fn hex(text: &str) -> Result<i128> {
    let t = text.trim().replace('_', "");
    i128::from_str_radix(t.trim_start_matches("0x"), 16).with_context(|| format!("{text:?} is not hexadecimal in GHST's source"))
}

/// A decimal number.
fn dec(text: &str) -> Result<i128> {
    text.trim().parse().with_context(|| format!("{text:?} is not a number in GHST's source"))
}

/// The value of `const NAME: type = value;` in `text`.
fn constant(name: &str, text: &str) -> Result<Num> {
    num(one(&format!(r"\bconst\s+{name}\s*:\s*[^=]+=\s*([^;]+);"), text, name)?[1])
}

fn constant_in(name: &str, text: &str, module: &str) -> Result<Num> {
    num(one(&format!(r"\bconst\s+{name}\s*:\s*[^=]+=\s*([^;]+);"), text, &format!("{module}::{name}"))?[1])
}

/// The body of `pub mod name { ... }`.
fn module<'h>(name: &str, text: &'h str) -> Result<&'h str> {
    Ok(one(&format!(r"(?s)pub mod {name}\s*\{{(.*?)\n\}}"), text, &format!("mod {name}"))?[1])
}

/// Every `0xNN` byte in `text`.
fn bytes(text: &str) -> Result<Vec<u8>> {
    every(r"0x([0-9A-Fa-f]{2})\b", text).iter().map(|m| Ok(hex(m[1])? as u8)).collect()
}

fn hexbytes(bs: &[u8]) -> String {
    bs.iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(" ")
}

/// A Rust string's text as written, its `\` line continuations joined.
fn rust_str(s: &str) -> String {
    without(r"\\\n\s*", s)
}

/// A Rust string literal's text: `\"` and `\\` read.
fn unescape(s: &str) -> String {
    let (mut out, mut chars) = (String::new(), s.chars());
    while let Some(c) = chars.next() {
        match (c, chars.clone().next()) {
            ('\\', Some(n @ ('"' | '\\'))) => {
                out.push(n);
                chars.next();
            }
            _ => out.push(c),
        }
    }
    out
}

/// The words of `pub const NAME: [&str; n] = [...]`.
fn word_list(name: &str, text: &str) -> Result<Vec<String>> {
    let body = one(&format!(r#"(?s)pub const {name}:\s*\[&str;\s*\d+\]\s*=\s*\[(.*?)\];"#), text, name)?[1];
    let words: Vec<String> = every(r#""([^"]+)""#, body).iter().map(|m| m[1].to_ascii_lowercase()).collect();
    ensure!(!words.is_empty(), "{name} is empty in GHST's source; nothing written");
    Ok(words)
}

// --------------------------------------------------------------------------------- lists ----

/// `trainer-lists.txt` and what it holds.
pub(crate) struct Lists {
    pub text: String,
    pub vehicles: usize,
    pub weapons: usize,
    pub loadouts: usize,
    pub characters: usize,
}

/// A character of GHST's list (its own name for it is not used: see [`shown`]).
struct Ped {
    model: String,
    hash: u64,
}

fn peds(peds_rs: &str) -> Result<Vec<Ped>> {
    let peds = every(r#"PedModel\s*\{\s*name:\s*"((?:[^"\\]|\\.)*)",\s*model:\s*"([^"]*)",\s*hash:\s*(0x[0-9A-Fa-f_]+)\s*\}"#, peds_rs)
        .iter()
        .map(|m| Ok(Ped { model: m[2].to_owned(), hash: hex(m[3])? as u64 }))
        .collect::<Result<Vec<_>>>()?;
    ensure!(!peds.is_empty(), "the characters were not found in GHST's source; nothing written");
    Ok(peds)
}

/// GHST's pinned characters (`PINNED`, by name and the constant holding the hash), in its order.
fn pinned(peds_rs: &str) -> Result<Vec<(String, u64)>> {
    let body = one(r"(?s)pub const PINNED:[^=]*=\s*\[(.*?)\];", peds_rs, "PINNED")?[1];
    every(r#"\(\s*"((?:[^"\\]|\\.)*)",\s*(\w+)\s*\)"#, body)
        .iter()
        .map(|m| {
            let hash = hex(one(&format!(r"\bconst\s+{}\s*:\s*u64\s*=\s*(0x[0-9A-Fa-f_]+)\s*;", m[2]), peds_rs, m[2])?[1])? as u64;
            Ok((unescape(m[1]), hash))
        })
        .collect()
}

/// A character's name in the list: the story's own (`player_`, `cs_`, `ig_`) by the words of their
/// model, every other by the model itself.
fn shown(model: &str) -> String {
    let mut parts = model.split('_');
    let kind = parts.next().unwrap_or("");
    let rest: Vec<String> = parts
        .filter(|p| !p.chars().all(|c| c.is_ascii_digit()))
        .map(|p| {
            let mut c = p.chars();
            c.next().map(|f| f.to_uppercase().chain(c.flat_map(char::to_lowercase)).collect()).unwrap_or_default()
        })
        .collect();
    let name = if rest.is_empty() { model.to_owned() } else { rest.join(" ") };
    if matches!(kind, "cs" | "ig" | "player") { format!("{name} ({model})") } else { model.to_owned() }
}

pub(crate) fn make_lists(s: &Source) -> Result<Lists> {
    let catalog = s.get("catalog");
    let boats: BTreeSet<String> = word_list("BOATS", s.get("classes"))?.into_iter().collect();
    let air: BTreeSet<String> = word_list("AIRCRAFT", s.get("classes"))?.into_iter().collect();
    let mut lines = vec![
        "# sixmoon: the F4 cheats' lists (vehicles, weapons, characters), kept on this PC only.".to_owned(),
        format!("# Made by `sixmoon get-cheat-data` from GHST Trainer {RELEASE} (github.com/{REPO}, GPL-3.0-or-later)."),
    ];
    let mut seen = BTreeSet::new();
    let (mut vehicles, mut weapons, mut characters) = (0, 0, 0);
    for m in every(r#"\("((?:[^"\\]|\\.)*)", "([a-z0-9_]+)"\)"#, catalog) {
        if !seen.insert(m[2]) {
            continue;
        }
        let kind = if boats.contains(m[2]) {
            "boat"
        } else if air.contains(m[2]) {
            "air"
        } else {
            "car"
        };
        lines.push(format!("{kind}\t{}\t{}", m[2], unescape(m[1])));
        vehicles += 1;
    }
    for m in every(r#"Weapon \{\s*group: "([^"]*)",\s*name: "((?:[^"\\]|\\.)*)",\s*hash: (0x[0-9A-Fa-f_]+)"#, catalog) {
        lines.push(format!("weapon\t{:08X}\t{}\t{}", hex(m[3])?, m[1], unescape(m[2])));
        weapons += 1;
    }
    // The loadouts that carry a suppressed weapon (the game has no native that puts a suppressor on
    // one): `name <tab> joaat <tab> display ...`, a name ending in `_SUPPRESSED`.
    let mut loadouts = 0;
    for row in s.get("loadouts").lines().skip(1) {
        let f: Vec<&str> = row.split('\t').collect();
        if let [name, hash, rest @ ..] = f.as_slice()
            && name.ends_with("_SUPPRESSED")
        {
            let shown = rest.first().copied().filter(|d| !d.trim().is_empty()).unwrap_or(name);
            lines.push(format!("loadout\t{:08X}\t{}", hex(hash)?, shown.trim()));
            loadouts += 1;
        }
    }
    let peds_rs = s.get("peds");
    let pinned = pinned(peds_rs)?;
    let mut peds = peds(peds_rs)?;
    // The story's own people first (player_, cs_, ig_), then everyone else, by model.
    let order = |model: &str| match model.split('_').next() {
        Some("player") => 0,
        Some("cs") => 1,
        Some("ig") => 2,
        _ => 3,
    };
    peds.sort_by(|a, b| (order(&a.model), &a.model).cmp(&(order(&b.model), &b.model)));
    for (name, hash) in &pinned {
        lines.push(format!("ped\t{hash:016X}\t{name}"));
        characters += 1;
    }
    for p in peds.iter().filter(|p| !pinned.iter().any(|(_, h)| *h == p.hash)) {
        lines.push(format!("ped\t{:016X}\t{}", p.hash, shown(&p.model)));
        characters += 1;
    }
    ensure!(vehicles > 0 && weapons > 0, "the vehicles or the weapons were not found in GHST's source; nothing written");
    Ok(Lists { text: lines.join("\r\n") + "\r\n", vehicles, weapons, loadouts, characters })
}

// --------------------------------------------------------------------------------- sites ----

/// `trainer-sites.txt` and how many values it holds.
pub(crate) struct Sites {
    pub text: String,
    pub values: usize,
}

/// The engine file's lines.
#[derive(Default)]
struct Out {
    lines: Vec<String>,
}

impl Out {
    fn section(&mut self, title: &str) {
        self.lines.push(String::new());
        self.lines.push(format!("# {title}"));
    }
    fn text(&mut self, key: &str, value: impl Into<String>) {
        self.lines.push(format!("{key} = {}", value.into()));
    }
    /// A number: hexadecimal from 10 up, a float with its point.
    fn num(&mut self, key: &str, value: Num) {
        let v = match value {
            Num::Int(v) if v >= 10 => format!("{v:#x}"),
            Num::Int(v) => v.to_string(),
            Num::Float(f) => format!("{f:?}"),
        };
        self.text(key, v);
    }
    fn int(&mut self, key: &str, value: i128) {
        self.num(key, Num::Int(value));
    }
}

/// The sites the engine reads (`site.<name>`), by GHST's names.
const WANTED: [&str; 36] = [
    "LocalPlayerPed",
    "PedComponent51",
    "VehicleFromId",
    "InventoryGet",
    "ItemDefFind",
    "ItemDefRegistry",
    "InvAddWeapon",
    "HeightmapHeight",
    "VehiclePool",
    "GroundZ",
    "VehiclePlaceOnGround",
    "EntitySetPosition",
    "VehicleSetPosition",
    "PedPool",
    "ObjectPool",
    "VehicleDelete",
    "PedDelete",
    "PedCanBeDeleted",
    "VehicleNonrandomOccupant",
    "EntityScriptOwner",
    "PedParamsInit",
    "CreatePedFromParams",
    "PedPostCreate",
    "StreamingRefRelease",
    "ScriptOwnerDefault",
    "ObjectCreateAt",
    "GetArchetypeFromHash",
    "HasModelLoaded",
    "ScriptThreads",
    "ScriptThreadCount",
    "AnimSceneManager",
    "AnimSceneManagerLock",
    "AnimSceneCanSkip",
    "AnimSceneSkip",
    "ReadLockEnter",
    "ReadLockLeave",
];

/// Field offsets and size of a `#[repr(C)]` struct of plain fields.
fn repr_c(name: &str, text: &str) -> Result<(BTreeMap<String, i128>, i128)> {
    let body = one(&format!(r"(?s)struct {name}\s*\{{(.*?)\n\}}"), text, &format!("struct {name}"))?[1];
    let size_of = |ty: &str| -> Option<i128> {
        Some(match ty {
            "u8" => 1,
            "u16" => 2,
            "u32" | "f32" => 4,
            "u64" | "i64" | "usize" => 8,
            _ => return None,
        })
    };
    let (mut offsets, mut at, mut align) = (BTreeMap::new(), 0i128, 1i128);
    for m in every(r"(\w+):\s*([^,]+),", body) {
        let ty = m[2].trim();
        let (size, a) = if let Some(arr) = every(r"^\[(\w+);\s*(\d+)\]$", ty).into_iter().next() {
            let s = size_of(arr[1]).with_context(|| format!("{name}'s field type {ty} in GHST's source"))?;
            (s * dec(arr[2])?, s)
        } else if ty.starts_with('*') {
            (8, 8)
        } else {
            let s = size_of(ty).with_context(|| format!("{name}'s field type {ty} in GHST's source"))?;
            (s, s)
        };
        at = (at + a - 1) / a * a;
        offsets.insert(m[1].to_owned(), at);
        at += size;
        align = align.max(a);
    }
    if let Some(forced) = every(&format!(r"#\[repr\(C, align\((\d+)\)\)\]\s*struct {name}"), text).into_iter().next() {
        align = align.max(dec(forced[1])?);
    }
    Ok((offsets, (at + align - 1) / align * align))
}

fn field(offsets: &BTreeMap<String, i128>, name: &str, of: &str) -> Result<i128> {
    offsets.get(name).copied().with_context(|| format!("{of}'s field {name} was not found in GHST's source; nothing written"))
}

pub(crate) fn make_sites(s: &Source) -> Result<Sites> {
    let (engine, sites, actions) = (s.get("engine"), s.get("sites"), s.get("actions"));
    let (port, ground, risky, wallet) = (s.get("port"), s.get("ground"), s.get("risky"), s.get("wallet"));
    let fail = |what: &str| anyhow::anyhow!("{what} was not found in GHST's source; nothing written");
    let mut o = Out::default();

    o.section("the build GHST's offsets are for: sites short of 12 fixed bytes are trusted at their offset only in it");
    o.num("build.timestamp", constant("VIPER_TIMESTAMP", engine)?);
    o.num("build.size", constant("VIPER_SIZE", engine)?);

    o.section("places: a pattern found once, and what it gives");
    let mut places = BTreeMap::new();
    for m in every(r#"(?s)pattern:\s*"((?:[^"\\]|\\.|\\\n)*)",\s*takes:\s*&\[(.*?)\],"#, sites) {
        let pattern = rust_str(m[1]).trim().to_owned();
        for t in every(r"\(Site::(\w+),\s*Take::Rel\s*\{\s*at:\s*(\d+),\s*next:\s*(\d+)\s*\}\)", m[2]) {
            places.insert(t[1].to_owned(), (pattern.clone(), dec(t[2])?, dec(t[3])?));
        }
    }
    for (ours, theirs) in [("cheat_table", "CheatTable"), ("player_ped", "PlayerPed")] {
        let (pattern, at, next) = places.get(theirs).ok_or_else(|| fail(&format!("the place of Site::{theirs}")))?;
        o.text(&format!("place.{ours}"), format!("{pattern} | rel {at} {next}"));
    }

    o.section("the vehicle cheats' handlers: sub rsp; mov rcx, key; call spawn");
    let length = dec(one(r"(?s)fn spawn_call_target.*?code\.get\(\.\.(\d+)\)", actions, "spawn_call_target's length")?[1])?;
    let m = one(
        r"code\[\.\.(\d+)\]\s*!=\s*\[([^\]]*)\]\s*\|\|\s*code\[(\d+)\]\s*!=\s*0x([0-9A-Fa-f]{2})",
        actions,
        "spawn_call_target's bytes",
    )?;
    let (prefix, call, opcode) = (bytes(m[2])?, dec(m[3])?, hex(m[4])?);
    if prefix.len() as i128 != dec(m[1])? || call + 5 != length || call < prefix.len() as i128 {
        return Err(fail("a spawn_call_target that holds together"));
    }
    let any = |n: i128| vec!["??"; n as usize].join(" ");
    o.text("spawn.handler", format!("{} {} {opcode:02X} {}", hexbytes(&prefix), any(call - prefix.len() as i128), any(4)));
    o.int("spawn.call", call);
    o.num("spawn.cheats", constant("CHEATS", sites)?);

    o.section("sites: <offset> | <the tested build's bytes> | <pattern> [| global <at> <next>]");
    let mut found = BTreeMap::new();
    for m in every(r#"site\(\s*Engine::(\w+),\s*"[^"]*",\s*(0x[0-9A-Fa-f_]+),\s*"([^"]*)",\s*"([^"]*)",?\s*\)"#, engine) {
        found.insert(m[1].to_owned(), (num(m[2])?.int()?, m[3].to_owned(), m[4].to_owned(), None));
    }
    for m in every(
        r#"EngineSite\s*\{\s*site:\s*Engine::(\w+),\s*viper:\s*"[^"]*",\s*rva:\s*(0x[0-9A-Fa-f_]+),\s*bytes:\s*"([^"]*)",\s*pattern:\s*"([^"]*)",\s*global:\s*(?:Some\(\((\d+),\s*(\d+)\)\)|None),?\s*\}"#,
        engine,
    ) {
        let global = if m[5].is_empty() { None } else { Some((dec(m[5])?, dec(m[6])?)) };
        found.insert(m[1].to_owned(), (num(m[2])?.int()?, m[3].to_owned(), m[4].to_owned(), global));
    }
    for name in WANTED {
        let (rva, exact, pattern, global) = found.get(name).ok_or_else(|| fail(&format!("Engine::{name}'s site")))?;
        if exact.split_whitespace().count() != pattern.split_whitespace().count() {
            return Err(fail(&format!("Engine::{name}'s bytes and pattern of one length")));
        }
        let mut value = format!("{rva:#010x} | {exact} | {pattern}");
        if let Some((at, next)) = global {
            value += &format!(" | global {at} {next}");
        }
        o.text(&format!("site.{name}"), value);
    }

    o.section("an entity");
    let slot = one(
        r"ENTITY_WORLD_SLOT\)\.is_some_and\(\|s\|\s*s\s*&\s*(0x[0-9A-Fa-f]+)\s*!=\s*(0x[0-9A-Fa-f]+)\)",
        ground,
        "the world-slot test",
    )?;
    let pop = one(
        r"ENTITY_POPULATION\)\.unwrap_or\(0\)\s*>>\s*(\d+)\)\s*&\s*(0x[0-9A-Fa-f]+);\s*if\s*!\((\d+)\.\.=(\d+)\)",
        port,
        "the population test",
    )?;
    let cell = match constant("POSITION_CELL", engine)? {
        Num::Int(v) => Num::Float(v as f64),
        f => f,
    };
    for (key, value) in [
        ("id", constant("ENTITY_ID", engine)?),
        ("forward", constant("ENTITY_FORWARD", engine)?),
        ("archetype", constant("ENTITY_ARCHETYPE", engine)?),
        ("model", constant("ARCHETYPE_MODEL_HASH", engine)?),
        ("position", constant("ENTITY_POSITION", engine)?),
        ("cell", cell),
        ("world_slot", constant("ENTITY_WORLD_SLOT", engine)?),
        ("slot_mask", Num::Int(hex(slot[1])?)),
        ("slot_none", Num::Int(hex(slot[2])?)),
        ("set_position", constant("VT_SET_POSITION", engine)?),
        ("population", constant("ENTITY_POPULATION", engine)?),
        ("population_shift", Num::Int(dec(pop[1])?)),
        ("population_mask", Num::Int(hex(pop[2])?)),
        ("ambient_min", Num::Int(dec(pop[3])?)),
        ("ambient_max", Num::Int(dec(pop[4])?)),
        ("drawable", constant("ENTITY_DRAWABLE", engine)?),
    ] {
        o.num(&format!("entity.{key}"), value);
    }

    o.section("a ped's in-vehicle info");
    for (key, name) in [("info", "PED_VEHICLE_INFO"), ("flags", "VEHICLE_INFO_FLAGS"), ("in_vehicle", "IN_VEHICLE"), ("vehicle_id", "VEHICLE_INFO_VEHICLE_ID")] {
        o.num(&format!("ped_vehicle.{key}"), constant(name, engine)?);
    }

    o.section("an archetype");
    let body = module("archetype", engine)?;
    for (key, name) in [
        ("invalid_model_id", "INVALID_MODEL_ID"),
        ("model_type", "MODEL_TYPE"),
        ("model_type_mask", "MODEL_TYPE_MASK"),
        ("type_ped", "TYPE_PED"),
        ("type_vehicle", "TYPE_VEHICLE"),
    ] {
        o.num(&format!("archetype.{key}"), constant_in(name, body, "archetype")?);
    }

    o.section("an entity pool");
    let body = module("pool", engine)?;
    for (key, name) in [("storage", "STORAGE"), ("stride", "STRIDE"), ("capacity", "CAPACITY"), ("flags", "FLAGS"), ("live_mask", "LIVE_MASK")] {
        o.num(&format!("pool.{key}"), constant_in(name, body, "pool")?);
    }

    o.section("the inventory's add request and an item's record");
    let body = module("inventory", engine)?;
    for (key, name) in [
        ("query", "QUERY"),
        ("request_size", "GIVE_REQ_SIZE"),
        ("weapon_hash", "GIVE_WEAPON_HASH"),
        ("reason", "GIVE_REASON"),
        ("ammo", "GIVE_AMMO"),
        ("slot_hint", "GIVE_SLOT_HINT"),
        ("slot_none", "SLOT_NONE"),
        ("reason_pickup", "REASON_PICKUP"),
        ("callback_size", "CALLBACK_SIZE"),
    ] {
        o.num(&format!("inventory.{key}"), constant_in(name, body, "inventory")?);
    }
    o.num("inventory.item_type", constant("ITEMDEF_REC_TYPE", engine)?);
    o.num("inventory.weapon_type", constant("ITEM_TYPE_WEAPON", engine)?);

    o.section("a ped's creation parameters");
    let body = module("ped_params", engine)?;
    let mut flags = BTreeMap::new();
    for m in every(r"put\(&mut params\.0, pp::FLAG_(\d+), (\d+)u8\)", port) {
        flags.insert(m[1].to_owned(), dec(m[2])?);
    }
    if flags.keys().map(String::as_str).collect::<Vec<_>>() != ["60", "64", "69"] {
        return Err(fail("the three creation flags' values"));
    }
    for (key, name) in [
        ("size", "SIZE"),
        ("kind", "KIND"),
        ("kind_value", "KIND_VALUE"),
        ("source", "SOURCE"),
        ("source_value", "SOURCE_VALUE"),
        ("entity_type", "ENTITY_TYPE"),
        ("entity_type_value", "ENTITY_TYPE_VALUE"),
        ("flag_60", "FLAG_60"),
        ("flag_64", "FLAG_64"),
        ("flag_69", "FLAG_69"),
        ("release_obj", "RELEASE_OBJ"),
        ("release_obj_slot", "RELEASE_OBJ_VT_SLOT"),
        ("reference", "REF"),
    ] {
        o.num(&format!("ped_params.{key}"), constant_in(name, body, "ped_params")?);
    }
    for (n, v) in &flags {
        o.int(&format!("ped_params.flag_{n}_value"), *v);
    }

    o.section("a script thread and its program");
    let body = module("script_thread", engine)?;
    for (key, name) in [
        ("program", "PROGRAM"),
        ("state", "STATE"),
        ("live_min", "STATE_LIVE_MIN"),
        ("live_max", "STATE_LIVE_MAX"),
        ("id", "ID"),
        ("program_hash", "PROGRAM_HASH"),
        ("program_code", "PROGRAM_CODE"),
        ("program_code_len", "PROGRAM_CODE_LEN"),
        ("import_count", "PROGRAM_IMPORT_COUNT"),
        ("imports", "PROGRAM_IMPORTS"),
        ("import_stride", "PROGRAM_IMPORT_STRIDE"),
    ] {
        o.num(&format!("script_thread.{key}"), constant_in(name, body, "script_thread")?);
    }

    o.section("the animated-scene manager");
    let body = module("anim_scene", engine)?;
    let g = one(
        r"for j in 0\.\.(\d+) \{\s*if mem::read_vec\(grp \+ j, 1\)\.is_none_or\(\|b\| b\[0\] >= (0x[0-9A-Fa-f]+)\)\s*\{\s*continue;\s*\}\s*let e = grp \+ (\d+) \+ (\d+) \* j;\s*let id = read_u32\(e\)[^;]*;\s*let scene = mem::read_u64\(e \+ (\d+)\)",
        port,
        "a scene group's slots",
    )?;
    let c = |name: &str| constant_in(name, body, "anim_scene");
    for (key, value) in [
        ("group_count", c("MGR_GROUP_COUNT")?),
        ("groups", c("MGR_GROUPS")?),
        ("group_size", c("MGR_GROUP_SIZE")?),
        ("slots", Num::Int(dec(g[1])?)),
        ("slot_empty_from", Num::Int(hex(g[2])?)),
        ("entries", Num::Int(dec(g[3])?)),
        ("entry_size", Num::Int(dec(g[4])?)),
        ("entry_id", Num::Int(0)),
        ("entry_scene", Num::Int(dec(g[5])?)),
        ("ref_id", c("REF_ID")?),
        ("definition", c("DEFINITION")?),
        ("state", c("STATE")?),
        ("flags", c("FLAGS_496")?),
        ("skippable_by_script", c("SKIPPABLE_BY_SCRIPT")?),
        ("was_skipped", c("WAS_SKIPPED")?),
        ("def_flags", c("DEF_FLAGS")?),
        ("def_skippable", c("DEF_SKIPPABLE")?),
        ("def_cutscene", c("DEF_CUTSCENE")?),
        ("state_starting", c("STATE_STARTING")?),
        ("state_playing", c("STATE_PLAYING")?),
    ] {
        o.num(&format!("anim_scene.{key}"), value);
    }

    o.section("skip mission: the controller's jump, armed for a moment, and the payload after it");
    o.num("skip_mission.script", constant("MOD_CONTROLLER", port)?);
    let jump = constant("SKIP_MISSION_JCC_OFF", port)?.int()?;
    let payload_at = constant("SKIP_MISSION_PAYLOAD_OFF", port)?.int()?;
    let original = bytes(one(r"(?s)const SKIP_MISSION_ORIG_25: \[u8; 25\] = \[(.*?)\];", port, "SKIP_MISSION_ORIG_25")?[1])?;
    let payload = bytes(one(r"(?s)const SKIP_MISSION_PAYLOAD: \[u8; (\d+)\] = \[(.*?)\];", port, "SKIP_MISSION_PAYLOAD")?[2])?;
    if original.len() != 25 || payload_at != jump + 3 || payload.len() + 3 != original.len() {
        return Err(fail("a skip-mission change that holds together"));
    }
    o.int("skip_mission.jump", jump);
    o.int("skip_mission.payload_at", payload_at);
    o.text("skip_mission.original", hexbytes(&original));
    o.num("skip_mission.arm", constant("SKIP_MISSION_JCC_ARM", port)?);
    o.text("skip_mission.payload", hexbytes(&payload));

    o.section("skip checkpoint on fail: <script> | <offset> | <at> | <bytes around> | <new>");
    let modules: BTreeMap<&str, i128> =
        [("MOD_CONTROLLER", constant("MOD_CONTROLLER", port)?.int()?), ("MOD_FAIL_UI", constant("MOD_FAIL_UI", port)?.int()?)].into();
    let patches = every(
        r"(?s)BytePatch\s*\{\s*module:\s*(\w+),\s*off:\s*(0x[0-9A-Fa-f_]+),\s*ctx:\s*&\[(.*?)\],\s*at:\s*(\d+),\s*new:\s*&\[(.*?)\],?\s*\}",
        port,
    );
    if patches.len() != 2 {
        return Err(fail("the two skip-checkpoint changes"));
    }
    for (i, p) in patches.iter().enumerate() {
        let (around, new, at) = (bytes(p[3])?, bytes(p[5])?, dec(p[4])?);
        let Some(script) = modules.get(p[1]) else { return Err(fail("skip-checkpoint changes that hold together")) };
        if at as usize + new.len() > around.len() {
            return Err(fail("skip-checkpoint changes that hold together"));
        }
        let offset = num(p[2])?.int()?;
        o.text(&format!("skip_checkpoint.{}", i + 1), format!("{script:#x} | {offset:#x} | {at} | {} | {}", hexbytes(&around), hexbytes(&new)));
    }

    o.section("Add money: gated on the build stamp, three function starts and two sections");
    for (key, name) in [
        ("build", "BUILD"),
        ("inventory", "INVENTORY"),
        ("balance", "BALANCE"),
        ("grant", "GRANT"),
        ("request_vtable", "REQUEST_VTABLE"),
        ("invalid_transaction", "INVALID_TRANSACTION"),
        ("cash_item", "CASH_ITEM"),
        ("cash_currency", "CASH_CURRENCY"),
        ("request_type", "REQUEST_TYPE"),
        ("request_reason", "REQUEST_REASON"),
        ("cash_reward", "CASH_REWARD"),
    ] {
        o.num(&format!("money.{key}"), constant_in(name, risky, "risky")?);
    }
    o.int("money.grant_mode", dec(one(r"f\(owner, &mut transaction, &request, (\d+)\)", risky, "the grant's mode")?[1])?);
    let (request, request_size) = repr_c("RewardRequest", risky)?;
    let (reward, reward_size) = repr_c("CashReward", risky)?;
    let check = one(
        r"size_of::<RewardRequest>\(\) == (0x[0-9A-Fa-f]+) && std::mem::offset_of!\(RewardRequest, rewards\) == (0x[0-9A-Fa-f]+)",
        risky,
        "RewardRequest's checks",
    )?;
    let reward_check = dec(one(r"size_of::<CashReward>\(\) == (\d+)", risky, "CashReward's check")?[1])?;
    if request_size != hex(check[1])? || field(&request, "rewards", "RewardRequest")? != hex(check[2])? || reward_size != reward_check {
        return Err(fail("a reward request laid out as GHST checks it"));
    }
    o.int("money.request_size", request_size);
    for f in ["vtable", "kind", "reason", "capacity", "count", "rewards"] {
        o.int(&format!("money.request_{f}_at"), field(&request, f, "RewardRequest")?);
    }
    o.int("money.reward_size", reward_size);
    o.int("money.reward_hash_at", field(&reward, "hash", "CashReward")?);
    o.int("money.reward_amount_at", field(&reward, "amount", "CashReward")?);

    o.section("Set cash: every function must begin with the tested build's bytes");
    for (key, name) in [("item_quantity", "ITEM_QUANTITY"), ("item_definition", "ITEM_DEFINITION"), ("definition_hash", "DEFINITION_HASH")] {
        o.num(&format!("wallet.{key}"), constant_in(name, wallet, "wallet")?);
    }
    let owner = one(r"(?s)read_u32\(owner \+ (0x[0-9A-Fa-f]+)\).*?read_u64\(owner \+ (0x[0-9A-Fa-f]+)\)", wallet, "the inventory's id and storage")?;
    o.int("wallet.owner_id", hex(owner[1])?);
    o.int("wallet.owner_storage", hex(owner[2])?);
    let element = one(
        r"(?s)fn collect.*?read_u64\(element \+ (0x[0-9A-Fa-f]+)\).*?mem::read\(element \+ (0x[0-9A-Fa-f]+), &mut count\)",
        wallet,
        "a container's list and count",
    )?;
    o.int("wallet.element_list", hex(element[1])?);
    o.int("wallet.element_count", hex(element[2])?);
    let (callback, callback_size) = repr_c("GameCallback", wallet)?;
    if field(&callback, "invoke", "GameCallback")? != hex(one(r"offset_of!\(GameCallback, invoke\) == (0x[0-9A-Fa-f]+)", wallet, "GameCallback's check")?[1])? {
        return Err(fail("a game callback laid out as GHST checks it"));
    }
    o.int("wallet.callback_invoke", field(&callback, "invoke", "GameCallback")?);
    o.int("wallet.callback_copy", field(&callback, "copy", "GameCallback")?);
    o.int("wallet.callback_destroy", field(&callback, "destroy", "GameCallback")?);
    o.int("wallet.callback_size", callback_size);
    const OURS: [(&str, &str); 11] = [
        ("WALLET_HUD_UPDATE", "hud_update"),
        ("LOCAL_BANK", "bank"),
        ("LOCAL_STASH", "stash"),
        ("LOCAL_CASH", "cash"),
        ("LOCAL_TOTAL", "total"),
        ("INVENTORY_READY", "inventory_ready"),
        ("CURRENCY_DEFINITION", "currency_definition"),
        ("INVENTORY_FOR_EACH", "for_each"),
        ("ITEM_LOOKUP", "item_lookup"),
        ("CALLBACK_COPY16", "callback_copy"),
        ("CALLBACK_NOOP", "callback_destroy"),
    ];
    let list = one(r"(?s)SIGNATURES:.*?= \[(.*?)\n\];", wallet, "SIGNATURES")?[1];
    let signatures = every(r#"\(\s*"([^"]+)",\s*(\w+),\s*\[([^\]]*)\],?\s*\)"#, list);
    let mut names: Vec<&str> = signatures.iter().map(|s| s[2]).collect();
    names.sort_unstable();
    let mut ours: Vec<&str> = OURS.iter().map(|(theirs, _)| *theirs).collect();
    ours.sort_unstable();
    if names != ours {
        return Err(fail("the eleven signatures"));
    }
    for s in &signatures {
        let sig = bytes(s[3])?;
        if sig.len() != 12 {
            return Err(fail(&format!("{}'s 12 bytes", s[2])));
        }
        let key = OURS.iter().find(|(theirs, _)| *theirs == s[2]).map(|(_, k)| *k).unwrap_or_default();
        o.text(&format!("wallet_fn.{key}"), format!("{:#010x} | {}", constant(s[2], wallet)?.int()?, hexbytes(&sig)));
    }
    // Set cash is refused for anyone but the two players: GHST's pinned characters whose model is
    // a player's.
    let peds_rs = s.get("peds");
    let models = peds(peds_rs)?;
    let players: Vec<String> = pinned(peds_rs)?
        .iter()
        .filter(|(_, h)| models.iter().any(|p| p.hash == *h && p.model.starts_with("player_")))
        .map(|(_, h)| format!("{h:#018x}"))
        .collect();
    if players.is_empty() {
        return Err(fail("the players' characters"));
    }
    o.text("wallet.players", players.join(" "));

    o.section("vehicles: boats spawn only near open water, aircraft not on water unless they float");
    let classes = s.get("classes");
    o.text("vehicles.boats", word_list("BOATS", classes)?.join(" "));
    o.text("vehicles.aircraft", word_list("AIRCRAFT", classes)?.join(" "));
    o.text("vehicles.floating", word_list("FLOATS", classes)?.join(" "));

    let keys: Vec<&str> = o.lines.iter().filter_map(|l| l.split_once(" = ").map(|(k, _)| k)).collect();
    if keys.iter().collect::<BTreeSet<_>>().len() != keys.len() {
        return Err(fail("a key given once"));
    }
    let values = keys.len();
    let mut text = vec![
        "# sixmoon's trainer engine data: the game's offsets, bytes and layouts, kept on this PC only.".to_owned(),
        format!("# Made by `sixmoon get-cheat-data` from GHST Trainer {RELEASE} (github.com/{REPO}, GPL-3.0-or-later)."),
    ];
    text.extend(o.lines);
    Ok(Sites { text: text.join("\n") + "\n", values })
}

#[cfg(test)]
mod tests;
