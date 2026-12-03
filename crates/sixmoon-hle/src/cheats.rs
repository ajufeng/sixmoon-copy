//! The Cheats tab's cheats, done by the title's own script natives on the title's thread.
//!
//! A native is a handler that takes one call context: its arguments as 8-byte slots, a
//! pointer its results are written through, and the count of arguments. Every handler begins
//! by checking that count (`cmp dword [rcx + 10h], 0`) and jumps on a negative one to an error
//! block that stores the native's own 64-bit hash where the result goes. So the hash names the
//! handler: [`scan`] reads it from each one and keeps the start of the function it lies in
//! (from the image's unwind table). No address and no byte of the title is kept here: the
//! handlers are found by that shape in the running image, and the hashes are the community's
//! native database's (by modpapi, CC BY 4.0).
//!
//! The shape, the call context and which native each cheat calls (with its argument slots: an
//! entity reference and a vector take two slots each) follow GHST Trainer (yrndeen/
//! ghst-trainer, GPL-3.0-or-later: its natives scan and `crates/ghst-trainer/src/game_actions/
//! {nat,more,fixes}.rs`), itself after kylepelham/El1xr's and Mandy's. GHST
//! runs them from the title's cheat-input function; here they run when the title asks for its
//! pads' reading (`modules::gameinput`), on the same thread of its update, which needs no
//! change to its code.
//!
//! Achievements and saves: `sixmoon_gpu::cheats` (a cheat used stops them for the run).

#[cfg(windows)]
pub use imp::frame;

/// A mod DLL was loaded in this run: achievements are not kept (`sixmoon_gpu::cheats`).
pub fn mod_loaded(name: &str) {
    sixmoon_gpu::cheats::mod_loaded(name);
}

/// `cmp dword [rcx + 10h], 0`: a handler's check of its argument count.
const COUNT_CHECK: [u8; 4] = [0x83, 0x79, 0x10, 0x00];

/// How far into its function a handler's count check may lie.
const MOST_BEFORE: u32 = 0x20;

/// The natives a scan found: (hash, offset of the handler in the image), sorted by hash; a
/// hash found at two handlers names neither.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Natives {
    list: Vec<(u64, u32)>,
    repeated: usize,
}

impl Natives {
    fn find(&self, hash: u64) -> Option<u32> {
        self.list.binary_search_by_key(&hash, |e| e.0).ok().map(|i| self.list[i].1)
    }
}

/// The hash an error block at the start of `block` stores: `mov rax, [r]` (r not rsp or rbp,
/// no displacement), `mov r2, imm64`, `mov [rax], r2`.
fn error_hash(block: &[u8]) -> Option<u64> {
    let b = block.get(..16)?;
    let load = b[..2] == [0x48, 0x8B] && b[2] & 0xF8 == 0 && !matches!(b[2], 4 | 5);
    let movabs = b[3] == 0x48 && (0xB8..=0xBF).contains(&b[4]);
    let store = b[13..15] == [0x48, 0x89] && b[15] & 0xC7 == 0 && b[15] >> 3 == b[4] - 0xB8;
    (load && movabs && store).then(|| u64::from_le_bytes(b[5..13].try_into().unwrap_or_default()))
}

/// Where the `js` in the ten bytes after a count check at `at` jumps to, if one is there.
fn error_target(code: &[u8], at: usize) -> Option<usize> {
    let tail = code.get(at + 4..at + 14)?;
    for k in 0..tail.len() {
        if tail[k] == 0x78 {
            let rel = *tail.get(k + 1)? as i8;
            return (at + 4 + k + 2).checked_add_signed(rel as isize);
        }
        if tail[k] == 0x0F && tail.get(k + 1) == Some(&0x88) {
            let rel = i32::from_le_bytes(tail.get(k + 2..k + 6)?.try_into().ok()?);
            return (at + 4 + k + 6).checked_add_signed(rel as isize);
        }
    }
    None
}

/// The functions of an unwind table (`.pdata`: begin, end and unwind data, 12 bytes each) as
/// (begin, end) RVAs, sorted by begin.
fn functions_of(pdata: &[u8]) -> Vec<(u32, u32)> {
    let mut functions: Vec<(u32, u32)> = pdata
        .chunks_exact(12)
        .map(|e| (u32::from_le_bytes([e[0], e[1], e[2], e[3]]), u32::from_le_bytes([e[4], e[5], e[6], e[7]])))
        .filter(|&(begin, end)| begin < end)
        .collect();
    functions.sort_unstable();
    functions
}

