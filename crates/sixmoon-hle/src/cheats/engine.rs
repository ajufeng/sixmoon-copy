//! The trainer rows that need the title's own code, not only its script natives: spawn a vehicle by
//! its model's name, give a weapon, a companion, a prop, clear the area, skip a cutscene, a mission
//! or the checkpoint on fail, and money. After GHST Trainer, yrndeen/ghst-trainer,
//! GPL-3.0-or-later (its sites crate and `ghst-trainer/src/game_actions`), itself after
//! VIper (viper-community/viper, GPL-3.0-or-later), Mandy (its own repository), MandyMenu, and for
//! money oakboat's player-progress tool and KillianG's mod SDK (MIT); each child module says which part.
//!
//! Why a module of its own: the script natives (`super`) are found by their shape in the running
//! image and need nothing of the title in the repository. These rows call functions no native
//! reaches, so they need the title's patterns, offsets, object layouts, script bytes and function
//! signatures, and none of that may be in this repository (`docs/asset-policy.md`). It is all read
//! at run time from a private data file ([`data`]: `trainer-sites.txt` in `%SIXMOON_HOME%`, else
//! `%LOCALAPPDATA%\sixmoon`), written from GHST's source by a script kept outside the repository.
//! Without the file, [`Engine::find`] says so and nothing of the title is looked at.
//!
//! How a function is found ([`image`]), as GHST does it:
//! - a **place** (`place.*`) is a pattern that must be in the code exactly once, and what it gives
//!   (the cheat table, the player's global);
//! - a **site** (`site.*`) is VIper's offset and bytes: taken there when those bytes are there (and
//!   long enough to trust, or this is VIper's very build), else wherever its pattern is once, when
//!   the pattern has enough fixed bytes to look for. A site that is neither is not used, and every
//!   row that needs it says so ([`Engine::missing`]) instead of calling a guess.
//!
//! Money calls functions at fixed offsets of one build, so it keeps every gate GHST has: the build
//! stamp, function starts, sections, signatures and read-backs ([`money`]). It can still harm a
//! save; the menu says so, and the user asked for it.
//!
//! Every read and write of the title's objects goes through `ReadProcessMemory` and
//! `WriteProcessMemory` ([`mem`]): a stale pointer is a failed read, not a crash. Calls into the
//! title cannot be guarded that way (Rust has no SEH), so each is made only once what it needs was
//! found and read back. Everything runs on the title's update thread (the caller's [`Natives`]);
//! [`Engine::keep`] finishes what takes more than one update (a held spawn, a loading model, the
//! mission bytes put back, the checkpoint change applied again, money read back).

mod data;
mod image;
mod mem;
mod money;
mod place;
mod script;
mod world;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::Instant;

use data::{Data, Pattern, layout};

/// The caller's way to the title's script natives, on its update thread.
pub trait Natives {
    /// Calls the native whose hash is `hash` with `args` (8-byte slots); its first four result
    /// slots, or `None` when the title has no such native.
    ///
    /// # Safety
    /// On the title's update thread, with the slots the native takes.
    unsafe fn call(&self, hash: u64, args: &[u64]) -> Option<[u64; 4]>;
}

/// What the engine does, for [`Engine::missing`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Work {
    SpawnVehicle,
    Weapon,
    Companion,
    Prop,
    ClearArea,
    SkipCutscene,
    SkipMission,
    SkipCheckpoint,
    Money,
}

impl Work {
    pub const ALL: [Work; 9] = [
        Work::SpawnVehicle,
        Work::Weapon,
        Work::Companion,
        Work::Prop,
        Work::ClearArea,
        Work::SkipCutscene,
        Work::SkipMission,
        Work::SkipCheckpoint,
        Work::Money,
    ];

    /// Its name in the menu.
    pub fn label(self) -> &'static str {
        match self {
            Work::SpawnVehicle => "Spawn vehicle",
            Work::Weapon => "Give weapon",
            Work::Companion => "Spawn companion",
            Work::Prop => "Spawn prop",
            Work::ClearArea => "Clear area",
            Work::SkipCutscene => "Skip cutscene",
            Work::SkipMission => "Skip mission",
            Work::SkipCheckpoint => "Skip checkpoint on fail",
            Work::Money => "Add money",
        }
    }
}

