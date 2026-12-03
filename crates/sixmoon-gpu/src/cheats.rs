//! The cheats of the F1 menu's and the launcher's Cheats tab: which are on, which were asked
//! for, and what came of the last one; and what keeps achievements honest about them.
//!
//! The cheats themselves are done by the title's own script natives, on the title's thread
//! (`sixmoon_hle::cheats`): this module is only what the menu and that runner share. A cheat
//! switched on or asked for, or a mod loaded, stops achievements for the run, and every save
//! written in such a run is marked: loading a marked save stops them again in a later run.
//! So does loading a save this PC's sixmoon never wrote (one downloaded or copied in): an
//! achievement is the player's own only on a save they played themselves.
//!
//! The marks are digests of each save slot's data as written (`save-marks.txt`, beside the
//! settings and in Documents\sixmoon saves, like the achievements): never the save itself.
//! The first run that keeps marks takes the saves already there as the player's own.

use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

/// A cheat: switched on and off, or done once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Toggle,
    Action,
}

/// Every cheat, in the menu's order. Their names and texts are the menu's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cheat {
    God,
    Ammo,
    Vitals,
    NeverWanted,
    NoRagdoll,
    FastRun,
    Invisible,
    PoliceIgnore,
    EveryoneIgnore,
    Breath,
    VehicleGod,
    Slow,
    EmptyStreets,
    Heal,
    ClearWanted,
    WantedUp,
    WeaponsBasic,
    WeaponsGunslinger,
    WeaponsHeavy,
    WeaponsStealth,
    Repair,
    Flip,
    Boost,
    Forward,
    Morning,
    Noon,
    Evening,
    Night,
}

pub const LIST: [Cheat; 28] = [
    Cheat::God,
    Cheat::Ammo,
    Cheat::Vitals,
    Cheat::NeverWanted,
    Cheat::NoRagdoll,
    Cheat::FastRun,
    Cheat::Invisible,
    Cheat::PoliceIgnore,
    Cheat::EveryoneIgnore,
    Cheat::Breath,
    Cheat::VehicleGod,
    Cheat::Slow,
    Cheat::EmptyStreets,
    Cheat::Heal,
    Cheat::ClearWanted,
    Cheat::WantedUp,
    Cheat::WeaponsBasic,
    Cheat::WeaponsGunslinger,
    Cheat::WeaponsHeavy,
    Cheat::WeaponsStealth,
    Cheat::Repair,
    Cheat::Flip,
    Cheat::Boost,
    Cheat::Forward,
    Cheat::Morning,
    Cheat::Noon,
    Cheat::Evening,
    Cheat::Night,
];

impl Cheat {
    pub fn index(self) -> usize {
        LIST.iter().position(|c| *c == self).unwrap_or(0)
    }

    /// Its name in `SIXMOON_CHEATS` (the launcher's toggles on at the start).
    pub fn id(self) -> &'static str {
        const IDS: [&str; LIST.len()] = [
            "god", "ammo", "vitals", "never_wanted", "no_ragdoll", "fast_run", "invisible", "police_ignore",
            "everyone_ignore", "breath", "vehicle_god", "slow", "empty_streets", "heal", "clear_wanted",
            "wanted_up", "weapons_basic", "weapons_gunslinger", "weapons_heavy", "weapons_stealth", "repair",
            "flip", "boost", "forward", "morning", "noon", "evening", "night",
        ];
        IDS[self.index()]
    }

    pub fn kind(self) -> Kind {
        if self.index() <= Cheat::EmptyStreets.index() { Kind::Toggle } else { Kind::Action }
    }
}

