//! What is put into the world or taken out of it with the title's own functions: a vehicle by its
//! model's name (and then onto the ground, or onto the water for a boat), one weapon, a companion, a
//! prop, and clearing the area of ambient vehicles and people.
//!
//! As GHST Trainer does them (yrndeen/ghst-trainer, GPL-3.0-or-later):
//! - the vehicle: the spawn the title's own vehicle cheats call with a model's key, read from their
//!   code through the cheat table (`game_actions.rs`, `spawn_function`, after Mandy's cheat-system
//!   work in Mandy); the model asked for first and the spawn held two seconds (after
//!   MandyMenu's `spawn.rs`, GPL-3.0); a boat only with open water within 40 m and then set on it, an
//!   aircraft not on the water unless it floats; then the new vehicle found in the vehicle pool and
//!   settled on its wheels, set down if still in the air (`game_actions/ground.rs`, `place.rs`);
//! - the weapon: the item registry and the inventory's own add, as a pickup gives one, and on asking
//!   drawn and dropped to lie as a pickup (`game_actions/viper.rs`, `give_weapon`);
//! - companion, prop and clear area: VIper's ped and object creation and its pools
//!   (`game_actions/viper_port.rs`, after viper-community/viper, GPL-3.0-or-later).
//!
//! Two departures from GHST: the player's vehicle (kept by Clear area) is found by the player's
//! entity id, as GHST's `viper.rs` does, where its `viper_port.rs` passed the ped's address to the
//! same function; and a release function read from a creation's leftovers is called only when it
//! lies in the title's image.

use std::time::Instant;

use super::{Engine, Natives, S, Work, call, me, mem, nat, place};

/// A vehicle whose model was asked for, spawned once [`place::MODEL_HOLD`] has passed.
pub(super) struct Held {
    key: u64,
    name: String,
    at: Instant,
}

/// A companion whose model is loading.
pub(super) struct Loading {
    hash: u64,
    since: Instant,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Class {
    Land,
    Boat,
    Aircraft { floats: bool },
}

#[repr(C, align(16))]
struct Float4([f32; 4]);

/// Room for what the title's functions fill or read (requests, callbacks, creation parameters),
/// aligned as its vector code may want.
#[repr(C, align(32))]
struct Block([u8; 0x800]);

impl Block {
    fn new() -> Block {
        Block([0; 0x800])
    }
    fn put(&mut self, at: usize, bytes: &[u8]) -> Result<(), String> {
        self.0.get_mut(at..at + bytes.len()).ok_or("a field lies past the room for it")?.copy_from_slice(bytes);
        Ok(())
    }
    fn u64_at(&self, at: usize) -> Option<u64> {
        self.0.get(at..at + 8).map(|b| u64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]))
    }
}

/// An aligned 4x4 matrix: right, forward, up and position rows, as VIper builds them.
#[repr(C, align(32))]
struct Matrix([[f32; 4]; 4]);

impl Matrix {
    fn at(at: [f32; 3], heading: f32) -> Matrix {
        let (s, c) = (heading.sin(), heading.cos());
        Matrix([[c, s, 0.0, 0.0], [-s, c, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [at[0], at[1], at[2], 0.0]])
    }
}

/// Distance a companion is set ahead of the player, a prop, how far a model to copy is looked for,
/// and Clear area's reach and most removed (GHST's numbers).
const COMPANION_DISTANCE: f32 = 3.0;
const PROP_DISTANCE: f32 = 2.0;
const COPY_RADIUS: f32 = 80.0;
const CLEAR_RADIUS: f32 = 60.0;
const MOST_VEHICLES: u32 = 30;
const MOST_PEOPLE: u32 = 10;

impl Engine {
    /// The player's ped, when there is one.
    pub(super) fn ped(&self) -> Result<usize, String> {
        let global = self.at(S::LocalPlayerPed).or_else(|_| self.player_ped.clone())?;
        mem::read_ptr(global).filter(|p| mem::plausible(*p)).ok_or_else(|| "there is no player (a loading screen, a menu or a cutscene?)".into())
    }

    /// An entity's place in the world, from its packed position.
    pub(super) fn position_of(&self, ent: usize) -> Option<[f32; 3]> {
        let e = self.entity.as_ref().ok()?;
        let b: [u8; 16] = mem::read_vec(ent + e.position, 16)?.try_into().ok()?;
        let p = place::unpack(&b, e.cell);
        p.iter().all(|c| c.is_finite() && c.abs() < 1.0e6).then_some(p)
    }

    fn heading_of(&self, ent: usize) -> Option<f32> {
        let e = self.entity.as_ref().ok()?;
        let b = mem::read_vec(ent + e.forward, 8)?;
        let x = f32::from_le_bytes([b[0], b[1], b[2], b[3]]);
        let y = f32::from_le_bytes([b[4], b[5], b[6], b[7]]);
        let h = place::heading(x, y);
        h.is_finite().then_some(h)
    }

    fn ahead_of(&self, ent: usize, metres: f32) -> Result<[f32; 3], String> {
        let at = self.position_of(ent).ok_or("the player's position did not read")?;
        let h = self.heading_of(ent).ok_or("the player's heading did not read")?;
        Ok(place::ahead(at, h, metres))
    }

    fn entity_id(&self, ent: usize) -> Option<u32> {
        mem::read_u32(ent + self.entity.as_ref().ok()?.id)
    }