/// The start of the function of `functions` that holds `rva`.
fn function_start(functions: &[(u32, u32)], rva: u32) -> Option<u32> {
    let i = functions.partition_point(|f| f.0 <= rva).checked_sub(1)?;
    let (begin, end) = functions[i];
    (rva < end).then_some(begin)
}

/// The natives of an image whose executable sections are `code` (offset in the image, bytes)
/// and whose unwind table gives `functions`.
fn scan(code: &[(usize, &[u8])], functions: &[(u32, u32)]) -> Natives {
    let mut found: Vec<(u64, u32)> = Vec::new();
    for &(start, bytes) in code {
        let mut from = 0;
        while let Some(k) = bytes.get(from..).and_then(|rest| rest.windows(4).position(|w| w == COUNT_CHECK)) {
            let at = from + k;
            from = at + 1;
            let Some(hash) = error_target(bytes, at).and_then(|t| bytes.get(t..)).and_then(error_hash) else { continue };
            let Ok(rva) = u32::try_from(start + at) else { continue };
            if let Some(begin) = function_start(functions, rva).filter(|&begin| rva - begin <= MOST_BEFORE) {
                found.push((hash, begin));
            }
        }
    }
    found.sort_unstable();
    found.dedup();
    let mut natives = Natives::default();
    for group in found.chunk_by(|a, b| a.0 == b.0) {
        match group {
            [one] => natives.list.push(*one),
            _ => natives.repeated += 1,
        }
    }
    natives
}

/// A native: its name (for the log), its hash and how many argument slots it takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct N {
    name: &'static str,
    hash: u64,
    slots: usize,
}

macro_rules! natives {
    ($($id:ident = $hash:literal, $slots:literal;)*) => {
        #[allow(non_upper_case_globals, dead_code)]
        mod n {
            use super::N;
            $(pub const $id: N = N { name: stringify!($id), hash: $hash, slots: $slots };)*
        }
    };
}

// Each hash and slot count as GHST's `nat.rs` gives them (its copy of the native
// database, `data/natives-1794606036.json`).
natives! {
    PLAYER_PED_ID = 0x6471_F11F_F69D_8A77, 0;
    GET_ENTITY_HEALTH = 0x158C_3F08_7DC9_7878, 2;
    GET_ENTITY_MAX_HEALTH = 0x92E8_F3C3_EA28_A89F, 3;
    SET_ENTITY_HEALTH = 0x7420_54EA_53D8_9812, 7;
    VI_GET_PED_VITAL_MAX = 0x9B2B_5774_6024_69A3, 3;
    VI_SET_PED_VITAL = 0xC335_7AF4_A6E5_DEC9, 4;
    GET_PLAYER_WANTED_LEVEL = 0xF674_0262_543A_CD06, 2;
    CLEAR_PLAYER_WANTED_LEVEL = 0x6D73_8559_B1B4_6693, 2;
    SET_MAX_WANTED_LEVEL = 0x11DC_91E6_D75B_42D3, 1;
    VI_RAISE_PLAYER_WANTED_LEVEL = 0x88C9_7E5E_37D8_2C5F, 3;
    SET_PED_CAN_RAGDOLL = 0xA95A_B1D5_4ED7_C88F, 3;
    SET_PED_INFINITE_AMMO_CLIP = 0x4943_58BE_0455_E1F9, 3;
    SET_PED_MOVE_RATE_OVERRIDE = 0x5AF5_C62E_F7A4_07F0, 3;
    SET_TIME_SCALE = 0xAF7A_B7A9_697D_509F, 1;
    SET_VEHICLE_FORWARD_SPEED = 0x60ED_0918_0606_D50B, 4;
    GET_ENTITY_SPEED = 0x5ACC_207E_0494_5AEF, 2;
    GET_ENTITY_ROTATION = 0x3CD3_4B70_1F63_5079, 3;
    SET_ENTITY_ROTATION = 0x0121_BBE1_6337_CEB2, 6;
    SET_VEHICLE_FIXED = 0x562E_51A9_867E_ED7D, 2;
    SET_VEHICLE_ENGINE_HEALTH = 0x74B9_AB10_7423_A466, 3;
    SET_VEHICLE_BODY_HEALTH = 0x0D73_985F_AA33_551B, 3;
    SET_VEHICLE_PETROL_TANK_HEALTH = 0x1C41_36B3_954D_6E71, 3;
    SET_VEHICLE_DIRT_LEVEL = 0x116E_A2F5_8A73_CB9F, 3;
    GET_VEHICLE_PED_IS_USING = 0xE5D1_5782_9F6B_52FE, 3;
    SET_ENTITY_VISIBLE = 0x37B2_7ED0_E86B_4B03, 3;
    SET_POLICE_IGNORE_PLAYER = 0x3CDC_5451_252F_7504, 3;
    SET_EVERYONE_IGNORE_PLAYER = 0x76DA_47AD_CB9C_F589, 3;
    SET_PED_MAX_TIME_UNDERWATER = 0xD726_1ADD_945B_D73A, 3;
    GET_OFFSET_FROM_ENTITY_IN_WORLD_COORDS = 0x4F1E_D7B7_E766_0CD7, 4;
    SET_ENTITY_COORDS = 0xF9F5_FD94_F97B_C258, 9;
    GIVE_WEAPON_COLLECTION_TO_PED = 0x338D_A2FB_7665_FB50, 4;
    SET_VEHICLE_TYRES_CAN_BURST = 0xCAEF_901A_142F_5B16, 3;
    SET_VEHICLE_CAN_BE_VISIBLY_DAMAGED = 0x17EE_ABE3_B407_ECE5, 3;
    SET_ENTITY_CAN_BE_DAMAGED = 0x46F1_79E0_F2F9_2ADD, 3;
    SET_ENTITY_INVINCIBLE = 0x3BD9_0347_5A3C_78C9, 3;
    SET_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME = 0x03D8_4ECC_9F9C_8B14, 1;
    SET_RANDOM_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME = 0x6F1E_15F3_E06E_2BBB, 1;
    SET_PARKED_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME = 0xC729_E2B5_0120_5689, 1;
    SET_PED_DENSITY_MULTIPLIER_THIS_FRAME = 0x20E1_0293_D13A_DD21, 1;
    SET_SCENARIO_PED_DENSITY_MULTIPLIER_THIS_FRAME = 0x5E3F_C767_85AA_9EBC, 1;
    SET_CLOCK_TIME = 0x04D2_1127_C5AD_3A60, 4;
}