/// What every row says without the data file.
const NO_FILE: &str = "the cheats' data is not on this PC (the launcher's Cheats page downloads it)";

macro_rules! sites {
    ($($name:ident),* $(,)?) => {
        /// The title's functions and globals the engine uses, by GHST's names (`site.<Name>` in the
        /// data file).
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        enum S {
            $($name,)*
        }

        impl S {
            const ALL: [S; [$(S::$name),*].len()] = [$(S::$name),*];
            const COUNT: usize = S::ALL.len();

            fn name(self) -> &'static str {
                match self {
                    $(S::$name => stringify!($name),)*
                }
            }
        }
    };
}

sites!(
    LocalPlayerPed,
    PedComponent51,
    VehicleFromId,
    InventoryGet,
    ItemDefFind,
    ItemDefRegistry,
    InvAddWeapon,
    HeightmapHeight,
    VehiclePool,
    GroundZ,
    VehiclePlaceOnGround,
    EntitySetPosition,
    VehicleSetPosition,
    PedPool,
    ObjectPool,
    VehicleDelete,
    PedDelete,
    PedCanBeDeleted,
    VehicleNonrandomOccupant,
    EntityScriptOwner,
    PedParamsInit,
    CreatePedFromParams,
    PedPostCreate,
    StreamingRefRelease,
    ScriptOwnerDefault,
    ObjectCreateAt,
    GetArchetypeFromHash,
    HasModelLoaded,
    ScriptThreads,
    ScriptThreadCount,
    AnimSceneManager,
    AnimSceneManagerLock,
    AnimSceneCanSkip,
    AnimSceneSkip,
    ReadLockEnter,
    ReadLockLeave,
);

/// The script natives the engine calls, with the slots each takes (an entity reference and a
/// vector two each), as the community's native database and GHST's `nat.rs` give them.
mod nat {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub(super) struct N {
        pub(super) name: &'static str,
        pub(super) hash: u64,
        pub(super) slots: usize,
    }

    macro_rules! natives {
        ($($id:ident = $hash:literal, $slots:literal;)*) => {
            $(pub(super) const $id: N = N { name: stringify!($id), hash: $hash, slots: $slots };)*
        };
    }

    natives! {
        PLAYER_PED_ID = 0x6471_F11F_F69D_8A77, 0;
        GET_PLAYER_PED = 0x2DFE_46C8_D8A0_DAA1, 1;
        GET_ENTITY_MODEL = 0x6DEF_2C9A_2589_560C, 2;
        REQUEST_MODEL = 0x9DB9_03CF_05D7_01C5, 2;
        HAS_MODEL_LOADED = 0x622A_2E49_ED7C_4747, 1;
        SET_MODEL_AS_NO_LONGER_NEEDED = 0xD742_B065_B526_9106, 1;
        IS_THIS_MODEL_A_BOAT = 0xA48B_C4EA_8663_0383, 1;
        GET_WATER_HEIGHT_NO_WAVES = 0x5D9D_3FC0_230C_96F5, 3;
        SET_CURRENT_PED_WEAPON = 0xAB68_83F3_5209_6D4D, 8;
        DROP_PED_WEAPON = 0x1ACC_EB7B_C3D6_19F5, 4;
    }
}

/// Calls native `f`, when it is given the slots it takes.
///
/// # Safety
/// On the title's update thread.
unsafe fn call(n: &dyn Natives, f: nat::N, args: &[u64]) -> Result<[u64; 4], String> {
    if args.len() != f.slots {
        tracing::error!(native = f.name, given = args.len(), takes = f.slots, "cheats engine: wrong argument count, not called");
        return Err(format!("{} was given the wrong arguments", f.name));
    }
    // SAFETY: the caller's thread, and the slots the native takes.
    unsafe { n.call(f.hash, args) }.ok_or_else(|| format!("the title has no native {}", f.name))
}