    /// An entity's 64-bit model hash (its archetype's), 0 when it does not read.
    fn model_of(&self, ent: usize) -> u64 {
        let Ok(e) = self.entity.as_ref() else { return 0 };
        let arch = mem::read_ptr(ent + e.archetype).unwrap_or(0);
        if !mem::plausible(arch) {
            return 0;
        }
        mem::read_u64(arch + e.model).unwrap_or(0)
    }

    /// The live entries of the pool whose global is `site`.
    fn pool_live(&self, site: S) -> Result<Vec<usize>, String> {
        let l = self.pool.clone()?;
        let p = mem::read_ptr(self.at(site)?).filter(|p| mem::plausible(*p)).ok_or_else(|| format!("the title's {} is not there", site.name()))?;
        let storage = mem::read_ptr(p + l.storage).unwrap_or(0);
        let stride = mem::read_u32(p + l.stride).unwrap_or(0) as usize;
        let cap = (mem::read_u32(p + l.capacity).unwrap_or(0) as usize).min(1 << 14);
        let flags = mem::read_ptr(p + l.flags).unwrap_or(0);
        let mask = mem::read_u32(p + l.live_mask).unwrap_or(0);
        if !mem::plausible(storage) || stride == 0 || !mem::plausible(flags) {
            return Err(format!("the title's {} does not read", site.name()));
        }
        let flags = mem::read_vec(flags, 4 * cap).ok_or_else(|| format!("the slots of the title's {} do not read", site.name()))?;
        Ok(flags
            .chunks_exact(4)
            .enumerate()
            .filter(|(_, f)| mask & !u32::from_le_bytes([f[0], f[1], f[2], f[3]]) == 0)
            .map(|(i, _)| storage + stride * i)
            .collect())
    }

    /// The ground below `from`, where its collision is loaded.
    ///
    /// # Safety
    /// On the title's update thread.
    pub(super) unsafe fn ground_z(&self, from: [f32; 3]) -> Option<f32> {
        let f = self.at(S::GroundZ).ok()?;
        let pos = Float4([from[0], from[1], from[2], 0.0]);
        let mut z = 0.0f32;
        let mut normal = Float4([0.0; 4]);
        // SAFETY: the title's downward probe, found as GHST finds it, with VIper's arguments: an
        // aligned position in, a height and an aligned normal out, all alive through the call.
        let found = unsafe { std::mem::transmute::<usize, unsafe extern "system" fn(*const Float4, *mut f32, *mut Float4) -> bool>(f)(&pos, &mut z, &mut normal) };
        (found && z.is_finite()).then_some(z)
    }

    /// The terrain height map's height at (x, y), if it is loaded there.
    ///
    /// # Safety
    /// On the title's update thread.
    unsafe fn terrain(&self, x: f32, y: f32) -> Option<f32> {
        let f = self.at(S::HeightmapHeight).ok()?;
        // SAFETY: the title's function, found as GHST finds it: two floats in, one out.
        place::terrain(unsafe { std::mem::transmute::<usize, unsafe extern "system" fn(f32, f32) -> f32>(f)(x, y) })
    }

    /// Moves `ent` through its own position setter, when that is the entities' or the vehicles' one.
    ///
    /// # Safety
    /// On the title's update thread; `ent` is a live entity.
    unsafe fn set_position(&self, ent: usize, at: [f32; 3], warp: bool) -> Result<(), String> {
        let e = self.entity.clone()?;
        let slot = mem::read_ptr(ent).and_then(|vt| mem::read_ptr(vt + e.set_position)).ok_or("its position setter does not read")?;
        let known = [S::EntitySetPosition, S::VehicleSetPosition].map(|s| self.at(s).ok());
        if !known.contains(&Some(slot)) {
            return Err("its position setter is not one the trainer knows".into());
        }
        let v = Float4([at[0], at[1], at[2], 0.0]);
        // SAFETY: the entity's own setter, checked above against the two the data file names:
        // (entity, position, update the world, update the physics, warp).
        unsafe { std::mem::transmute::<usize, unsafe extern "system" fn(usize, *const Float4, u8, u8, u8)>(slot)(ent, &v, 1, 1, u8::from(warp)) };
        Ok(())
    }

    /// The title's own settling of a vehicle on its wheels on the ground.
    ///
    /// # Safety
    /// On the title's update thread; `veh` is a live vehicle.
    unsafe fn place_on_ground(&self, veh: usize) -> Result<(), String> {
        let f = self.at(S::VehiclePlaceOnGround)?;
        // SAFETY: the title's function, found as GHST finds it; it takes the vehicle.
        unsafe { std::mem::transmute::<usize, unsafe extern "system" fn(usize)>(f)(veh) };
        Ok(())
    }