/// A float in a slot.
fn f(v: f32) -> u64 {
    u64::from(v.to_bits())
}

/// A vector as two slots (four packed floats).
fn v3(v: [f32; 3]) -> [u64; 2] {
    let [x, y, z] = v.map(f32::to_bits);
    [u64::from(x) | u64::from(y) << 32, u64::from(z)]
}

/// A vector out of a native's result slots.
fn out_v3(r: &[u64; 4]) -> [f32; 3] {
    [r[0] as u32, (r[0] >> 32) as u32, r[1] as u32].map(f32::from_bits)
}

fn out_f(r: &[u64; 4]) -> f32 {
    f32::from_bits(r[0] as u32)
}

fn out_i(r: &[u64; 4]) -> i32 {
    r[0] as u32 as i32
}

/// Jenkins one-at-a-time of the lower-cased name: the title's hash of names.
fn joaat(name: &str) -> u32 {
    let mut h = 0u32;
    for c in name.to_ascii_lowercase().bytes() {
        h = h.wrapping_add(u32::from(c));
        h = h.wrapping_add(h << 10);
        h ^= h >> 6;
    }
    h = h.wrapping_add(h << 3);
    h ^= h >> 11;
    h.wrapping_add(h << 15)
}

/// The game's own cheat weapon sets (its loadout names).
const WEAPON_SETS: [&str; 4] = [
    "LOADOUT_CHEAT_BASIC_WEAPONS",
    "LOADOUT_CHEAT_GUNSLINGER_WEAPONS",
    "LOADOUT_CHEAT_HEAVY_WEAPONS",
    "LOADOUT_CHEAT_STEALTH_WEAPONS",
];

/// The most stars the game gives (Never wanted off puts it back).
const MOST_STARS: u64 = 6;
/// GHST's (VIper's) numbers.
const FAST_RUN: f32 = 1.5;
const SLOW: f32 = 0.3;
const BOOST_SPEED: f32 = 50.0;

#[cfg(windows)]
mod imp {
    use std::sync::{Mutex, OnceLock};
    use std::time::{Duration, Instant};

    use sixmoon_gpu::cheats::{self, Cheat, Kind, LIST, Note};

    use super::{N, Natives, n};

    /// The argument and result slots a call gets (16-byte aligned: a vector is four packed
    /// floats in two slots, which a handler may move with aligned loads and stores).
    const SLOTS: usize = 32;

    #[repr(C)]
    struct CallContext {
        args: *mut u64,
        ret: *mut u64,
        count: i32,
        rest: [u32; 23],
    }

    #[repr(C, align(16))]
    struct Slots([u64; SLOTS]);