static ON: [AtomicBool; LIST.len()] = [const { AtomicBool::new(false) }; LIST.len()];
static ASKED: Mutex<VecDeque<Cheat>> = Mutex::new(VecDeque::new());
/// Anything for the runner to do: a toggle on, or one asked for (a cheap look for it).
static BUSY: AtomicBool = AtomicBool::new(false);
static NOTE: Mutex<Option<(Option<Cheat>, Note, Instant)>> = Mutex::new(None);

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// `SIXMOON_CHEATS=god,ammo,...`: the toggles the launcher turns on at the start (they stop
/// achievements for the run like any other cheat).
fn from_start() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let asked = std::env::var("SIXMOON_CHEATS").unwrap_or_default();
        for id in asked.split([',', ' ', ';']).map(str::trim).filter(|s| !s.is_empty()) {
            match LIST.iter().find(|c| c.id().eq_ignore_ascii_case(id) && c.kind() == Kind::Toggle) {
                Some(c) => {
                    ON[c.index()].store(true, Ordering::Relaxed);
                    used();
                    BUSY.store(true, Ordering::Relaxed);
                    tracing::info!(cheat = ?c, "cheat on from the start (SIXMOON_CHEATS)");
                }
                None => tracing::warn!(id, "SIXMOON_CHEATS: no such toggle"),
            }
        }
        #[cfg(feature = "diagnostics")]
        {
            let script = std::env::var("SIXMOON_CHEATS_AT").unwrap_or_default();
            let mut at = lock(&SCRIPT);
            for entry in script.split([',', ';']).map(str::trim).filter(|s| !s.is_empty()) {
                let parsed = entry.split_once(':').and_then(|(secs, id)| {
                    let c = LIST.iter().copied().find(|c| c.id().eq_ignore_ascii_case(id.trim()))?;
                    Some((secs.trim().parse::<f32>().ok()?, c))
                });
                match parsed {
                    Some(p) => at.push(p),
                    None => tracing::warn!(entry, "SIXMOON_CHEATS_AT: not <seconds>:<cheat>"),
                }
            }
            if !at.is_empty() {
                used();
                BUSY.store(true, Ordering::Relaxed);
                tracing::info!(script = ?*at, "cheats scripted (SIXMOON_CHEATS_AT)");
            }
        }
    });
}

/// Diagnostics builds: `SIXMOON_CHEATS_AT=40:night,60:heal` presses those cheats that many
/// seconds after the game first has a player (an unattended test of the Cheats tab).
#[cfg(feature = "diagnostics")]
static SCRIPT: Mutex<Vec<(f32, Cheat)>> = Mutex::new(Vec::new());

/// Whether presses are scripted and some are still to come (diagnostics builds only).
pub fn scripted() -> bool {
    from_start();
    #[cfg(feature = "diagnostics")]
    return !lock(&SCRIPT).is_empty();
    #[cfg(not(feature = "diagnostics"))]
    false
}

/// The scripted presses due `secs` after the player first appeared: toggles are switched,
/// actions returned for the runner to do.
pub fn scripted_due(secs: f32) -> Vec<Cheat> {
    #[cfg(feature = "diagnostics")]
    {
        let due: Vec<Cheat> = {
            let mut at = lock(&SCRIPT);
            let (due, rest): (Vec<_>, Vec<_>) = at.drain(..).partition(|(t, _)| *t <= secs);
            *at = rest;
            due.into_iter().map(|(_, c)| c).collect()
        };
        let mut actions = Vec::new();
        for c in due {
            tracing::info!(cheat = ?c, secs, "cheat pressed by the script");
            match c.kind() {
                Kind::Toggle => {
                    ON[c.index()].fetch_xor(true, Ordering::Relaxed);
                }
                Kind::Action => actions.push(c),
            }
        }
        actions
    }
    #[cfg(not(feature = "diagnostics"))]
    {
        let _ = secs;
        Vec::new()
    }
}

/// Whether toggle `c` is on.
pub fn on(c: Cheat) -> bool {
    from_start();
    ON[c.index()].load(Ordering::Relaxed)
}

/// Switches a toggle, or asks for an action: either stops achievements for this run.
pub fn press(c: Cheat) {
    from_start();
    match c.kind() {
        Kind::Toggle => {
            let now = !ON[c.index()].fetch_xor(true, Ordering::Relaxed);
            if now {
                used();
            }
            tracing::info!(cheat = ?c, on = now, "cheat switched");
        }
        Kind::Action => {
            used();
            lock(&ASKED).push_back(c);
            tracing::info!(cheat = ?c, "cheat asked for");
        }
    }
    BUSY.store(true, Ordering::Relaxed);
}

/// Whether the runner has anything to do (a toggle once switched, or an action asked for).
pub fn busy() -> bool {
    from_start();
    BUSY.load(Ordering::Relaxed)
}

/// The actions asked for since the last call.
pub fn take_asked() -> Vec<Cheat> {
    lock(&ASKED).drain(..).collect()
}

/// What came of a cheat (the menu says it in the player's language).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Note {
    /// Done (an action) or switched (a toggle), on the title's side.
    Done,
    /// The natives are being looked for in the game (the first time, a second or so).
    Preparing,
    /// The game has no player now (a loading screen, a menu): asked again when it has.
    NoPlayer,
    /// It needs a vehicle and the player is in none.
    NoVehicle,
    /// This build of the game has not the natives it calls.
    NotHere,
}