    /// The vehicle the player is in (VIper's `ped_vehicle`: the ped's component by its entity id,
    /// its in-vehicle info, the vehicle by its id).
    ///
    /// # Safety
    /// On the title's update thread.
    unsafe fn my_vehicle(&self) -> Option<usize> {
        let l = self.ped_vehicle.as_ref().ok()?;
        let id = self.entity_id(self.ped().ok()?)?;
        let (comp, from_id) = (self.at(S::PedComponent51).ok()?, self.at(S::VehicleFromId).ok()?);
        // SAFETY: the title's lookup of a ped's component by entity id, found as GHST finds it.
        let c = unsafe { std::mem::transmute::<usize, unsafe extern "system" fn(u32) -> usize>(comp)(id) };
        if c == 0 {
            return None;
        }
        let info = mem::read_ptr(c + l.info).filter(|i| *i != 0)?;
        if mem::read_u8(info + l.flags)? & l.in_vehicle == 0 {
            return None;
        }
        let vid = mem::read_u32(info + l.vehicle_id)?;
        // SAFETY: the title's vehicle by entity id (generation-checked), found as GHST finds it.
        let v = unsafe { std::mem::transmute::<usize, unsafe extern "system" fn(u32) -> usize>(from_id)(vid) };
        mem::plausible(v).then_some(v)
    }

    /// The title's vehicle spawn: the function its vehicle cheats call with their model's key, read
    /// from their code through the cheat table. Every handler of that form must call the same
    /// function, inside the image, and there must be two or more of them.
    pub(super) fn spawn_function(&self) -> Result<usize, String> {
        let table = self.cheat_table.clone()?;
        let shape = self.spawn.as_ref().map_err(Clone::clone)?;
        let mut target = None;
        let mut seen = 0;
        for slot in 0..shape.cheats {
            let Some(handler) = mem::read_ptr(table + slot * 8).filter(|h| self.in_image(*h)) else { continue };
            let Some(code) = mem::read_vec(handler, shape.handler.len()) else { continue };
            if !shape.handler.matches(&code) {
                continue;
            }
            let Some(rel) = code.get(shape.call + 1..shape.call + 5).map(|b| i32::from_le_bytes([b[0], b[1], b[2], b[3]])) else { continue };
            let Some(to) = (handler + shape.call + 5).checked_add_signed(rel as isize) else { continue };
            if target.is_some_and(|t| t != to) {
                return Err("the title's vehicle cheats call different functions".into());
            }
            target = Some(to);
            seen += 1;
        }
        match target {
            Some(to) if seen >= 2 && self.in_image(to) => Ok(to),
            _ => Err(format!("the title's vehicle spawn was not found ({seen} cheats of its form)")),
        }
    }

    /// Whether a model is a boat (the title's own answer, or the data file's list), an aircraft (the
    /// data file's lists), or neither.
    ///
    /// # Safety
    /// On the title's update thread.
    unsafe fn class_of(&self, n: &dyn Natives, name: &str, key: u64) -> Class {
        let named = |list: &[String]| list.iter().any(|m| m == name);
        // SAFETY: forwarded; IS_THIS_MODEL_A_BOAT takes the model's key.
        let boat = named(&self.classes.boats) || unsafe { call(n, nat::IS_THIS_MODEL_A_BOAT, &[key]) }.is_ok_and(|r| r[0] & 0xFF != 0);
        if boat {
            Class::Boat
        } else if named(&self.classes.floating) {
            Class::Aircraft { floats: true }
        } else if named(&self.classes.aircraft) {
            Class::Aircraft { floats: false }
        } else {
            Class::Land
        }
    }

    /// Open water: its surface (x, y, height). Around `at` for a boat (nearest first, `None` when
    /// there is none within [`place::WATER_NEAR`]), or right at `at` with `only_here`.
    ///
    /// # Safety
    /// On the title's update thread.
    unsafe fn water_near(&self, n: &dyn Natives, at: [f32; 3], only_here: bool) -> Result<Option<[f32; 3]>, String> {
        let probes = if only_here { vec![[at[0], at[1]]] } else { place::water_probes(at) };
        for [x, y] in probes {
            let mut h = Float4([f32::NAN; 4]);
            let args = [u64::from(x.to_bits()) | (u64::from(y.to_bits()) << 32), u64::from(at[2].to_bits()), &raw mut h as usize as u64];
            // SAFETY: forwarded; the water's height as VIper asks it: a vector in two slots and an
            // aligned float out, alive through the call.
            let found = unsafe { call(n, nat::GET_WATER_HEIGHT_NO_WAVES, &args) }?[0] & 0xFF != 0;
            let water = found.then_some(h.0[0]);
            // SAFETY: forwarded; the probe down from above the water.
            let ground = water.and_then(|w| unsafe { self.ground_z([x, y, w + place::PROBE_ABOVE]) });
            if let Some(w) = place::open_water(water, ground) {
                return Ok(Some([x, y, w]));
            }
        }
        Ok(None)
    }

    /// The vehicles of model `key` in the vehicle pool: address, place and whether it is in the world.
    fn vehicles_of(&self, key: u64) -> Result<Vec<(usize, [f32; 3], bool)>, String> {
        let e = self.entity.clone()?;
        Ok(self
            .pool_live(S::VehiclePool)?
            .into_iter()
            .filter(|&v| self.model_of(v) == key)
            .filter_map(|v| {
                let in_world = mem::read_u32(v + e.world_slot).is_some_and(|s| s & e.slot_mask != e.slot_none);
                Some((v, self.position_of(v)?, in_world))
            })
            .collect())
    }