/// The player's entity reference (two slots).
///
/// # Safety
/// On the title's update thread.
unsafe fn me(n: &dyn Natives) -> Result<[u64; 2], String> {
    // SAFETY: forwarded; PLAYER_PED_ID takes nothing.
    let r = unsafe { call(n, nat::PLAYER_PED_ID, &[]) }?;
    if r[0] == 0 && r[1] == 0 { Err("there is no player".into()) } else { Ok([r[0], r[1]]) }
}

layout!(
    /// An entity's fields (`entity.*`).
    Entity = "entity" {
        id: usize, forward: usize, archetype: usize, model: usize, position: usize, cell: f32, world_slot: usize,
        slot_mask: u32, slot_none: u32, set_position: usize, population: usize, population_shift: u32,
        population_mask: u32, ambient_min: u32, ambient_max: u32, drawable: usize,
    }
);

layout!(
    /// A ped's in-vehicle info (`ped_vehicle.*`).
    PedVehicle = "ped_vehicle" { info: usize, flags: usize, in_vehicle: u8, vehicle_id: usize }
);

layout!(
    /// A model's archetype (`archetype.*`).
    Archetype = "archetype" { invalid_model_id: u32, model_type: usize, model_type_mask: u8, type_ped: u8, type_vehicle: u8 }
);

layout!(
    /// An entity pool (`pool.*`).
    Pool = "pool" { storage: usize, stride: usize, capacity: usize, flags: usize, live_mask: usize }
);

layout!(
    /// The inventory's add request and an item's record (`inventory.*`).
    Inventory = "inventory" {
        query: usize, request_size: usize, weapon_hash: usize, reason: usize, ammo: usize, slot_hint: usize,
        slot_none: u32, reason_pickup: u32, callback_size: usize, item_type: usize, weapon_type: u32,
    }
);

layout!(
    /// A ped's creation parameters (`ped_params.*`).
    PedParams = "ped_params" {
        size: usize, kind: usize, kind_value: u16, source: usize, source_value: u32, entity_type: usize,
        entity_type_value: u16, flag_60: usize, flag_60_value: u8, flag_64: usize, flag_64_value: u8, flag_69: usize,
        flag_69_value: u8, release_obj: usize, release_obj_slot: usize, reference: usize,
    }
);

/// How the title's vehicle cheats call its spawn (`spawn.*`): the pattern of their handlers, where
/// in it the call is, and how many cheats the table holds.
#[derive(Clone, Debug, PartialEq, Eq)]
struct SpawnShape {
    handler: Pattern,
    call: usize,
    cheats: usize,
}

impl SpawnShape {
    fn load(d: &Data) -> Result<SpawnShape, String> {
        let handler = Pattern::parse(d.text("spawn.handler")?).ok_or("spawn.handler in the trainer's data file does not read")?;
        let call: usize = d.get("spawn.call")?;
        let cheats: usize = d.get("spawn.cheats")?;
        if call + 5 > handler.len() || cheats == 0 || cheats > 1024 {
            return Err("spawn.* in the trainer's data file do not hold together".into());
        }
        Ok(SpawnShape { handler, call, cheats })
    }
}

/// Models spawned with care: boats (besides the title's own answer), aircraft, and the aircraft that
/// float (`vehicles.*`, lists of names).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Classes {
    boats: Vec<String>,
    floating: Vec<String>,
    aircraft: Vec<String>,
}

/// What lasts between updates.
#[derive(Default)]
struct State {
    held: Option<world::Held>,
    watch: Option<place::SpawnWatch>,
    companion: Option<world::Loading>,
    armed: Option<script::Armed>,
    checkpoint: Option<script::Checkpoint>,
    cash: Option<money::Cash>,
    recheck: Option<money::Recheck>,
}

/// The title's functions, globals and layouts the engine found, and what it is doing.
pub struct Engine {
    base: usize,
    size: usize,
    /// Each site's address, or why it was not taken.
    sites: Vec<Result<usize, String>>,
    player_ped: Result<usize, String>,
    cheat_table: Result<usize, String>,
    spawn: Result<SpawnShape, String>,
    entity: Result<Entity, String>,
    pool: Result<Pool, String>,
    inventory: Result<Inventory, String>,
    ped_vehicle: Result<PedVehicle, String>,
    archetype: Result<Archetype, String>,
    ped_params: Result<PedParams, String>,
    threads: Result<script::Threads, String>,
    anim: Result<script::Anim, String>,
    mission: Result<script::Mission, String>,
    checkpoint: Result<Vec<script::Patch>, String>,
    money: Result<money::Money, String>,
    wallet: Result<money::Wallet, String>,
    classes: Classes,
    force_scenes: AtomicBool,
    state: Mutex<State>,
}