/// What came of cheat `c` (`None`: of all of them), for the menu's line.
pub fn note(c: Option<Cheat>, n: Note) {
    tracing::info!(cheat = ?c, note = ?n, "cheats");
    *lock(&NOTE) = Some((c, n, Instant::now()));
}

/// The last note, while it is fresh (8 s).
pub fn last_note() -> Option<(Option<Cheat>, Note)> {
    lock(&NOTE).as_ref().filter(|(_, _, at)| at.elapsed().as_secs() < 8).map(|(c, n, _)| (*c, *n))
}

// ------------------------------------------------------------------ achievements and saves ----

/// Why achievements are not kept in this run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    /// A cheat was used in this run.
    Cheats,
    /// A mod was loaded in this run.
    Mods,
    /// The save loaded was played with cheats or mods.
    MarkedSave,
    /// The save loaded was not written by this PC's sixmoon (downloaded or copied in).
    NotOwnSave,
}

static USED: AtomicBool = AtomicBool::new(false);
static MODS: AtomicBool = AtomicBool::new(false);
/// The save slot read last, and what its mark says (`None`: the player's own, unmarked).
static LOADED: Mutex<Option<(String, Option<Reason>)>> = Mutex::new(None);

fn used() {
    if !USED.swap(true, Ordering::Relaxed) {
        tracing::info!("a cheat was used: achievements are not kept in this run, and the saves it writes are marked");
    }
}

/// A mod DLL was loaded in this run (`sixmoon play`'s mods folder, or a mod menu beside it).
pub fn mod_loaded(name: &str) {
    MODS.store(true, Ordering::Relaxed);
    tracing::info!(name, "a mod is loaded: achievements are not kept in this run, and the saves it writes are marked");
}

/// Why achievements are not kept now, if they are not.
pub fn locked() -> Option<Reason> {
    from_start();
    if USED.load(Ordering::Relaxed) {
        return Some(Reason::Cheats);
    }
    if MODS.load(Ordering::Relaxed) {
        return Some(Reason::Mods);
    }
    lock(&LOADED).as_ref().and_then(|(_, why)| *why)
}

/// Whether a container is a save slot (the ones a mark is kept for): the title's are
/// `SARC0000`, `SARC0015` and so on; its profile and settings are not.
pub fn is_slot(name: &str) -> bool {
    name.len() > 4 && name[..4].eq_ignore_ascii_case("SARC")
}

const MARKS_FILE: &str = "save-marks.txt";

/// `o`: the player's own, played without cheats or mods. `c`: played with them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mark {
    Own,
    Marked,
}

fn mark_files() -> Vec<PathBuf> {
    let home = match std::env::var_os("SIXMOON_HOME") {
        Some(h) => Some(PathBuf::from(h)),
        None => std::env::var_os("LOCALAPPDATA").map(|l| PathBuf::from(l).join("sixmoon")),
    };
    let mut out: Vec<PathBuf> = home.map(|h| h.join(MARKS_FILE)).into_iter().collect();
    #[cfg(windows)]
    if std::env::var_os("SIXMOON_HOME").is_none()
        && let Some(docs) = crate::host::saves::folder()
    {
        out.push(docs.join(MARKS_FILE));
    }
    out
}

/// `digest\tmark` lines; a digest marked anywhere stays marked.
fn parse_marks(text: &str, into: &mut BTreeMap<String, Mark>) {
    for line in text.lines() {
        let mut f = line.split('\t');
        let (Some(digest), Some(mark)) = (f.next(), f.next()) else { continue };
        let mark = match mark.trim() {
            "c" => Mark::Marked,
            "o" => Mark::Own,
            _ => continue,
        };
        let e = into.entry(digest.trim().to_owned()).or_insert(mark);
        if mark == Mark::Marked {
            *e = Mark::Marked;
        }
    }
}

fn marks_text(marks: &BTreeMap<String, Mark>) -> String {
    let mut out = String::from("# sixmoon: digests of save slots as written (o: own, c: with cheats or mods). Not the saves.\n");
    for (d, m) in marks {
        out.push_str(&format!("{d}\t{}\n", if *m == Mark::Marked { 'c' } else { 'o' }));
    }
    out
}

struct Marks {
    map: BTreeMap<String, Mark>,
    /// No file held any mark yet: the saves read in this first run are the player's own.
    first: bool,
}