    /// Before the spawn: the vehicles of that model already there, so the new one is found and set
    /// down ([`Engine::keep_spawn`]). Why not, if it cannot be.
    fn watch_spawn(&self, key: u64, name: &str, water: Option<[f32; 3]>) -> Result<(), String> {
        if let Some(s) = [S::VehiclePool, S::VehiclePlaceOnGround].into_iter().find(|s| !self.has(*s)) {
            return Err(format!("the title's {} was not found", s.name()));
        }
        let before = self.vehicles_of(key)?.into_iter().map(|(v, _, _)| v).collect();
        self.state().watch = Some(place::SpawnWatch { key, name: name.to_owned(), before, since: Instant::now(), water });
        Ok(())
    }

    /// Spawn vehicle: the model asked for now, the vehicle made two seconds later ([`Engine::keep_held`]).
    ///
    /// # Safety
    /// On the title's update thread.
    pub(super) unsafe fn spawn(&self, n: &dyn Natives, model: &str) -> Result<String, String> {
        let name = model.trim().to_ascii_lowercase();
        if !place::model_name(&name) {
            return Err(format!("{model:?} is not a model's name"));
        }
        if let Some(why) = self.missing(Work::SpawnVehicle) {
            return Err(why);
        }
        self.spawn_function()?;
        self.ped()?;
        let key = place::model_key(&name);
        // SAFETY: forwarded; REQUEST_MODEL takes the model's key and a flag (as MandyMenu calls it).
        match unsafe { call(n, nat::REQUEST_MODEL, &[key, 1]) } {
            Ok(_) => {
                self.state().held = Some(Held { key, name: name.clone(), at: Instant::now() });
                Ok(format!("{name}: its model is asked for; spawned in {} s", place::MODEL_HOLD.as_secs()))
            }
            Err(why) => {
                tracing::info!(model = %name, %why, "cheats engine: the model was not asked for first; spawned at once");
                // SAFETY: forwarded.
                unsafe { self.spawn_now(n, key, &name) }
            }
        }
    }

    /// The spawn itself, as the title's vehicle cheats do it.
    ///
    /// # Safety
    /// On the title's update thread.
    unsafe fn spawn_now(&self, n: &dyn Natives, key: u64, name: &str) -> Result<String, String> {
        let ped = self.ped()?;
        let spawn = self.spawn_function()?;
        // SAFETY: forwarded.
        let class = unsafe { self.class_of(n, name, key) };
        let me = self.position_of(ped);
        let water = match (class, me) {
            (Class::Land | Class::Aircraft { floats: true }, _) | (Class::Aircraft { floats: false }, None) => None,
            (Class::Boat, None) => return Err(format!("{name} not spawned: your position did not read, so the water near you could not be checked.")),
            // SAFETY: forwarded.
            (Class::Boat, Some(me)) => match unsafe { self.water_near(n, me, false) } {
                Ok(Some(w)) => Some(w),
                Ok(None) => {
                    return Err(format!(
                        "{name} not spawned: there is no open water within {:.0} m of you. Go to the shore, a dock or onto the water, then try again.",
                        place::WATER_NEAR
                    ));
                }
                Err(why) => return Err(format!("{name} not spawned: the water near you could not be checked ({why}).")),
            },
            // SAFETY: forwarded.
            (Class::Aircraft { floats: false }, Some(me)) => match unsafe { self.water_near(n, me, true) } {
                Ok(Some(_)) => return Err(format!("{name} not spawned: you are on the water, and it would sink. Go ashore first (only floatplanes and the like float).")),
                Ok(None) => None,
                Err(why) => {
                    tracing::info!(model = name, %why, "cheats engine: the water under the player could not be checked; the aircraft is spawned anyway");
                    None
                }
            },
        };
        let placed = match (self.watch_spawn(key, name, water), water) {
            (Ok(()), Some(_)) => "it is set on the water when it shows up".to_owned(),
            (Ok(()), None) => "it is set on the ground when it shows up".to_owned(),
            (Err(why), Some(_)) => return Err(format!("{name} not spawned: it could not be moved onto the water ({why}).")),
            (Err(why), None) => format!("it is left where the title puts it ({why})"),
        };
        // SAFETY: what the title's own vehicle cheats do on this thread: their spawn with a model's key.
        unsafe { std::mem::transmute::<usize, unsafe extern "system" fn(u64)>(spawn)(key) };
        tracing::info!(model = name, key = format_args!("{key:#018x}"), class = ?class, "cheats engine: vehicle spawned");
        Ok(format!("{name} spawned; {placed}"))
    }

    /// A held spawn, once its model has had its time.
    ///
    /// # Safety
    /// On the title's update thread.
    pub(super) unsafe fn keep_held(&self, n: &dyn Natives, now: Instant, lines: &mut Vec<String>) {
        let held = {
            let mut state = self.state();
            match &state.held {
                Some(h) if now.saturating_duration_since(h.at) >= place::MODEL_HOLD => state.held.take(),
                _ => None,
            }
        };
        let Some(h) = held else { return };
        // SAFETY: forwarded.
        match unsafe { self.spawn_now(n, h.key, &h.name) } {
            Ok(line) => lines.push(line),
            Err(why) => lines.push(why),
        }
    }