/// A place's address: `place.<name>`, resolved in the code.
fn place_of(d: &Data, name: &str, code: &[(usize, &[u8])], base: usize, size: usize) -> Result<usize, String> {
    let key = format!("place.{name}");
    let (pattern, take) = image::parse_place(d.text(&key)?).ok_or_else(|| format!("{key} in the trainer's data file does not read"))?;
    let at = image::resolve_place(&pattern, take, code, size).map_err(|why| format!("the title's {name}: {why}"))?;
    Ok(base + at)
}

impl Engine {
    /// Reads the data file and finds what it names in the image mapped at `base`. `Err` only when
    /// the file is not there or does not read, or the image does not; a site or layout not found
    /// turns off only the rows that need it ([`Engine::missing`]).
    ///
    /// # Safety
    /// `base` is the title's mapped image; its code is not being written.
    pub unsafe fn find(base: usize) -> Result<Engine, String> {
        let Some(path) = data::path() else { return Err(NO_FILE.into()) };
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(NO_FILE.into()),
            Err(e) => return Err(format!("the trainer's data file ({}) does not read: {e}", path.display())),
        };
        let d = Data::parse(&text).map_err(|why| format!("the trainer's data file ({}): {why}", path.display()))?;
        // SAFETY: the caller's contract.
        let image = unsafe { image::Image::read(base) }?;
        // SAFETY: as above.
        let code = unsafe { image.code() };
        let size = image.headers.size as usize;
        let their_build = d.get::<u32>("build.timestamp").ok() == Some(image.headers.timestamp) && d.get::<u32>("build.size").ok() == Some(image.headers.size);
        tracing::info!(values = d.len(), their_build, timestamp = format_args!("{:#010x}", image.headers.timestamp), "cheats engine: the trainer's data file read");

        let mut moved = 0;
        let sites: Vec<Result<usize, String>> = S::ALL
            .iter()
            .map(|s| {
                let key = format!("site.{}", s.name());
                let site = image::parse_site(d.text(&key)?).ok_or_else(|| format!("{key} in the trainer's data file does not read"))?;
                let (at, how) = image::locate(&site, &code, size, their_build).map_err(|why| format!("the title's {}: {why}", s.name()))?;
                if how == image::How::Moved {
                    moved += 1;
                }
                Ok(base + at)
            })
            .collect();
        for why in sites.iter().filter_map(|s| s.as_ref().err()) {
            tracing::warn!(%why, "cheats engine: a site was not taken");
        }