fn marks() -> &'static Mutex<Marks> {
    static MARKS: OnceLock<Mutex<Marks>> = OnceLock::new();
    MARKS.get_or_init(|| {
        let mut map = BTreeMap::new();
        let mut any = false;
        for f in mark_files() {
            if let Ok(text) = std::fs::read_to_string(&f) {
                any = true;
                parse_marks(&text, &mut map);
            }
        }
        Mutex::new(Marks { map, first: !any })
    })
}

fn keep(marks: &Marks) {
    for f in mark_files() {
        let mut map = marks.map.clone();
        if let Ok(text) = std::fs::read_to_string(&f) {
            parse_marks(&text, &mut map);
        }
        if let Some(dir) = f.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let new = f.with_extension("txt.new");
        if std::fs::write(&new, marks_text(&map)).is_ok() {
            let _ = std::fs::rename(&new, &f);
        }
    }
}

fn digest(blobs: &[(&str, &[u8])]) -> String {
    let mut h = blake3::Hasher::new();
    for (name, data) in blobs {
        h.update(&(name.len() as u64).to_le_bytes());
        h.update(name.as_bytes());
        h.update(&(data.len() as u64).to_le_bytes());
        h.update(data);
    }
    h.finalize().to_hex()[..32].to_owned()
}

/// The title read save container `name`, whose whole data is `blobs` (every blob, by name):
/// for a save slot, what its mark says decides whether achievements are kept from now on.
pub fn save_read(name: &str, blobs: &[(&str, &[u8])]) {
    if !is_slot(name) {
        return;
    }
    let d = digest(blobs);
    let mut m = lock(marks());
    let why = match m.map.get(&d) {
        Some(Mark::Own) => None,
        Some(Mark::Marked) => Some(Reason::MarkedSave),
        None if m.first => {
            m.map.insert(d.clone(), Mark::Own);
            keep(&m);
            None
        }
        None => Some(Reason::NotOwnSave),
    };
    drop(m);
    tracing::info!(slot = name, digest = %d, why = ?why, "save slot read");
    *lock(&LOADED) = Some((name.to_owned(), why));
}

/// The title wrote save container `name`, now `blobs`: a save slot is marked as played with
/// cheats or mods when achievements are not kept now, else as the player's own.
pub fn save_written(name: &str, blobs: &[(&str, &[u8])]) {
    if !is_slot(name) {
        return;
    }
    let d = digest(blobs);
    let why = locked();
    let mark = if why.is_some() { Mark::Marked } else { Mark::Own };
    let mut m = lock(marks());
    m.first = false;
    let e = m.map.entry(d.clone()).or_insert(mark);
    if mark == Mark::Marked {
        *e = Mark::Marked;
    }
    keep(&m);
    drop(m);
    tracing::info!(slot = name, digest = %d, marked = why.is_some(), "save slot written");
    // What is played on is what was just written.
    let mut loaded = lock(&LOADED);
    if loaded.as_ref().is_none_or(|(n, _)| n == name) {
        *loaded = Some((name.to_owned(), why.map(|_| Reason::MarkedSave)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggles_come_first_then_actions() {
        assert_eq!(Cheat::God.kind(), Kind::Toggle);
        assert_eq!(Cheat::EmptyStreets.kind(), Kind::Toggle);
        assert_eq!(Cheat::Heal.kind(), Kind::Action);
        assert_eq!(Cheat::Night.kind(), Kind::Action);
        for (i, c) in LIST.iter().enumerate() {
            assert_eq!(c.index(), i);
        }
    }

    #[test]
    fn a_mark_once_made_stays_and_the_file_reads_back() {
        let mut map = BTreeMap::new();
        parse_marks("aa\to\nbb\tc\n# x\n", &mut map);
        parse_marks("aa\tc\nbb\to\nzz\t?\n", &mut map);
        assert_eq!(map.get("aa"), Some(&Mark::Marked));
        assert_eq!(map.get("bb"), Some(&Mark::Marked));
        assert!(!map.contains_key("zz"));
        let mut back = BTreeMap::new();
        parse_marks(&marks_text(&map), &mut back);
        assert_eq!(back, map);
    }

    #[test]
    fn a_digest_depends_on_names_and_data() {
        let a = digest(&[("data", b"123")]);
        assert_eq!(a, digest(&[("data", b"123")]));
        assert_ne!(a, digest(&[("data", b"124")]));
        assert_ne!(a, digest(&[("dat", b"a123")]));
        assert!(is_slot("SARC0015") && !is_slot("Player") && !is_slot("SettingsProfileSettings"));
    }
}