    /// A spawn's step this update: its vehicle, once it is in the world near the player, on the
    /// ground (or on the water).
    ///
    /// # Safety
    /// On the title's update thread.
    pub(super) unsafe fn keep_spawn(&self, now: Instant, lines: &mut Vec<String>) {
        let Some(w) = self.state().watch.clone() else { return };
        let me = self.ped().ok().and_then(|p| self.position_of(p));
        let picked = match (self.vehicles_of(w.key), me) {
            (Ok(seen), Some(me)) => w.pick(&seen, me).map(|v| (v, me)),
            (Err(why), _) => {
                tracing::info!(model = %w.name, %why, "cheats engine: the spawned vehicle is not put on the ground");
                self.state().watch = None;
                return;
            }
            (_, None) => None,
        };
        let Some((veh, me)) = picked else {
            if w.expired(now) {
                tracing::info!(model = %w.name, "cheats engine: the spawned vehicle did not show up near the player; not put on the ground");
                self.state().watch = None;
            }
            return;
        };
        self.state().watch = None;
        if let Some([x, y, h]) = w.water {
            let on = [x, y, h + place::BOAT_ABOVE_WATER];
            // SAFETY: forwarded; `veh` is a live vehicle the pool holds this update.
            match unsafe { self.set_position(veh, on, true) } {
                Ok(()) => lines.push(format!("{} set on the water.", w.name)),
                Err(why) => lines.push(format!("{} was not moved onto the water: {why}.", w.name)),
            }
            return;
        }
        // SAFETY: forwarded; `veh` is a live vehicle the pool holds this update.
        unsafe {
            let _ = self.place_on_ground(veh);
            let Some(at) = self.position_of(veh) else { return };
            let (ground, from) = place::ground_for_spawn(self.ground_z([at[0], at[1], at[2] + 2.0]), self.terrain(at[0], at[1]), me[2]);
            let mut set_down = false;
            if at[2] - ground > place::STILL_IN_THE_AIR {
                let down = [at[0], at[1], ground + place::VEHICLE_ABOVE_GROUND];
                set_down = self.set_position(veh, down, true).is_ok() && self.place_on_ground(veh).is_ok();
            }
            tracing::info!(model = %w.name, height = at[2], ground, from, set_down, "cheats engine: the spawned vehicle put on its wheels");
        }
    }

    /// Give weapon: the item registry's record, then the player's inventory's own add, as a pickup
    /// gives one; then, when asked, drawn and dropped so it lies as a pickup.
    ///
    /// # Safety
    /// On the title's update thread.
    pub(super) unsafe fn weapon(&self, n: &dyn Natives, item: u32, ammo: u32, as_pickup: bool) -> Result<String, String> {
        if let Some(why) = self.missing(Work::Weapon) {
            return Err(why);
        }
        let inv = self.inventory.clone()?;
        let ped = self.ped()?;
        let registry = mem::read_ptr(self.at(S::ItemDefRegistry)?).unwrap_or(0);
        if registry == 0 {
            return Err("the title's item registry is not loaded".into());
        }
        let (find, get, add) = (self.at(S::ItemDefFind)?, self.at(S::InventoryGet)?, self.at(S::InvAddWeapon)?);
        // SAFETY: the title's record lookup, found as GHST finds it: (registry, item hash).
        let rec = unsafe { std::mem::transmute::<usize, unsafe extern "system" fn(usize, u32) -> usize>(find)(registry, item) };
        if rec == 0 || mem::read_u32(rec + inv.item_type) != Some(inv.weapon_type) {
            return Err(format!("the title has no weapon {item:#010x}"));
        }
        let id = self.entity_id(ped).ok_or("the player's id does not read")?;
        // SAFETY: the title's inventory by entity id, found as GHST finds it.
        let inventory = unsafe { std::mem::transmute::<usize, unsafe extern "system" fn(u32) -> usize>(get)(id) };
        if inventory == 0 {
            return Err("the player has no inventory".into());
        }
        if inv.request_size > 0x800 || inv.callback_size > 0x800 {
            return Err("the inventory's request is larger than the trainer makes room for".into());
        }
        let mut request = Block::new();
        request.put(inv.weapon_hash, &item.to_le_bytes())?;
        request.put(inv.reason, &inv.reason_pickup.to_le_bytes())?;
        request.put(inv.ammo, &ammo.min(i32::MAX as u32).to_le_bytes())?;
        request.put(inv.slot_hint, &inv.slot_none.to_le_bytes())?;
        let mut callback = Block::new();
        let mut transaction = 0u32;
        // SAFETY: the inventory's own add, found as GHST finds it, with VIper's arguments: the
        // inventory's query part, a transaction out, the request and an empty callback, all alive
        // through the call.
        unsafe {
            std::mem::transmute::<usize, unsafe extern "system" fn(usize, *mut u32, *const u8, *mut u8)>(add)(
                inventory + inv.query,
                &mut transaction,
                request.0.as_ptr(),
                callback.0.as_mut_ptr(),
            )
        };
        if transaction == 0 {
            return Err(format!("the inventory did not take {item:#010x} (already carried, or no slot for it)"));
        }
        let given = format!("weapon {item:#010x} given with {ammo} rounds");
        if !as_pickup {
            return Ok(given);
        }
        // SAFETY: forwarded; the player's handle, then SET_CURRENT_PED_WEAPON (ped, weapon, equip
        // now, and five more as GHST passes them) and DROP_PED_WEAPON (ped, two flags).
        unsafe {
            let me = me(n).map_err(|why| format!("{given}, but not dropped: {why}"))?;
            call(n, nat::SET_CURRENT_PED_WEAPON, &[me[0], me[1], u64::from(item), 1, 0, 0, 0, 0]).map_err(|why| format!("{given}, but not drawn to drop ({why})"))?;
            call(n, nat::DROP_PED_WEAPON, &[me[0], me[1], 0, 0]).map_err(|why| format!("{given}, but not dropped ({why})"))?;
        }
        Ok(format!("{given}; dropped as a pickup at your feet"))
    }