    /// Calls the native handler at `entry` with `args`; its first four result slots.
    ///
    /// # Safety
    /// `entry` is a native handler of the title, called on its update thread with the
    /// arguments that native takes.
    unsafe fn call_native(entry: usize, args: &[u64]) -> [u64; 4] {
        let mut slots = Slots([0; SLOTS]);
        let n = args.len().min(SLOTS);
        slots.0[..n].copy_from_slice(&args[..n]);
        let mut ret = Slots([0; SLOTS]);
        let mut context = CallContext { args: slots.0.as_mut_ptr(), ret: ret.0.as_mut_ptr(), count: n as i32, rest: [0; 23] };
        // SAFETY: the caller's contract: a handler, which takes one call context.
        let handler: unsafe extern "win64" fn(*mut CallContext) = unsafe { std::mem::transmute(entry) };
        // SAFETY: as above; the context and its slots live through the call.
        unsafe { handler(&mut context) };
        [ret.0[0], ret.0[1], ret.0[2], ret.0[3]]
    }

    /// The title's image (of the loader's `sixmoon-image-*` modules, the one with the most
    /// natives) and its natives.
    struct Game {
        base: usize,
        natives: Natives,
    }

    /// The scan, once, on a thread of its own (a second or so over the title's code).
    fn game() -> Option<&'static Game> {
        static GAME: OnceLock<Option<Game>> = OnceLock::new();
        static STARTED: std::sync::Once = std::sync::Once::new();
        STARTED.call_once(|| {
            let _ = std::thread::Builder::new().name("sixmoon-cheats-scan".into()).spawn(|| {
                let found = find_game();
                match &found {
                    Some(g) => tracing::info!(base = format_args!("{:#x}", g.base), natives = g.natives.list.len(), repeated = g.natives.repeated, "cheats: the title's natives found"),
                    None => tracing::warn!("cheats: no image of the title holds natives; the cheats do nothing"),
                }
                let _ = GAME.set(found);
            });
        });
        GAME.get().and_then(Option::as_ref)
    }

    fn scan_done() -> bool {
        game().is_some() || SCAN_FAILED.load(std::sync::atomic::Ordering::Relaxed)
    }

    static SCAN_FAILED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

    fn find_game() -> Option<Game> {
        use windows_sys::Win32::System::ProcessStatus::{K32EnumProcessModules, K32GetModuleBaseNameW};
        use windows_sys::Win32::System::Threading::GetCurrentProcess;
        let mut modules = vec![std::ptr::null_mut(); 1024];
        let mut needed = 0u32;
        // SAFETY: our own process; the array and its size in bytes.
        let ok = unsafe { K32EnumProcessModules(GetCurrentProcess(), modules.as_mut_ptr(), (modules.len() * size_of::<usize>()) as u32, &mut needed) };
        if ok == 0 {
            SCAN_FAILED.store(true, std::sync::atomic::Ordering::Relaxed);
            return None;
        }
        modules.truncate((needed as usize / size_of::<usize>()).min(modules.len()));
        let mut best: Option<Game> = None;
        for m in modules {
            let mut name = [0u16; 260];
            // SAFETY: a module of our process and a buffer of its length.
            let len = unsafe { K32GetModuleBaseNameW(GetCurrentProcess(), m, name.as_mut_ptr(), name.len() as u32) } as usize;
            let name = String::from_utf16_lossy(&name[..len.min(name.len())]).to_ascii_lowercase();
            if !name.starts_with("sixmoon-image-") {
                continue;
            }
            let base = m as usize;
            // SAFETY: a mapped image of the loader's; its headers and sections are readable and
            // nothing writes its code now.
            let natives = unsafe { natives_of(base) };
            tracing::info!(name, natives = natives.list.len(), "cheats: an image of the title looked at");
            if natives.list.len() > best.as_ref().map_or(0, |b| b.natives.list.len()) {
                best = Some(Game { base, natives });
            }
        }
        if best.is_none() {
            SCAN_FAILED.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        best
    }

    /// The natives of the image mapped at `base`, from its headers' sections.
    ///
    /// # Safety
    /// `base` is a mapped 64-bit image whose sections are readable.
    unsafe fn natives_of(base: usize) -> Natives {
        // SAFETY: the caller's: the image's first page holds its headers.
        let head = unsafe { std::slice::from_raw_parts(base as *const u8, 0x1000) };
        let u16_at = |at: usize| head.get(at..at + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
        let u32_at = |at: usize| head.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
        let Some(nt) = u32_at(0x3C).map(|v| v as usize) else { return Natives::default() };
        if head.get(..2) != Some(b"MZ") || head.get(nt..nt + 4) != Some(b"PE\0\0") {
            return Natives::default();
        }
        let file = nt + 4;
        let (Some(count), Some(optional_size), Some(size)) = (u16_at(file + 2), u16_at(file + 16), u32_at(file + 20 + 56)) else {
            return Natives::default();
        };
        let table = file + 20 + usize::from(optional_size);
        let mut code = Vec::new();
        let mut pdata: &[u8] = &[];
        for i in 0..usize::from(count) {
            let s = table + i * 40;
            let (Some(raw), Some(len), Some(rva), Some(flags)) = (head.get(s..s + 8), u32_at(s + 8), u32_at(s + 12), u32_at(s + 36)) else { break };
            if u64::from(rva) + u64::from(len) > u64::from(size) {
                continue;
            }
            // SAFETY: a section of the mapped image (inside its size), readable.
            let bytes = unsafe { std::slice::from_raw_parts((base + rva as usize) as *const u8, len as usize) };
            if flags & 0x2000_0000 != 0 {
                code.push((rva as usize, bytes));
            }
            if raw.starts_with(b".pdata") {
                pdata = bytes;
            }
        }
        super::scan(&code, &super::functions_of(pdata))
    }

    /// An entity reference: two slots.
    type H = [u64; 2];

    enum Why {
        NoPlayer,
        NoVehicle,
        NotHere,
    }

    struct Runner {
        /// What each toggle was last made (so one switched off is undone once).
        applied: [bool; LIST.len()],
        /// Actions waiting for a player (a loading screen), and since when.
        waiting: Vec<(Cheat, Instant)>,
        last_tick: Option<Instant>,
        last_toggles: Option<Instant>,
        last_vitals: Option<Instant>,
        told_thread: bool,
        told_preparing: bool,
        /// When the game first had a player (for scripted presses, diagnostics builds).
        player_since: Option<Instant>,
    }

    static RUNNER: Mutex<Runner> = Mutex::new(Runner {
        applied: [false; LIST.len()],
        waiting: Vec::new(),
        last_tick: None,
        last_toggles: None,
        last_vitals: None,
        told_thread: false,
        told_preparing: false,
        player_since: None,
    });

    impl Game {
        /// Calls native `n` with `args`.
        ///
        /// # Safety
        /// On the title's update thread.
        unsafe fn call(&self, n: N, args: &[u64]) -> Result<[u64; 4], Why> {
            let Some(at) = self.natives.find(n.hash) else {
                tracing::warn!(native = n.name, "cheats: this native is not in the title");
                return Err(Why::NotHere);
            };
            if args.len() != n.slots {
                tracing::error!(native = n.name, given = args.len(), takes = n.slots, "cheats: wrong argument count, not called");
                return Err(Why::NotHere);
            }
            // SAFETY: a handler found by its hash, with the slots the native takes, on the
            // title's thread (the caller's).
            Ok(unsafe { call_native(self.base + at as usize, args) })
        }

        unsafe fn me(&self) -> Result<H, Why> {
            // SAFETY: forwarded.
            let r = unsafe { self.call(n::PLAYER_PED_ID, &[]) }?;
            if r[0] == 0 && r[1] == 0 { Err(Why::NoPlayer) } else { Ok([r[0], r[1]]) }
        }

        unsafe fn vehicle(&self, me: H) -> Result<H, Why> {
            // SAFETY: forwarded; GET_VEHICLE_PED_IS_USING (ped, false).
            let r = unsafe { self.call(n::GET_VEHICLE_PED_IS_USING, &[me[0], me[1], 0]) }?;
            if r[0] == 0 && r[1] == 0 { Err(Why::NoVehicle) } else { Ok([r[0], r[1]]) }
        }

        /// Fills the six vitals of `me` (health, stamina, focus and the rest) to their most.
        unsafe fn vitals(&self, me: H) -> Result<(), Why> {
            for i in 0..6u64 {
                // SAFETY: forwarded; (ped, vital) and (ped, value, vital).
                let most = super::out_f(&unsafe { self.call(n::VI_GET_PED_VITAL_MAX, &[me[0], me[1], i]) }?);
                if most.is_finite() && most > 0.0 {
                    // SAFETY: as above.
                    unsafe { self.call(n::VI_SET_PED_VITAL, &[me[0], me[1], super::f(most), i]) }?;
                }
            }
            Ok(())
        }

        /// A toggle made `on` (or undone), once.
        unsafe fn toggle(&self, c: Cheat, on: bool) -> Result<(), Why> {
            // SAFETY: each call is a native found by its hash with its slots, on the title's
            // thread (the caller's).
            unsafe {
                let me = self.me()?;
                let b = u64::from(on);
                match c {
                    Cheat::God => {
                        self.call(n::SET_ENTITY_INVINCIBLE, &[me[0], me[1], b])?;
                    }
                    Cheat::Ammo => {
                        self.call(n::SET_PED_INFINITE_AMMO_CLIP, &[me[0], me[1], b])?;
                    }
                    Cheat::Vitals => {
                        if on {
                            self.vitals(me)?;
                        }
                    }
                    Cheat::NeverWanted => {
                        self.call(n::SET_MAX_WANTED_LEVEL, &[if on { 0 } else { super::MOST_STARS }])?;
                        if on {
                            self.call(n::CLEAR_PLAYER_WANTED_LEVEL, &[me[0], me[1]])?;
                        }
                    }
                    Cheat::NoRagdoll => {
                        self.call(n::SET_PED_CAN_RAGDOLL, &[me[0], me[1], u64::from(!on)])?;
                    }
                    Cheat::FastRun => {
                        self.call(n::SET_PED_MOVE_RATE_OVERRIDE, &[me[0], me[1], super::f(if on { super::FAST_RUN } else { 1.0 })])?;
                    }
                    Cheat::Invisible => {
                        self.call(n::SET_ENTITY_VISIBLE, &[me[0], me[1], u64::from(!on)])?;
                    }
                    Cheat::PoliceIgnore => {
                        self.call(n::SET_POLICE_IGNORE_PLAYER, &[me[0], me[1], b])?;
                    }
                    Cheat::EveryoneIgnore => {
                        self.call(n::SET_EVERYONE_IGNORE_PLAYER, &[me[0], me[1], b])?;
                    }
                    Cheat::Breath => {
                        self.call(n::SET_PED_MAX_TIME_UNDERWATER, &[me[0], me[1], super::f(if on { 100_000.0 } else { 10.0 })])?;
                    }
                    Cheat::VehicleGod => {
                        // Out of a vehicle there is nothing to make so (not an error while on).
                        let Ok(v) = self.vehicle(me) else { return if on { Ok(()) } else { Err(Why::NoVehicle) } };
                        self.call(n::SET_ENTITY_INVINCIBLE, &[v[0], v[1], b])?;
                        self.call(n::SET_ENTITY_CAN_BE_DAMAGED, &[v[0], v[1], u64::from(!on)])?;
                        self.call(n::SET_VEHICLE_CAN_BE_VISIBLY_DAMAGED, &[v[0], v[1], u64::from(!on)])?;
                        self.call(n::SET_VEHICLE_TYRES_CAN_BURST, &[v[0], v[1], u64::from(!on)])?;
                    }
                    Cheat::Slow => {
                        self.call(n::SET_TIME_SCALE, &[super::f(if on { super::SLOW } else { 1.0 })])?;
                    }
                    Cheat::EmptyStreets => {
                        if on {
                            for d in [
                                n::SET_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME,
                                n::SET_RANDOM_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME,
                                n::SET_PARKED_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME,
                                n::SET_PED_DENSITY_MULTIPLIER_THIS_FRAME,
                                n::SET_SCENARIO_PED_DENSITY_MULTIPLIER_THIS_FRAME,
                            ] {
                                self.call(d, &[super::f(0.0)])?;
                            }
                        }
                    }
                    _ => {}
                }
            }
            Ok(())
        }

        /// An action, once.
        unsafe fn action(&self, c: Cheat) -> Result<(), Why> {
            // SAFETY: as in `toggle`.
            unsafe {
                let me = self.me()?;
                match c {
                    Cheat::Heal => {
                        let most = super::out_i(&self.call(n::GET_ENTITY_MAX_HEALTH, &[me[0], me[1], 0])?);
                        if most > 0 {
                            // (ped, health, no culprit (two slots), false, false).
                            self.call(n::SET_ENTITY_HEALTH, &[me[0], me[1], most as u64, 0, 0, 0, 0])?;
                        }
                        let _ = self.vitals(me);
                    }
                    Cheat::ClearWanted => {
                        self.call(n::CLEAR_PLAYER_WANTED_LEVEL, &[me[0], me[1]])?;
                    }
                    Cheat::WantedUp => {
                        let level = super::out_i(&self.call(n::GET_PLAYER_WANTED_LEVEL, &[me[0], me[1]])?).clamp(0, 5);
                        self.call(n::VI_RAISE_PLAYER_WANTED_LEVEL, &[me[0], me[1], (level + 1) as u64])?;
                    }
                    Cheat::WeaponsBasic | Cheat::WeaponsGunslinger | Cheat::WeaponsHeavy | Cheat::WeaponsStealth => {
                        let set = c.index() - Cheat::WeaponsBasic.index();
                        let name = super::WEAPON_SETS[set.min(super::WEAPON_SETS.len() - 1)];
                        // (ped, collection, "loadout").
                        self.call(n::GIVE_WEAPON_COLLECTION_TO_PED, &[me[0], me[1], u64::from(super::joaat(name)), u64::from(super::joaat("loadout"))])?;
                    }
                    Cheat::Repair => {
                        let v = self.vehicle(me)?;
                        self.call(n::SET_VEHICLE_FIXED, &[v[0], v[1]])?;
                        for h in [n::SET_VEHICLE_ENGINE_HEALTH, n::SET_VEHICLE_BODY_HEALTH, n::SET_VEHICLE_PETROL_TANK_HEALTH] {
                            self.call(h, &[v[0], v[1], super::f(1000.0)])?;
                        }
                        self.call(n::SET_VEHICLE_DIRT_LEVEL, &[v[0], v[1], super::f(0.0)])?;
                    }
                    Cheat::Flip => {
                        let v = self.vehicle(me)?;
                        // Its heading kept, upright: (entity, rotation, order 2, true).
                        let r = super::out_v3(&self.call(n::GET_ENTITY_ROTATION, &[v[0], v[1], 2])?);
                        let yaw = if r[2].is_finite() { r[2] } else { 0.0 };
                        let up = super::v3([0.0, 0.0, yaw]);
                        self.call(n::SET_ENTITY_ROTATION, &[v[0], v[1], up[0], up[1], 2, 1])?;
                    }
                    Cheat::Boost => {
                        let v = self.vehicle(me)?;
                        let now = super::out_f(&self.call(n::GET_ENTITY_SPEED, &[v[0], v[1]])?);
                        let to = if now.is_finite() { now.max(super::BOOST_SPEED) } else { super::BOOST_SPEED };
                        self.call(n::SET_VEHICLE_FORWARD_SPEED, &[v[0], v[1], super::f(to), 0])?;
                    }
                    Cheat::Forward => {
                        // The vehicle when in one, else the player; 10 m ahead.
                        let e = self.vehicle(me).unwrap_or(me);
                        let by = super::v3([0.0, 10.0, 0.0]);
                        let p = super::out_v3(&self.call(n::GET_OFFSET_FROM_ENTITY_IN_WORLD_COORDS, &[e[0], e[1], by[0], by[1]])?);
                        if p.iter().all(|c| c.is_finite()) {
                            let s = super::v3(p);
                            self.call(n::SET_ENTITY_COORDS, &[e[0], e[1], s[0], s[1], 0, 0, 0, 0, super::f(-1.0)])?;
                        }
                    }
                    Cheat::Morning | Cheat::Noon | Cheat::Evening | Cheat::Night => {
                        let hour = match c {
                            Cheat::Morning => 6,
                            Cheat::Noon => 12,
                            Cheat::Evening => 18,
                            _ => 0,
                        };
                        self.call(n::SET_CLOCK_TIME, &[hour, 0, 0, 0])?;
                    }
                    _ => {}
                }
            }
            Ok(())
        }
    }

    fn note_of(why: &Why) -> Note {
        match why {
            Why::NoPlayer => Note::NoPlayer,
            Why::NoVehicle => Note::NoVehicle,
            Why::NotHere => Note::NotHere,
        }
    }

    /// The title asked for its pads' reading: on its update thread, the cheats asked for are
    /// done, and those switched on are kept on (each a few times a second; those the game
    /// forgets every frame, each time).
    pub fn frame() {
        if !cheats::busy() {
            return;
        }
        let Ok(mut r) = RUNNER.try_lock() else { return };
        let now = Instant::now();
        if r.last_tick.is_some_and(|t| now.duration_since(t) < Duration::from_millis(8)) {
            return;
        }
        r.last_tick = Some(now);
        if !r.told_thread {
            r.told_thread = true;
            // SAFETY: no arguments.
            let id = unsafe { windows_sys::Win32::System::Threading::GetCurrentThreadId() };
            tracing::info!(thread = id, "cheats: run on the thread that asks for the pads' reading");
        }
        r.waiting.extend(cheats::take_asked().into_iter().map(|c| (c, now)));
        let Some(game) = game() else {
            if !scan_done() && !r.told_preparing {
                r.told_preparing = true;
                cheats::note(None, Note::Preparing);
            } else if scan_done() && !r.waiting.is_empty() {
                r.waiting.clear();
                cheats::note(None, Note::NotHere);
            }
            return;
        };
        if cheats::scripted() {
            // SAFETY: on the title's thread, as below.
            if r.player_since.is_none() && unsafe { game.me() }.is_ok() {
                r.player_since = Some(now);
            }
            if let Some(since) = r.player_since {
                let due = cheats::scripted_due(now.duration_since(since).as_secs_f32());
                r.waiting.extend(due.into_iter().map(|c| (c, now)));
            }
        }
        // Actions: done now, or kept while there is no player (10 s at most).
        let waiting = std::mem::take(&mut r.waiting);
        for (c, since) in waiting {
            // SAFETY: on the title's thread (the pads' reading is asked for on its update).
            match unsafe { game.action(c) } {
                Ok(()) => cheats::note(Some(c), Note::Done),
                Err(Why::NoPlayer) if now.duration_since(since) < Duration::from_secs(10) => r.waiting.push((c, since)),
                Err(why) => cheats::note(Some(c), note_of(&why)),
            }
        }
        // Toggles: those the game forgets each frame every time; the rest twice a second, and
        // one switched off undone once.
        let every_frame = |c: Cheat| matches!(c, Cheat::FastRun | Cheat::EmptyStreets);
        let toggles_due = r.last_toggles.is_none_or(|t| now.duration_since(t) >= Duration::from_millis(500));
        let vitals_due = r.last_vitals.is_none_or(|t| now.duration_since(t) >= Duration::from_millis(250));
        if toggles_due {
            r.last_toggles = Some(now);
        }
        if vitals_due {
            r.last_vitals = Some(now);
        }
        for c in LIST.iter().copied().filter(|c| c.kind() == Kind::Toggle) {
            let i = c.index();
            let on = cheats::on(c);
            let was = r.applied[i];
            let due = match c {
                Cheat::Vitals => vitals_due,
                c if every_frame(c) => true,
                _ => toggles_due,
            };
            if !(on && (due || !was)) && !(was && !on) {
                continue;
            }
            // SAFETY: on the title's thread, as above.
            match unsafe { game.toggle(c, on) } {
                Ok(()) => {
                    if was != on {
                        cheats::note(Some(c), Note::Done);
                    }
                    r.applied[i] = on;
                }
                Err(Why::NoPlayer) => {}
                Err(why) => {
                    if was != on {
                        cheats::note(Some(c), note_of(&why));
                    }
                    r.applied[i] = on;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A handler as the title's are: a prologue, the count check, `mov rsi, rcx`, the `js` to
    /// its error block right after a `ret`, which stores `hash`.
    fn handler(hash: u64) -> Vec<u8> {
        let mut code = vec![0x56, 0x57, 0x48, 0x83, 0xEC, 0x28];
        code.extend(COUNT_CHECK);
        code.extend([0x48, 0x89, 0xCE, 0x78, 0x01, 0xC3]);
        // mov rax, [rsi]; mov rdx, imm64; mov [rax], rdx
        code.extend([0x48, 0x8B, 0x06, 0x48, 0xBA]);
        code.extend(hash.to_le_bytes());
        code.extend([0x48, 0x89, 0x10, 0xC3]);
        code
    }

    #[test]
    fn a_handler_is_named_by_the_hash_of_its_error_block() {
        let mut code = vec![0xCC; 16];
        let first = code.len();
        code.extend(handler(0x6471_F11F_F69D_8A77));
        let second = code.len();
        code.extend(handler(0x1234));
        let third = code.len();
        code.extend(handler(0x1234)); // the same hash twice names neither
        let functions = [(first as u32, second as u32), (second as u32, third as u32), (third as u32, code.len() as u32)];
        let found = scan(&[(0, &code)], &functions);
        assert_eq!(found.find(0x6471_F11F_F69D_8A77), Some(first as u32));
        assert_eq!(found.find(0x1234), None);
        assert_eq!(found.repeated, 1);
    }

    #[test]
    fn values_go_into_slots_as_the_natives_take_them() {
        assert_eq!(f(1.0), 0x3F80_0000);
        assert_eq!(out_v3(&[v3([1.0, 2.0, 3.0])[0], v3([1.0, 2.0, 3.0])[1], 0, 0]), [1.0, 2.0, 3.0]);
        assert_eq!(joaat("loadout"), joaat("LOADOUT"));
        assert_eq!(functions_of(&[0x10, 0, 0, 0, 0x20, 0, 0, 0, 0, 0, 0, 0]), vec![(0x10, 0x20)]);
        assert_eq!(function_start(&[(0x10, 0x20)], 0x15), Some(0x10));
        assert_eq!(function_start(&[(0x10, 0x20)], 0x25), None);
    }
}