        let player_ped = place_of(&d, "player_ped", &code, base, size);
        let cheat_table = place_of(&d, "cheat_table", &code, base, size);
        let money = money::gate(&d, &image);
        let wallet = money::wallet_gate(&d, &image, &money);
        let engine = Engine {
            base,
            size,
            player_ped,
            cheat_table,
            spawn: SpawnShape::load(&d),
            entity: Entity::load(&d),
            pool: Pool::load(&d),
            inventory: Inventory::load(&d),
            ped_vehicle: PedVehicle::load(&d),
            archetype: Archetype::load(&d),
            ped_params: PedParams::load(&d),
            threads: script::Threads::load(&d),
            anim: script::Anim::load(&d),
            mission: script::Mission::load(&d),
            checkpoint: script::load_patches(&d),
            money,
            wallet,
            classes: Classes { boats: d.words("vehicles.boats"), floating: d.words("vehicles.floating"), aircraft: d.words("vehicles.aircraft") },
            force_scenes: AtomicBool::new(true),
            state: Mutex::new(State::default()),
            sites,
        };
        let found = engine.sites.iter().filter(|s| s.is_ok()).count();
        tracing::info!(found, of = S::COUNT, moved, "cheats engine: sites found");
        for w in Work::ALL {
            match engine.missing(w) {
                Some(why) => tracing::warn!(%why, "cheats engine: a row is off"),
                None => tracing::info!(row = w.label(), "cheats engine: a row is ready"),
            }
        }
        if let Err(why) = &engine.wallet {
            tracing::info!(%why, "cheats engine: Set cash is off");
        }
        Ok(engine)
    }

    /// Why `what` cannot be done in this run (a site, place or layout it needs was not found), or
    /// `None` when it can be tried.
    pub fn missing(&self, what: Work) -> Option<String> {
        use S::*;
        let player = if self.has(LocalPlayerPed) { Ok(()) } else { self.player_ped.as_ref().map(|_| ()).map_err(Clone::clone) };
        let mut needs: Vec<Result<(), String>> = vec![player, ok(&self.entity)];
        let (layouts, sites): (Vec<Result<(), String>>, &[S]) = match what {
            Work::SpawnVehicle => (vec![ok(&self.cheat_table), ok(&self.spawn)], &[]),
            Work::Weapon => (vec![ok(&self.inventory)], &[ItemDefRegistry, ItemDefFind, InventoryGet, InvAddWeapon]),
            Work::Companion => (
                vec![ok(&self.archetype), ok(&self.ped_params), ok(&self.pool)],
                &[PedPool, GetArchetypeFromHash, HasModelLoaded, PedParamsInit, CreatePedFromParams, PedPostCreate, StreamingRefRelease],
            ),
            Work::Prop => (vec![ok(&self.archetype), ok(&self.pool)], &[ObjectPool, GetArchetypeFromHash, ScriptOwnerDefault, ObjectCreateAt]),
            Work::ClearArea => (
                vec![ok(&self.pool), ok(&self.ped_vehicle)],
                &[VehiclePool, PedPool, VehicleDelete, PedDelete, PedCanBeDeleted, VehicleNonrandomOccupant, EntityScriptOwner, PedComponent51, VehicleFromId],
            ),
            Work::SkipCutscene => (vec![ok(&self.anim)], &[AnimSceneManager, AnimSceneManagerLock, AnimSceneCanSkip, AnimSceneSkip, ReadLockEnter, ReadLockLeave]),
            Work::SkipMission => (vec![ok(&self.threads), ok(&self.mission)], &[ScriptThreads, ScriptThreadCount]),
            Work::SkipCheckpoint => (vec![ok(&self.threads), ok(&self.checkpoint)], &[ScriptThreads, ScriptThreadCount]),
            Work::Money => (vec![ok(&self.money)], &[]),
        };
        if matches!(what, Work::SkipMission | Work::SkipCheckpoint | Work::SkipCutscene | Work::Money) {
            // These do not look at the player's entity.
            needs.clear();
        }
        needs.extend(layouts);
        needs.extend(sites.iter().map(|s| self.at(*s).map(|_| ())));
        needs.into_iter().find_map(Result::err).map(|why| format!("{} is off: {why}.", what.label()))
    }

    /// The address of site `s`, or why it was not taken.
    fn at(&self, s: S) -> Result<usize, String> {
        self.sites.get(s as usize).cloned().unwrap_or_else(|| Err(format!("the title's {} was not looked for", s.name())))
    }

    fn has(&self, s: S) -> bool {
        self.sites.get(s as usize).is_some_and(Result::is_ok)
    }

    /// Whether `p` lies in the title's image.
    fn in_image(&self, p: usize) -> bool {
        p >= self.base && p < self.base + self.size
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Whether Skip cutscene may mark a scene skippable that the script has not (VIper's forced
    /// path; on unless turned off).
    #[allow(dead_code, reason = "no row of the menu turns it off yet")]
    pub fn force_scenes(&self, on: bool) {
        self.force_scenes.store(on, Ordering::Relaxed);
    }

    /// Spawn vehicle by its model's name, as the title's own vehicle cheats spawn one.
    ///
    /// # Safety
    /// On the title's update thread.
    pub unsafe fn spawn_vehicle(&self, n: &dyn Natives, model: &str) -> Result<String, String> {
        // SAFETY: forwarded.
        unsafe { self.spawn(n, model) }
    }

    /// Give weapon `item` (its hash) with `ammo` rounds; with `as_pickup`, drawn and dropped.
    ///
    /// # Safety
    /// On the title's update thread.
    pub unsafe fn give_weapon(&self, n: &dyn Natives, item: u32, ammo: u32, as_pickup: bool) -> Result<String, String> {
        // SAFETY: forwarded.
        unsafe { self.weapon(n, item, ammo, as_pickup) }
    }

    /// Spawn companion: a ped 3 m ahead, facing the player, of a nearby ped's model or the player's.
    ///
    /// # Safety
    /// On the title's update thread.
    pub unsafe fn companion(&self, n: &dyn Natives) -> Result<String, String> {
        // SAFETY: forwarded.
        unsafe { self.start_companion(n) }
    }

    /// Spawn prop: a copy of the nearest prop, 2 m ahead on the ground.
    ///
    /// # Safety
    /// On the title's update thread.
    pub unsafe fn prop(&self, _n: &dyn Natives) -> Result<String, String> {
        // SAFETY: forwarded.
        unsafe { self.place_prop() }
    }

    /// Clear area: ambient vehicles and people within 60 m.
    ///
    /// # Safety
    /// On the title's update thread.
    pub unsafe fn clear_area(&self, _n: &dyn Natives) -> Result<String, String> {
        // SAFETY: forwarded.
        unsafe { self.clear() }
    }

    /// Skip the cutscene playing.
    ///
    /// # Safety
    /// On the title's update thread.
    pub unsafe fn skip_cutscene(&self, _n: &dyn Natives) -> Result<String, String> {
        // SAFETY: forwarded.
        unsafe { self.cutscene() }
    }

    /// Skip the mission under way (pass it).
    ///
    /// # Safety
    /// On the title's update thread.
    pub unsafe fn skip_mission(&self, _n: &dyn Natives) -> Result<String, String> {
        // SAFETY: forwarded.
        unsafe { self.mission() }
    }

    /// Skip checkpoint on fail, on or off; while on, applied again by [`Engine::keep`].
    ///
    /// # Safety
    /// On the title's update thread.
    pub unsafe fn skip_checkpoint(&self, _n: &dyn Natives, on: bool) -> Result<String, String> {
        // SAFETY: forwarded.
        unsafe { self.checkpoint_toggle(on) }
    }

    /// Add money: up to `amount`, as an inventory reward, up to the cash the player can carry.
    ///
    /// # Safety
    /// On the title's update thread.
    pub unsafe fn add_money(&self, n: &dyn Natives, amount: i64) -> Result<String, String> {
        // SAFETY: forwarded.
        unsafe { self.add(n, amount) }
    }

    /// Set cash: `amount` more cash, past the limit the player can carry (at most $2,000,000).
    ///
    /// # Safety
    /// On the title's update thread.
    pub unsafe fn set_cash(&self, n: &dyn Natives, amount: i64) -> Result<String, String> {
        // SAFETY: forwarded.
        unsafe { self.cash(n, amount) }
    }

    /// Each update (about 60 a second): what takes longer than one, and the lines to show.
    ///
    /// # Safety
    /// On the title's update thread.
    pub unsafe fn keep(&self, n: &dyn Natives) -> Vec<String> {
        let now = Instant::now();
        let mut lines = Vec::new();
        // SAFETY: forwarded; each does nothing when nothing of its kind is under way.
        unsafe {
            self.keep_held(n, now, &mut lines);
            self.keep_spawn(now, &mut lines);
            self.keep_companion(n, now, &mut lines);
            self.keep_skip_mission(now);
            self.keep_checkpoint(now, &mut lines);
            self.keep_money(n, now, &mut lines);
        }
        lines
    }
}

/// A requirement met, or why not.
fn ok<T>(r: &Result<T, String>) -> Result<(), String> {
    r.as_ref().map(|_| ()).map_err(Clone::clone)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sites_have_their_names_in_order() {
        assert_eq!(S::ALL.len(), S::COUNT);
        for (i, s) in S::ALL.iter().enumerate() {
            assert_eq!(*s as usize, i);
        }
        assert_eq!(S::LocalPlayerPed.name(), "LocalPlayerPed");
        assert_eq!(S::ReadLockLeave.name(), "ReadLockLeave");
    }

    #[test]
    fn without_the_file_nothing_is_looked_at() {
        let home = std::env::temp_dir().join("sixmoon-engine-test-no-file");
        let _ = std::fs::create_dir_all(&home);
        let _ = std::fs::remove_file(home.join(data::FILE));
        let before = std::env::var_os("SIXMOON_HOME");
        // SAFETY: tests run on one thread (`--test-threads=1`), and the value is put back.
        unsafe { std::env::set_var("SIXMOON_HOME", &home) };
        // SAFETY: base 0 is never read: the file is looked for first, and it is not there.
        let r = unsafe { Engine::find(0) };
        match before {
            // SAFETY: as above.
            Some(v) => unsafe { std::env::set_var("SIXMOON_HOME", v) },
            // SAFETY: as above.
            None => unsafe { std::env::remove_var("SIXMOON_HOME") },
        }
        assert_eq!(r.err().as_deref(), Some(NO_FILE));
    }

    #[test]
    fn the_spawn_shape_reads_from_made_up_lines() {
        let d = Data::parse("spawn.handler = 11 22 ?? ?? ?? ?? 33\nspawn.call = 1\nspawn.cheats = 4\n").unwrap();
        let s = SpawnShape::load(&d).unwrap();
        assert_eq!((s.handler.len(), s.call, s.cheats), (7, 1, 4));
        let d = Data::parse("spawn.handler = 11 22\nspawn.call = 1\nspawn.cheats = 4\n").unwrap();
        assert!(SpawnShape::load(&d).is_err(), "the call's five bytes past the handler");
    }

    /// The private data file, when `SIXMOON_TRAINER_SITES` names it: every line the engine reads
    /// must read (no title needed; nothing of the file is printed).
    #[test]
    fn the_private_data_file_reads_when_given() {
        let Some(path) = std::env::var_os("SIXMOON_TRAINER_SITES") else { return };
        let d = Data::parse(&std::fs::read_to_string(path).unwrap()).unwrap();
        for s in S::ALL {
            assert!(image::parse_site(d.text(&format!("site.{}", s.name())).unwrap()).is_some(), "site.{}", s.name());
        }
        for p in ["cheat_table", "player_ped"] {
            assert!(image::parse_place(d.text(&format!("place.{p}")).unwrap()).is_some(), "place.{p}");
        }
        SpawnShape::load(&d).unwrap();
        Entity::load(&d).unwrap();
        Pool::load(&d).unwrap();
        Inventory::load(&d).unwrap();
        PedVehicle::load(&d).unwrap();
        Archetype::load(&d).unwrap();
        PedParams::load(&d).unwrap();
        script::Threads::load(&d).unwrap();
        script::Anim::load(&d).unwrap();
        script::Mission::load(&d).unwrap();
        assert_eq!(script::load_patches(&d).unwrap().len(), 2);
        assert!(!d.words("vehicles.boats").is_empty() && !d.words("wallet.players").is_empty());
        assert!(d.get::<u32>("money.build").is_ok() && d.fields("wallet_fn.for_each").unwrap().len() == 2);
    }

    #[test]
    fn native_calls_check_their_slots() {
        struct Echo;
        impl Natives for Echo {
            unsafe fn call(&self, hash: u64, args: &[u64]) -> Option<[u64; 4]> {
                Some([hash, args.len() as u64, 0, 0])
            }
        }
        // SAFETY: a made-up `Natives` that calls nothing.
        unsafe {
            assert_eq!(call(&Echo, nat::HAS_MODEL_LOADED, &[1]).unwrap()[0], nat::HAS_MODEL_LOADED.hash);
            assert!(call(&Echo, nat::HAS_MODEL_LOADED, &[1, 2]).is_err());
            assert_eq!(me(&Echo).unwrap(), [nat::PLAYER_PED_ID.hash, 0]);
        }
    }
}