    /// Spawn companion: a ped of a nearby ped's model (else yours), loaded, then made 3 m ahead and
    /// facing you ([`Engine::keep_companion`] finishes it).
    ///
    /// # Safety
    /// On the title's update thread.
    pub(super) unsafe fn start_companion(&self, n: &dyn Natives) -> Result<String, String> {
        if let Some(why) = self.missing(Work::Companion) {
            return Err(why);
        }
        let me = self.ped()?;
        let at = self.ahead_of(me, COMPANION_DISTANCE)?;
        let hash = match self.nearest_of(S::PedPool, at, COPY_RADIUS, Some(me)).map(|p| self.model_of(p)) {
            Some(h) if h != 0 => h,
            _ => Some(self.model_of(me)).filter(|h| *h != 0).ok_or("no model to copy: stand near someone")?,
        };
        self.state().companion = Some(Loading { hash, since: Instant::now() });
        // SAFETY: forwarded.
        match unsafe { self.step_companion(n, Instant::now()) } {
            Some(done) => done,
            None => Ok(format!("Companion: model {hash:#x} is loading.")),
        }
    }

    /// A waiting companion, each update.
    ///
    /// # Safety
    /// On the title's update thread.
    pub(super) unsafe fn keep_companion(&self, n: &dyn Natives, now: Instant, lines: &mut Vec<String>) {
        // SAFETY: forwarded.
        if let Some(done) = unsafe { self.step_companion(n, now) } {
            lines.push(done.unwrap_or_else(|why| why));
        }
    }

    /// A companion's step: its model asked for until it is loaded (5 s at most), then made; `None`
    /// while it waits (or when none does).
    ///
    /// # Safety
    /// On the title's update thread.
    unsafe fn step_companion(&self, n: &dyn Natives, now: Instant) -> Option<Result<String, String>> {
        let (hash, since) = self.state().companion.as_ref().map(|l| (l.hash, l.since))?;
        // SAFETY: forwarded; REQUEST_MODEL (hash, flag) and HAS_MODEL_LOADED (hash), as VIper asks.
        let loaded = unsafe { call(n, nat::REQUEST_MODEL, &[hash, 1]).and_then(|_| call(n, nat::HAS_MODEL_LOADED, &[hash])) };
        let result = match loaded {
            Err(why) => Err(format!("Companion not spawned: {why}.")),
            Ok(r) if r[0] & 0xFF == 0 => {
                if now.saturating_duration_since(since) < place::MODEL_WAIT {
                    return None;
                }
                Err(format!("Companion not spawned: model {hash:#x} did not load in {} s.", place::MODEL_WAIT.as_secs()))
            }
            // SAFETY: forwarded.
            Ok(_) => unsafe { self.make_companion(hash) },
        };
        self.state().companion = None;
        // SAFETY: forwarded; the model is no longer needed by us.
        let _ = unsafe { call(n, nat::SET_MODEL_AS_NO_LONGER_NEEDED, &[hash]) };
        Some(result)
    }

    /// # Safety
    /// On the title's update thread; the model is loaded.
    unsafe fn make_companion(&self, hash: u64) -> Result<String, String> {
        let a = self.archetype.clone()?;
        // SAFETY: forwarded.
        let (id, kind) = unsafe { self.lookup_model(hash) }?;
        if kind != a.type_ped {
            return Err("Companion not spawned: that model is not a person.".into());
        }
        // SAFETY: forwarded.
        if !unsafe { self.model_id_loaded(id) }? {
            return Err("Companion not spawned: the model is not in memory.".into());
        }
        let me = self.ped()?;
        let at = self.ahead_of(me, COMPANION_DISTANCE)?;
        let heading = self.heading_of(me).ok_or("the player's heading did not read")? + std::f32::consts::PI;
        // SAFETY: forwarded.
        let ped = unsafe { self.create_ped(id, at, heading) }?;
        tracing::info!(model = format_args!("{hash:#x}"), ped = format_args!("{ped:#x}"), "cheats engine: companion made");
        Ok(format!("Companion spawned ({hash:#x})."))
    }

    /// A model's id and kind (ped, vehicle, other) from its hash.
    ///
    /// # Safety
    /// On the title's update thread.
    unsafe fn lookup_model(&self, hash: u64) -> Result<(u32, u8), String> {
        let a = self.archetype.clone()?;
        let f = self.at(S::GetArchetypeFromHash)?;
        let mut id = a.invalid_model_id;
        // SAFETY: the title's archetype lookup, found as GHST finds it: (hash, id out, 0).
        let arch = unsafe { std::mem::transmute::<usize, unsafe extern "system" fn(u64, *mut u32, u8) -> usize>(f)(hash, &raw mut id, 0) };
        if arch == 0 || id & a.invalid_model_id == a.invalid_model_id {
            return Err("the title does not know that model".into());
        }
        let kind = mem::read_u8(arch + a.model_type).map_or(0, |b| b & a.model_type_mask);
        Ok((id, kind))
    }

    /// # Safety
    /// On the title's update thread.
    unsafe fn model_id_loaded(&self, id: u32) -> Result<bool, String> {
        let f = self.at(S::HasModelLoaded)?;
        // SAFETY: the title's own check, found as GHST finds it: a model id in, a bool out.
        Ok(unsafe { std::mem::transmute::<usize, unsafe extern "system" fn(u32) -> u8>(f)(id) } != 0)
    }

    /// A ped of model `id` at `at`, facing `heading`, made as VIper makes one.
    ///
    /// # Safety
    /// On the title's update thread; the model is loaded.
    unsafe fn create_ped(&self, id: u32, at: [f32; 3], heading: f32) -> Result<usize, String> {
        let p = self.ped_params.clone()?;
        if !at.iter().all(|c| c.is_finite()) || !heading.is_finite() {
            return Err("the place to make it at is not a number".into());
        }
        if p.size > 0x800 {
            return Err("the creation parameters are larger than the trainer makes room for".into());
        }
        let (init, create, post, release) = (self.at(S::PedParamsInit)?, self.at(S::CreatePedFromParams)?, self.at(S::PedPostCreate)?, self.at(S::StreamingRefRelease)?);
        let (s, c) = (heading.sin(), heading.cos());
        // VIper's basis: right (c, s, 0), forward (-s, c, 0), up (0, 0, 1), then the place.
        let m = Matrix([[c, s, 0.0, 0.0], [-s, c, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [at[0], at[1], at[2], 0.0]]);
        let mut params = Block::new();
        // SAFETY: the title's parameter set-up, found as GHST finds it: (parameters, model id, matrix),
        // all alive through the call; the room is larger than the size the data file gives.
        unsafe { std::mem::transmute::<usize, unsafe extern "system" fn(*mut u8, *const u32, *const Matrix)>(init)(params.0.as_mut_ptr(), &id, &m) };
        params.put(p.kind, &p.kind_value.to_le_bytes())?;
        params.put(p.source, &p.source_value.to_le_bytes())?;
        params.put(p.entity_type, &p.entity_type_value.to_le_bytes())?;
        params.put(p.flag_60, &[p.flag_60_value])?;
        params.put(p.flag_64, &[p.flag_64_value])?;
        params.put(p.flag_69, &[p.flag_69_value])?;
        // SAFETY: the title's creation from those parameters, found as GHST finds it.
        let ped = unsafe { std::mem::transmute::<usize, unsafe extern "system" fn(*mut u8) -> usize>(create)(params.0.as_mut_ptr()) };
        if mem::plausible(ped) {
            // SAFETY: the title's after-creation step for a script's ped: (ped, 0, false), as VIper.
            unsafe { std::mem::transmute::<usize, unsafe extern "system" fn(usize, i32, u8)>(post)(ped, 0, 0) };
        }
        // What creation left in the parameters is let go of, as VIper does.
        let reference = params.u64_at(p.reference).and_then(|r| usize::try_from(r).ok()).unwrap_or(0);
        if mem::plausible(reference) {
            let slot = params.0.as_mut_ptr() as usize + p.reference;
            // SAFETY: the title's release of a streaming reference: (object, where it is kept).
            unsafe { std::mem::transmute::<usize, unsafe extern "system" fn(usize, usize)>(release)(reference, slot) };
        }
        params.put(p.reference, &0u64.to_le_bytes())?;
        let obj = params.u64_at(p.release_obj).and_then(|o| usize::try_from(o).ok()).unwrap_or(0);
        if mem::plausible(obj)
            && let Some(vt) = mem::read_ptr(obj).filter(|v| mem::plausible(*v))
            && let Some(rel) = mem::read_ptr(vt + p.release_obj_slot).filter(|r| self.in_image(*r))
        {
            // SAFETY: the object's own release, read from its table and checked to be the title's code.
            unsafe { std::mem::transmute::<usize, unsafe extern "system" fn(usize)>(rel)(obj) };
        }
        mem::plausible(ped).then_some(ped).ok_or_else(|| "the title refused to make it (too many people, or the model is not loaded)".into())
    }

    /// The nearest live entry of a pool within `radius` of `at`.
    fn nearest_of(&self, pool: S, at: [f32; 3], radius: f32, skip: Option<usize>) -> Option<usize> {
        self.pool_live(pool)
            .ok()?
            .into_iter()
            .filter(|e| skip != Some(*e))
            .filter_map(|e| Some((e, place::distance(self.position_of(e)?, at))))
            .filter(|(_, d)| *d <= radius)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(e, _)| e)
    }

    /// Spawn prop: a copy of the nearest prop (one with a model and something to draw), 2 m ahead,
    /// on the ground.
    ///
    /// # Safety
    /// On the title's update thread.
    pub(super) unsafe fn place_prop(&self) -> Result<String, String> {
        if let Some(why) = self.missing(Work::Prop) {
            return Err(why);
        }
        let (e, a) = (self.entity.clone()?, self.archetype.clone()?);
        let me = self.ped()?;
        let at = self.ahead_of(me, PROP_DISTANCE)?;
        let near = self
            .pool_live(S::ObjectPool)?
            .into_iter()
            .filter(|&o| self.model_of(o) != 0 && mem::read_ptr(o + e.drawable).is_some_and(|d| d != 0))
            .filter_map(|o| Some((o, place::distance(self.position_of(o)?, at))))
            .filter(|(_, d)| *d <= COPY_RADIUS)
            .min_by(|x, y| x.1.total_cmp(&y.1))
            .map(|(o, _)| o)
            .ok_or("no prop nearby to copy: stand near one")?;
        let hash = self.model_of(near);
        // SAFETY: forwarded.
        if let Ok((_, kind)) = unsafe { self.lookup_model(hash) }
            && (kind == a.type_ped || kind == a.type_vehicle)
        {
            return Err("that model is a person or a vehicle, not a prop".into());
        }
        let heading = self.heading_of(me).ok_or("the player's heading did not read")?;
        // SAFETY: forwarded.
        let z = unsafe { self.ground_z([at[0], at[1], at[2] + 2.0]).or_else(|| self.terrain(at[0], at[1])) }.unwrap_or(at[2]);
        let at = [at[0], at[1], z];
        let owner = mem::read_u32(self.at(S::ScriptOwnerDefault)?).unwrap_or(0);
        let m = Matrix::at(at, heading);
        let create = self.at(S::ObjectCreateAt)?;
        // SAFETY: the title's object creation, found as GHST finds it: (model hash, aligned matrix,
        // enabled, owner).
        let obj = unsafe { std::mem::transmute::<usize, unsafe extern "system" fn(u64, *const Matrix, u32, u32) -> usize>(create)(hash, &m, 1, owner) };
        if !mem::plausible(obj) {
            return Err("the title refused to make it (too many objects, or an unknown model)".into());
        }
        tracing::info!(model = format_args!("{hash:#x}"), "cheats engine: prop placed");
        Ok(format!("Prop placed ({hash:#x})."))
    }

    /// Whether an entity is the world's own (an ambient population type and no script owns it).
    ///
    /// # Safety
    /// On the title's update thread; `ent` is a live entity.
    unsafe fn is_ambient(&self, ent: usize) -> bool {
        let (Ok(e), Ok(owner)) = (self.entity.as_ref(), self.at(S::EntityScriptOwner)) else { return false };
        let pop = (mem::read_u32(ent + e.population).unwrap_or(0) >> e.population_shift) & e.population_mask;
        if !(e.ambient_min..=e.ambient_max).contains(&pop) {
            return false;
        }
        // SAFETY: the title's lookup of an entity's script owner, found as GHST finds it.
        unsafe { std::mem::transmute::<usize, unsafe extern "system" fn(usize) -> usize>(owner)(ent) == 0 }
    }

    /// Clear area: the ambient vehicles (none with someone the story put in it, never the player's)
    /// and people within 60 m taken out by the title's own deletes, 30 and 10 at most.
    ///
    /// # Safety
    /// On the title's update thread.
    pub(super) unsafe fn clear(&self) -> Result<String, String> {
        if let Some(why) = self.missing(Work::ClearArea) {
            return Err(why);
        }
        let player = self.ped()?;
        let center = self.position_of(player).ok_or("the player's position did not read")?;
        // SAFETY: forwarded.
        let keep = unsafe { self.my_vehicle() }.unwrap_or(0);
        let near = |e: usize| self.position_of(e).is_some_and(|p| place::distance(p, center) <= CLEAR_RADIUS);
        let (delete_vehicle, occupied, deletable, delete_ped) = (self.at(S::VehicleDelete)?, self.at(S::VehicleNonrandomOccupant)?, self.at(S::PedCanBeDeleted)?, self.at(S::PedDelete)?);
        // SAFETY (for the four): the title's functions, found as GHST finds them, with VIper's
        // arguments: a vehicle and 0; an entity id; a ped and six zero flags; a ped and 0.
        let (delete_vehicle, occupied, deletable, delete_ped) = unsafe {
            (
                std::mem::transmute::<usize, unsafe extern "system" fn(usize, u32)>(delete_vehicle),
                std::mem::transmute::<usize, unsafe extern "system" fn(u32) -> bool>(occupied),
                std::mem::transmute::<usize, unsafe extern "system" fn(usize, u8, u8, u8, u8, u8, u8) -> bool>(deletable),
                std::mem::transmute::<usize, unsafe extern "system" fn(usize, u8)>(delete_ped),
            )
        };
        let (mut vehicles, mut people) = (0u32, 0u32);
        for v in self.pool_live(S::VehiclePool)? {
            if vehicles >= MOST_VEHICLES {
                break;
            }
            let Some(id) = self.entity_id(v) else { continue };
            // SAFETY: a live vehicle of the pool this update, and the functions above.
            if v != keep && near(v) && unsafe { self.is_ambient(v) && !occupied(id) } {
                // SAFETY: as above.
                unsafe { delete_vehicle(v, 0) };
                vehicles += 1;
            }
        }
        for p in self.pool_live(S::PedPool)? {
            if people >= MOST_PEOPLE {
                break;
            }
            // SAFETY: a live ped of the pool this update, and the functions above.
            if p != player && near(p) && unsafe { self.is_ambient(p) && deletable(p, 0, 0, 0, 0, 0, 0) } {
                // SAFETY: as above.
                unsafe { delete_ped(p, 0) };
                people += 1;
            }
        }
        Ok(format!("Cleared {vehicles} vehicles and {people} people within {CLEAR_RADIUS:.0} m."))
    }
}
