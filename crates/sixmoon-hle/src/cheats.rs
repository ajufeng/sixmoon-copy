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
//! The shape, the call context and which natives each row calls (with its argument slots: an
//! entity reference and a vector take two slots each, and how often a held row is given again)
//! follow GHST Trainer (yrndeen/ghst-trainer, GPL-3.0-or-later: its natives scan and
//! `crates/ghst-trainer/src/game_actions/{nat,more,fixes,character,viper,viper_port}.rs`),
//! itself after ViceMenu (0x000NULL, MIT), oakboat's trainer (MIT), VIper's trainer,
//! kylepelham/El1xr's and Mandy's. GHST runs them from the title's cheat-input function; here
//! they run when the title asks for its pads' reading (`modules::gameinput`), on the same thread
//! of its update, which needs no change to its code.
//!
//! What natives cannot do (spawning a vehicle, giving one weapon, a companion, a prop, clearing
//! the area, skipping a cutscene, a mission or the checkpoint on fail, money) is [`engine`]'s: it
//! calls the title's own functions, found from a private data file (`trainer-sites.txt`) that is
//! never in this repository. Without that file those rows say why and do nothing.
//!
//! The rows, what they are set to and the achievements: `sixmoon_gpu::cheats`.

#[cfg(windows)]
pub use imp::frame;

mod engine;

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

/// The crimes the title's scripts put a ped in and out of the lists of (the joaat of each
/// `crime_*` name the scripts pass to `SET_PED_CRIME_LIST_MEMBERSHIP`, from scripthook-vi's
/// `script_hashes.tsv`): assault, attempted murder, battery, vehicle theft, trample, unarmed
/// assault, threaten, hit and run and its law form, trample's law form, robbery, an arrest
/// warrant, burglary and its law form, assaulting a corpse, plane theft.
const CRIME_KEYS: [u32; 16] = [
    0x0BAD_C882, 0x123B_539F, 0x29F4_C455, 0x43A9_ECA1, 0x45DB_39D8, 0x5098_CC5A, 0x941C_985A, 0xFF0A_3CC4,
    0x0648_14AF, 0xF00F_266B, 0xA3BE_DE4C, 0x49EC_BCAF, 0xA54C_77E0, 0xC266_7F70, 0x4E5F_23F2, 0x54B1_5062,
];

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
        /// Every native of the table (for the tests).
        #[cfg(test)]
        const ALL: &[N] = &[$(n::$id),*];
    };
}

// Each hash and slot count as GHST's `nat.rs`, `viper.rs`, `viper_port.rs` and `character.rs`
// give them (its copy of the native database, `data/natives-1794606036.json`), and the
// database's own entries for the clock, weather and waypoint ones.
natives! {
    PLAYER_PED_ID = 0x6471_F11F_F69D_8A77, 0;
    GET_PLAYER_INDEX = 0x26A8_372B_B81C_7A4F, 0;
    GET_ENTITY_HEALTH = 0x158C_3F08_7DC9_7878, 2;
    GET_ENTITY_MAX_HEALTH = 0x92E8_F3C3_EA28_A89F, 3;
    SET_ENTITY_HEALTH = 0x7420_54EA_53D8_9812, 7;
    VI_GET_PED_VITAL_MAX = 0x9B2B_5774_6024_69A3, 3;
    VI_SET_PED_VITAL = 0xC335_7AF4_A6E5_DEC9, 4;
    GET_PLAYER_WANTED_LEVEL = 0xF674_0262_543A_CD06, 2;
    CLEAR_PLAYER_WANTED_LEVEL = 0x6D73_8559_B1B4_6693, 2;
    SET_MAX_WANTED_LEVEL = 0x11DC_91E6_D75B_42D3, 1;
    GET_MAX_WANTED_LEVEL = 0x1D48_67B5_2FB3_052E, 0;
    VI_RAISE_PLAYER_WANTED_LEVEL = 0x88C9_7E5E_37D8_2C5F, 3;
    CANCEL_ALL_POLICE_REPORTS = 0x898F_4E90_4B06_F050, 0;
    // The police's memory of the player (1.3.10, "Police forget you"): hashes and slots as
    // scripthook-vi's typed NativeDB (db 1794606036, `natives_full.hpp`) gives them.
    SET_PED_CRIME_LIST_MEMBERSHIP = 0x6943_D1B1_0014_1A55, 4;
    GET_WANTED_SCORE = 0xB7E0_9B74_22A0_29FE, 2;
    ARE_WITNESSES_ACTIVE = 0xD779_0B74_961E_7E88, 2;
    IS_LAW_INCIDENT_ACTIVE = 0xEA75_3455_52BF_E39C, 4;
    GET_TIME_SINCE_LAST_SEEN_BY_LAW = 0xE206_F7AA_8E82_5DD7, 4;
    HAS_PLAYER_BEEN_FOUND_BY_LAW_ACTIVE_SEARCH = 0xAD75_FD17_66BA_5C1D, 4;
    SET_PED_CAN_RAGDOLL = 0xA95A_B1D5_4ED7_C88F, 3;
    SET_PED_INFINITE_AMMO_CLIP = 0x4943_58BE_0455_E1F9, 3;
    SET_PED_MOVE_RATE_OVERRIDE = 0x5AF5_C62E_F7A4_07F0, 3;
    SET_PED_CONFIG_FLAG = 0x40BE_3B9C_E6EC_01B3, 4;
    SET_PED_DAMAGE_TYPE_MULTIPLIER = 0x3E81_CFC1_C023_3E07, 4;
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
    IS_PED_IN_ANY_VEHICLE = 0xE2DA_35F4_6685_4298, 5;
    SET_ENTITY_VISIBLE = 0x37B2_7ED0_E86B_4B03, 3;
    SET_POLICE_IGNORE_PLAYER = 0x3CDC_5451_252F_7504, 3;
    SET_EVERYONE_IGNORE_PLAYER = 0x76DA_47AD_CB9C_F589, 3;
    SET_PED_MAX_TIME_UNDERWATER = 0xD726_1ADD_945B_D73A, 3;
    IS_PED_JUMPING = 0xFF5F_4068_3125_43A6, 2;
    IS_PED_SHOOTING = 0x32F8_0E5E_CB9E_97D7, 2;
    GET_ENTITY_PLAYER_IS_FREE_AIMING_AT = 0xF47C_F152_597E_83EE, 2;
    IS_ENTITY_A_PED = 0xD225_B15A_307E_896E, 2;
    IS_ENTITY_A_MISSION_ENTITY = 0xB24B_442E_EC7E_6F09, 2;
    ADD_EXPLOSION = 0x6256_DACF_8290_A709, 7;
    GET_ENTITY_FORWARD_VECTOR = 0xA44F_6468_DBED_263F, 2;
    SET_ENTITY_VELOCITY = 0x9169_2E90_E366_4484, 4;
    FREEZE_ENTITY_POSITION = 0x294E_68AB_8261_0485, 3;
    SET_ENTITY_COLLISION = 0xF6BA_C473_0990_7DF6, 5;
    GET_ENTITY_COORDS = 0x6C66_0BB2_5792_A0F9, 3;
    GET_ENTITY_MODEL = 0x6DEF_2C9A_2589_560C, 2;
    GET_OFFSET_FROM_ENTITY_IN_WORLD_COORDS = 0x4F1E_D7B7_E766_0CD7, 4;
    SET_ENTITY_COORDS = 0xF9F5_FD94_F97B_C258, 9;
    GET_GAMEPLAY_CAM_COORD = 0xF467_A691_A6AC_DFDF, 0;
    GET_FRAME_TIME = 0xEB31_C3C7_A18D_FDD6, 0;
    GIVE_WEAPON_COLLECTION_TO_PED = 0x338D_A2FB_7665_FB50, 4;
    SET_VEHICLE_TYRES_CAN_BURST = 0xCAEF_901A_142F_5B16, 3;
    SET_VEHICLE_TYRE_FIXED = 0xE96D_F8FD_94B9_3678, 3;
    SET_VEHICLE_CAN_BE_VISIBLY_DAMAGED = 0x17EE_ABE3_B407_ECE5, 3;
    SET_ENTITY_CAN_BE_DAMAGED = 0x46F1_79E0_F2F9_2ADD, 3;
    SET_ENTITY_INVINCIBLE = 0x3BD9_0347_5A3C_78C9, 3;
    SET_PED_CAN_BE_KNOCKED_OFF_VEHICLE = 0xE4B8_83B7_859A_CA96, 3;
    SET_VEHICLE_DOOR_OPEN = 0x5B98_DBED_AAF3_1C6D, 5;
    SET_VEHICLE_DOORS_SHUT = 0xA4EE_0DA5_5B00_329B, 3;
    SET_VEHICLE_DOORS_LOCKED = 0xF8A2_AA26_6908_7595, 3;
    SET_VEHICLE_LIGHTS = 0x6AD3_5182_9D60_F5F1, 3;
    ROLL_DOWN_WINDOWS = 0x96BA_A334_B9DD_FC73, 2;
    ROLL_UP_WINDOW = 0xDA11_EA31_D6B9_4BA3, 3;
    EXPLODE_VEHICLE = 0x13A8_9628_8A23_1261, 6;
    SET_VEHICLE_CHEAT_POWER_INCREASE = 0xAD41_E5E7_3182_066B, 3;
    SET_VEHICLE_MAX_SPEED = 0xD264_EE6C_3356_2751, 3;
    SET_VEHICLE_ENGINE_ON = 0x3465_D187_49B3_05EB, 5;
    MODIFY_VEHICLE_TOP_SPEED = 0x8B35_3295_CA52_6C73, 3;
    GET_CLOSEST_VEHICLE = 0xC9BA_E7E4_AD0B_A2FC, 5;
    SET_PED_INTO_VEHICLE = 0x61E3_F9C2_08A4_F29D, 5;
    APPLY_FORCE_TO_ENTITY_CENTER_OF_MASS = 0xACCB_24C8_CE25_8313, 9;
    VEHICLE_PART_ADD = 0xF8D9_720A_B963_3C40, 3;
    NITRO_FILL = 0xF860_8BD9_6BB7_A1E7, 3;
    VI_GET_SECONDARY_PLAYER_PED = 0xDA47_D31E_9BE2_9968, 0;
    SET_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME = 0x03D8_4ECC_9F9C_8B14, 1;
    SET_RANDOM_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME = 0x6F1E_15F3_E06E_2BBB, 1;
    SET_PARKED_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME = 0xC729_E2B5_0120_5689, 1;
    SET_PED_DENSITY_MULTIPLIER_THIS_FRAME = 0x20E1_0293_D13A_DD21, 1;
    SET_SCENARIO_PED_DENSITY_MULTIPLIER_THIS_FRAME = 0x5E3F_C767_85AA_9EBC, 1;
    SET_CREATE_RANDOM_COPS = 0xFDB2_AC92_EFD1_974D, 1;
    SET_RANDOM_TRAINS = 0x817D_5675_EEA9_3911, 1;
    SET_RANDOM_BOATS = 0xB1C9_2478_0BB2_BB92, 1;
    SET_ALL_RANDOM_PEDS_FLEE_THIS_FRAME = 0xD0E2_14F5_2A3E_6759, 2;
    SET_GRAVITY_LEVEL = 0x469B_4D71_49A5_CD26, 1;
    SET_RAIN = 0xD97C_F029_E6C2_03FA, 1;
    SET_WIND_SPEED = 0x23FB_5660_2FF3_D27D, 1;
    STOP_GAMEPLAY_CAM_SHAKING = 0x6F04_9A06_1F21_BC2D, 1;
    SKIP_RADIO_FORWARD = 0x71D1_63DA_9224_4226, 0;
    CLEAR_TIMECYCLE_MODIFIER = 0x29CB_6E04_F1C0_B50D, 0;
    SET_CLOCK_TIME = 0x04D2_1127_C5AD_3A60, 4;
    GET_CLOCK_HOURS = 0x3D4E_6E66_37D3_0DF7, 0;
    GET_CLOCK_MINUTES = 0x47DC_2440_B1E9_DDCE, 0;
    PAUSE_CLOCK = 0x6D40_C881_B2E5_A6F3, 2;
    SET_WEATHER_TYPE = 0x01F6_A4A5_A6E8_B0E5, 7;
    SET_WEATHER_TYPE_FROZEN = 0x247E_EB50_28B5_3208, 1;
    CLEAR_WEATHER_TYPE_PERSIST = 0xECE1_B516_27A2_01A3, 0;
    CLEAR_OVERRIDE_WEATHER = 0x9001_C33C_7F5C_670E, 0;
    IS_WAYPOINT_ACTIVE = 0x3954_A11B_DFD4_E440, 0;
    GET_WAYPOINT_COORDS = 0x3C08_78C4_D64C_F2F8, 0;
    GET_GROUND_Z_AND_NORMAL_FOR_3D_COORD = 0x9CE6_1954_D5D6_3565, 4;
    START_SHAPE_TEST_LOS_PROBE_SYNC = 0x5CE1_AA79_C886_F927, 8;
    GET_SHAPE_TEST_RESULT = 0xAEF7_04E2_1217_5383, 6;
    REQUEST_MODEL = 0x9DB9_03CF_05D7_01C5, 2;
    HAS_MODEL_LOADED = 0x622A_2E49_ED7C_4747, 1;
    SET_MODEL_AS_NO_LONGER_NEEDED = 0xD742_B065_B526_9106, 1;
    SET_PLAYER_MODEL = 0x895C_EAF9_12BF_C7FF, 3;
    GET_RELATIONSHIP_TIER = 0x079C_C8AC_D422_F8FD, 0;
    SET_RELATIONSHIP_TIER = 0x3F29_BC09_7139_E9E0, 1;
    IS_RELATIONSHIP_BROKEN = 0xD91F_18C8_268D_CF73, 0;
    IS_RELATIONSHIP_LOCKED = 0x7FDE_211B_F54D_8DD8, 0;
    GET_TEMPERAMENT_TIER = 0x6FD0_83FF_CF8D_1155, 1;
    GET_TEMPERAMENT_SCORE = 0xDBC5_FD94_E329_B1B7, 1;
    SET_TEMPERAMENT_SCORE = 0x4FA3_A918_D3A6_2600, 2;
    SET_IRREDEEMABLE_STATE = 0xB99B_A0E3_611E_FFBB, 2;
    ATTRIBUTE_RANK_SET = 0xC944_1974_E6FA_0BD7, 3;
    STAT_ID_SET_INT = 0x6A19_A111_5B22_0A20, 2;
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

fn out_b(r: &[u64; 4]) -> bool {
    r[0] & 0xFF != 0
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

/// The game's own cheat weapon sets (its loadout names), by row.
const WEAPON_SETS: [(&str, &str); 4] = [
    ("weapons_basic", "LOADOUT_CHEAT_BASIC_WEAPONS"),
    ("weapons_gunslinger", "LOADOUT_CHEAT_GUNSLINGER_WEAPONS"),
    ("weapons_heavy", "LOADOUT_CHEAT_HEAVY_WEAPONS"),
    ("weapons_stealth", "LOADOUT_CHEAT_STEALTH_WEAPONS"),
];

/// The most stars the game gives (Never wanted off puts it back).
const MOST_STARS: u64 = 6;
/// GHST's (VIper's and ViceMenu's) numbers.
const FAST_RUN: f32 = 1.5;
const SLOW: f32 = 0.3;
const BOOST_SPEED: f32 = 50.0;
const POWER_PERCENT: f32 = 50.0;
const CONFIG_FLAG_INFINITE_STAMINA: u64 = 540;
/// The damage kinds of the four proofs: bullets, fire, explosions, falls.
const DAMAGE_KINDS: [(&str, u64); 4] = [("proof_bullet", 4), ("proof_fire", 8), ("proof_explosion", 7), ("proof_fall", 10)];
const NITRO_PART: u32 = 0x587B_20F4;
/// NOS: the speed added per update for each strength step, and the most it pushes to.
const NOS_STEP: f32 = 0.6;
const NOS_TOP: f32 = 90.0;
/// JUGGERNAUT: how far it reaches, how hard one strength step throws, how many updates before a
/// car is thrown again, and where it looks around the vehicle (right, forward, up).
const JUGGERNAUT_REACH: f32 = 8.0;
const JUGGERNAUT_FORCE: f32 = 6.0;
const JUGGERNAUT_AGAIN: u64 = 15;
const PROBES: [[f32; 3]; 4] = [[0.0, 5.0, 0.0], [0.0, -5.0, 0.0], [4.0, 0.0, 0.0], [-4.0, 0.0, 0.0]];
const PROBE_RADIUS: f32 = 4.0;
/// The criminal profile: the protagonists' temperament names (two candidates each), the tier a
/// missing one reads, and each profile's tier (GHST's VIper port).
const PROTAGONIST_CANDIDATES: [[u32; 2]; 2] = [[0x072B_3FF4, 0x257E_5BAC], [0xD058_819F, 0x2FE5_AF54]];
const TIER_NOT_FOUND: u32 = 6;
const CRIMINAL_TIERS: [u32; 4] = [2, 4, 5, 7];
/// oakboat's attribute ranks: the characters (Lucia, Jason), their statistics' scopes, the
/// four attributes' items and the two statistics behind each rank.
const ATTR_CHARACTERS: [u32; 2] = [0x2FE5_AF54, 0x257E_5BAC];
const ATTR_SCOPES: [u32; 2] = [0xB363_4B85, 0x2535_0E5C];
const ATTR_ITEMS: [u32; 4] = [0x9DCA_FF51, 0xBCE5_4899, 0x5370_CE85, 0x3FCF_821A];
const ATTR_KINDS: [u32; 2] = [0xE118_B47E, 0x87F4_1B44];

/// The push JUGGERNAUT gives a vehicle at `other` from the player's at `me`: away, a little up.
fn juggernaut_push(me: [f32; 3], other: [f32; 3], strength: f32) -> Option<[f32; 3]> {
    let d = [other[0] - me[0], other[1] - me[1]];
    let flat = (d[0] * d[0] + d[1] * d[1]).sqrt();
    if !(0.05..=JUGGERNAUT_REACH).contains(&flat) {
        return None;
    }
    let force = strength.clamp(1.0, 10.0) * JUGGERNAUT_FORCE;
    Some([d[0] / flat * force, d[1] / flat * force, force * 0.25])
}

/// One frame of noclip: `view` is the camera's unit direction, `fwd`, `side` (right is +1)
/// and `up` are -1, 0 or 1 from the keys. Sideways stays level: right of the view, flat.
fn noclip_step(view: [f32; 3], fwd: f32, side: f32, up: f32, speed: f32) -> Option<[f32; 3]> {
    if fwd == 0.0 && side == 0.0 && up == 0.0 {
        return None;
    }
    let flat = (view[0] * view[0] + view[1] * view[1]).sqrt();
    let right = if flat > 1.0e-3 { [view[1] / flat, -view[0] / flat] } else { [0.0, 0.0] };
    Some([
        (view[0] * fwd + right[0] * side) * speed,
        (view[1] * fwd + right[1] * side) * speed,
        (view[2] * fwd + up) * speed,
    ])
}

/// Which attribute row `id` is: (character, attribute).
fn attribute_of(id: &str) -> Option<(usize, usize)> {
    let rest = id.strip_prefix("attr_")?;
    let (who, what) = rest.split_once('_')?;
    let c = ["lucia", "jason"].iter().position(|w| *w == who)?;
    let a = ["health", "stamina", "melee", "focus"].iter().position(|w| *w == what)?;
    Some((c, a))
}

#[cfg(windows)]
mod imp {
    use std::sync::{Mutex, OnceLock};
    use std::time::{Duration, Instant};

    use sixmoon_gpu::cheats::{self, Ask, Kind, Note, ROWS, Subject};

    use super::engine::{Engine, Natives as EngineNatives, Work};
    use super::{N, Natives, f, n, out_b, out_f, out_i, out_v3, v3};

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

    /// A buffer a native writes through a pointer (a vector, a flag, an entity), 16-byte aligned.
    #[repr(C, align(16))]
    struct Out([u64; 4]);

    impl Out {
        fn new() -> Out {
            Out([0; 4])
        }
        fn at(&mut self) -> u64 {
            self.0.as_mut_ptr() as u64
        }
    }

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
        /// The title's own functions the engine rows call, or why there are none in this run.
        engine: Result<Engine, String>,
    }

    impl EngineNatives for Game {
        unsafe fn call(&self, hash: u64, args: &[u64]) -> Option<[u64; 4]> {
            let at = self.natives.find(hash)?;
            // SAFETY: the caller's contract: on the title's update thread, with the slots the
            // native takes; the handler was found by its hash.
            Some(unsafe { call_native(self.base + at as usize, args) })
        }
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
        let mut best: Option<(usize, Natives)> = None;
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
            if natives.list.len() > best.as_ref().map_or(0, |b| b.1.list.len()) {
                best = Some((base, natives));
            }
        }
        let Some((base, natives)) = best else {
            SCAN_FAILED.store(true, std::sync::atomic::Ordering::Relaxed);
            return None;
        };
        // SAFETY: the title's mapped image, as above.
        let engine = unsafe { Engine::find(base) };
        if let Err(why) = &engine {
            tracing::warn!(%why, "cheats: the rows that need the title's own functions are off");
        }
        Some(Game { base, natives, engine })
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

    /// Why a row did not do what it says.
    #[derive(Debug)]
    enum Why {
        NoPlayer,
        NoVehicle,
        OnFoot,
        NotHere,
        NoWaypoint,
        NothingSaved,
        NoOther,
        Failed(String),
    }

    fn note_of(why: Why) -> Note {
        match why {
            Why::NoPlayer => Note::NoPlayer,
            Why::NoVehicle => Note::NoVehicle,
            Why::OnFoot => Note::OnFoot,
            Why::NotHere => Note::NotHere,
            Why::NoWaypoint => Note::NoWaypoint,
            Why::NothingSaved => Note::NothingSaved,
            Why::NoOther => Note::NoOther,
            Why::Failed(s) => Note::Failed(s),
        }
    }

    /// A teleport to the waypoint waiting for the ground under it.
    struct Landing {
        e: H,
        x: f32,
        y: f32,
        since: Instant,
    }

    /// A character change waiting for the model to load: the model, since when, and the row asked.
    struct Swap {
        model: u64,
        yourself: bool,
        since: Instant,
        what: Subject,
    }

    const ROW_COUNT: usize = ROWS.len();

    struct Runner {
        /// What each toggle was last made (so one switched off is undone once).
        applied: [bool; ROW_COUNT],
        /// What was asked for and waits for a player (a loading screen), and since when.
        waiting: Vec<(Ask, Instant)>,
        last_tick: Option<Instant>,
        last_slow: Option<Instant>,
        last_vitals: Option<Instant>,
        /// Infinite focus logged the six vitals' most.
        focus_told: bool,
        last_pins: Option<Instant>,
        /// Updates seen, and the frames-a-second sample (updates then, when).
        frames: u64,
        fps: (u64, Option<Instant>, f32),
        saved: [Option<[f32; 3]>; 3],
        jumped: bool,
        /// JUGGERNAUT: the speed last update, and the vehicles it threw lately (and when).
        jugger: (f32, Vec<(H, u64)>),
        landing: Option<Landing>,
        swap: Option<Swap>,
        /// The player's model before the first character change (0: none yet).
        original_model: u64,
        /// The power multiplier was changed and is to be given once more.
        power_dirty: bool,
        /// The PC clock's minute last given (Hora do PC).
        clock_minute: Option<u16>,
        told_thread: bool,
        told_preparing: bool,
        /// When the game first had a player (for scripted presses, diagnostics builds).
        player_since: Option<Instant>,
    }

    static RUNNER: Mutex<Runner> = Mutex::new(Runner {
        applied: [false; ROW_COUNT],
        waiting: Vec::new(),
        last_tick: None,
        last_slow: None,
        last_vitals: None,
        focus_told: false,
        last_pins: None,
        frames: 0,
        fps: (0, None, 0.0),
        saved: [None; 3],
        jumped: false,
        jugger: (0.0, Vec::new()),
        landing: None,
        swap: None,
        original_model: 0,
        power_dirty: false,
        clock_minute: None,
        told_thread: false,
        told_preparing: false,
        player_since: None,
    });

    /// Whether key `vk` is held (the real keyboard: noclip and NOS read it, as ViceMenu does).
    fn key_down(vk: u16) -> bool {
        // SAFETY: a plain query of the keyboard state.
        unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(i32::from(vk)) < 0 }
    }

    fn nonzero(h: H) -> Option<H> {
        (h != [0, 0]).then_some(h)
    }

    fn len3(v: [f32; 3]) -> f32 {
        (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
    }

    // Every method below calls natives: on the title's update thread only (the caller's).
    impl Game {
        /// Calls native `n` with `args`.
        ///
        /// # Safety
        /// On the title's update thread, with arguments of the native's types.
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
            nonzero([r[0], r[1]]).ok_or(Why::NoPlayer)
        }

        unsafe fn vehicle(&self, me: H) -> Result<H, Why> {
            // SAFETY: forwarded; GET_VEHICLE_PED_IS_USING (ped, false).
            let r = unsafe { self.call(n::GET_VEHICLE_PED_IS_USING, &[me[0], me[1], 0]) }?;
            nonzero([r[0], r[1]]).ok_or(Why::NoVehicle)
        }

        unsafe fn my_vehicle(&self) -> Result<H, Why> {
            // SAFETY: forwarded.
            unsafe { self.vehicle(self.me()?) }
        }

        /// What moves when the player moves: the vehicle when in one.
        unsafe fn mover(&self) -> Result<H, Why> {
            // SAFETY: forwarded.
            let me = unsafe { self.me() }?;
            Ok(unsafe { self.vehicle(me) }.unwrap_or(me))
        }

        unsafe fn coords(&self, e: H) -> Result<[f32; 3], Why> {
            // SAFETY: forwarded; GET_ENTITY_COORDS (entity, false).
            let p = out_v3(&unsafe { self.call(n::GET_ENTITY_COORDS, &[e[0], e[1], 0]) }?);
            if p.iter().all(|c| c.is_finite() && c.abs() < 1.0e6) { Ok(p) } else { Err(Why::Failed("position".into())) }
        }

        /// SET_ENTITY_COORDS (entity, place, false x4, -1.0).
        unsafe fn put(&self, e: H, p: [f32; 3]) -> Result<(), Why> {
            if !p.iter().all(|c| c.is_finite()) {
                return Err(Why::Failed("position".into()));
            }
            let s = v3(p);
            // SAFETY: forwarded; nine slots.
            unsafe { self.call(n::SET_ENTITY_COORDS, &[e[0], e[1], s[0], s[1], 0, 0, 0, 0, f(-1.0)]) }.map(|_| ())
        }

        unsafe fn offset(&self, e: H, by: [f32; 3]) -> Result<[f32; 3], Why> {
            let s = v3(by);
            // SAFETY: forwarded; (entity, offset).
            Ok(out_v3(&unsafe { self.call(n::GET_OFFSET_FROM_ENTITY_IN_WORLD_COORDS, &[e[0], e[1], s[0], s[1]]) }?))
        }

        /// A push up and forward along the heading (ViceMenu `launch`).
        unsafe fn launch(&self, e: H, forward: f32, up: f32) -> Result<(), Why> {
            // SAFETY: forwarded.
            let fw = out_v3(&unsafe { self.call(n::GET_ENTITY_FORWARD_VECTOR, &[e[0], e[1]]) }?);
            let s = v3([fw[0] * forward, fw[1] * forward, up]);
            unsafe { self.call(n::SET_ENTITY_VELOCITY, &[e[0], e[1], s[0], s[1]]) }.map(|_| ())
        }

        /// The closest vehicle within `radius` of `at` (model 0, flags 70).
        unsafe fn closest_vehicle(&self, at: [f32; 3], radius: f32) -> Option<H> {
            let s = v3(at);
            // SAFETY: forwarded; (place, radius, model, flags).
            let r = unsafe { self.call(n::GET_CLOSEST_VEHICLE, &[s[0], s[1], f(radius), 0, 70]) }.ok()?;
            nonzero([r[0], r[1]])
        }

        unsafe fn repair(&self, v: H) -> Result<(), Why> {
            // SAFETY: forwarded; each takes the vehicle and a float (or nothing).
            unsafe {
                self.call(n::SET_VEHICLE_FIXED, &[v[0], v[1]])?;
                for h in [n::SET_VEHICLE_ENGINE_HEALTH, n::SET_VEHICLE_BODY_HEALTH, n::SET_VEHICLE_PETROL_TANK_HEALTH] {
                    self.call(h, &[v[0], v[1], f(1000.0)])?;
                }
                self.call(n::SET_VEHICLE_DIRT_LEVEL, &[v[0], v[1], f(0.0)])?;
            }
            Ok(())
        }

        /// Fills the six vitals of `me` (health, stamina, focus and the rest) to their most.
        unsafe fn vitals(&self, me: H) -> Result<(), Why> {
            for i in 0..6u64 {
                // SAFETY: forwarded.
                unsafe { self.vital(me, i) }?;
            }
            Ok(())
        }

        /// Fills vital `i` of `me` to its most; its most, or 0 if it has none.
        unsafe fn vital(&self, me: H, i: u64) -> Result<f32, Why> {
            // SAFETY: forwarded; (ped, vital) and (ped, value, vital).
            let most = out_f(&unsafe { self.call(n::VI_GET_PED_VITAL_MAX, &[me[0], me[1], i]) }?);
            if most.is_finite() && most > 0.0 {
                // SAFETY: as above.
                unsafe { self.call(n::VI_SET_PED_VITAL, &[me[0], me[1], f(most), i]) }?;
                return Ok(most);
            }
            Ok(0.0)
        }

        /// Infinite focus: the vital the Focus bar row names (1 to 6). Which of the six is
        /// Combat Focus is not written anywhere we know of (GHST Trainer fills all six in a
        /// loop, 2026-12-04): the row lets the player find it. Each vital's most is logged
        /// once, as a hint.
        unsafe fn focus(&self, r: &mut Runner, me: H) -> Result<(), Why> {
            if !r.focus_told {
                r.focus_told = true;
                let mut most = [0.0f32; 6];
                for (i, m) in most.iter_mut().enumerate() {
                    // SAFETY: forwarded; (ped, vital).
                    *m = out_f(&unsafe { self.call(n::VI_GET_PED_VITAL_MAX, &[me[0], me[1], i as u64]) }?);
                }
                tracing::info!(?most, "infinite focus: the most of each of the six vitals");
            }
            let bar = cheats::number("focus_bar").clamp(1.0, 6.0) as u64;
            // SAFETY: forwarded.
            unsafe { self.vital(me, bar - 1) }.map(|_| ())
        }

        unsafe fn clock(&self, hour: i32, minute: i32) -> Result<(), Why> {
            // SAFETY: forwarded; (hour, minute, second, false).
            unsafe { self.call(n::SET_CLOCK_TIME, &[hour.rem_euclid(24) as u64, minute.clamp(0, 59) as u64, 0, 0]) }.map(|_| ())
        }

        unsafe fn wanted(&self, level: i32) -> Result<(), Why> {
            // SAFETY: forwarded.
            unsafe {
                let me = self.me()?;
                self.call(n::CLEAR_PLAYER_WANTED_LEVEL, &[me[0], me[1]])?;
                if level > 0 {
                    // A cap below the level (Never wanted's 0, or the game's own) would stop it.
                    self.call(n::SET_MAX_WANTED_LEVEL, &[super::MOST_STARS])?;
                    self.call(n::VI_RAISE_PLAYER_WANTED_LEVEL, &[me[0], me[1], level.clamp(0, 6) as u64])?;
                }
            }
            Ok(())
        }

        /// What the police know of the player now, for the log: the wanted score (what grows
        /// into stars), the stars, witnesses about, a law incident going on, the seconds since the
        /// police last saw the player and whether a search has found them. `None` where a native
        /// is not there or did not answer.
        unsafe fn law_state(&self, me: H) -> String {
            // SAFETY: forwarded; (ped) or (ped, 0, false), as the NativeDB gives them.
            unsafe {
                let i = |n: N, args: &[u64]| self.call(n, args).ok().map(|r| out_i(&r));
                let b = |n: N, args: &[u64]| self.call(n, args).ok().map(|r| out_b(&r));
                let seen = self.call(n::GET_TIME_SINCE_LAST_SEEN_BY_LAW, &[me[0], me[1], 0, 0]).ok().map(|r| out_f(&r));
                format!(
                    "score {:?}, stars {:?}, witnesses {:?}, incident {:?}, last seen {:?} s ago, found by a search {:?}",
                    i(n::GET_WANTED_SCORE, &[me[0], me[1]]),
                    i(n::GET_PLAYER_WANTED_LEVEL, &[me[0], me[1]]),
                    b(n::ARE_WITNESSES_ACTIVE, &[me[0], me[1]]),
                    b(n::IS_LAW_INCIDENT_ACTIVE, &[me[0], me[1], 0, 0]),
                    seen,
                    b(n::HAS_PLAYER_BEEN_FOUND_BY_LAW_ACTIVE_SEARCH, &[me[0], me[1], 0, 0]),
                )
            }
        }

        /// "Police forget you" (experimental, srmoon 2026-12-06: the police should not know the
        /// player's looks and clothes any more). No trainer of this title has it, and no native is
        /// named for a description; the nearest are the crime lists the title's scripts put a ped
        /// in and out of (`SET_PED_CRIME_LIST_MEMBERSHIP` with each crime's key), and the clearing
        /// of the wanted level, which resets the ped's wanted state too (GHST Trainer's note).
        /// `CANCEL_ALL_POLICE_REPORTS`, what this row did before, is the police radio's audio.
        /// The law's state before and after goes to the log, to see what took.
        unsafe fn forget(&self) -> Result<(), Why> {
            // SAFETY: forwarded; (ped, crime key, false), (ped).
            unsafe {
                let me = self.me()?;
                let before = self.law_state(me);
                let mut left = 0;
                for key in super::CRIME_KEYS {
                    if self.call(n::SET_PED_CRIME_LIST_MEMBERSHIP, &[me[0], me[1], u64::from(key), 0]).is_ok() {
                        left += 1;
                    }
                }
                self.call(n::CLEAR_PLAYER_WANTED_LEVEL, &[me[0], me[1]])?;
                let after = self.law_state(me);
                tracing::info!(crime_lists_left = left, %before, %after, "police forget you: the law's state");
            }
            Ok(())
        }

        unsafe fn relationship(&self, level: usize) -> Result<(), Why> {
            let tier = level.saturating_sub(1) as u64;
            // SAFETY: forwarded; SET_RELATIONSHIP_TIER (i32), the rest take nothing.
            unsafe {
                self.call(n::SET_RELATIONSHIP_TIER, &[tier])?;
                if out_i(&self.call(n::GET_RELATIONSHIP_TIER, &[])?) as u64 != tier
                    && (out_b(&self.call(n::IS_RELATIONSHIP_LOCKED, &[])?) || out_b(&self.call(n::IS_RELATIONSHIP_BROKEN, &[])?))
                {
                    return Err(Why::Failed("locked by the story".into()));
                }
            }
            Ok(())
        }

        unsafe fn tier(&self, who: u32) -> Result<u32, Why> {
            // SAFETY: forwarded; one hash.
            Ok(unsafe { self.call(n::GET_TEMPERAMENT_TIER, &[u64::from(who)]) }?[0] as u32)
        }

        unsafe fn set_score(&self, who: u32, score: f32) -> Result<(), Why> {
            // SAFETY: forwarded; (hash, float).
            unsafe { self.call(n::SET_TEMPERAMENT_SCORE, &[u64::from(who), f(score)]) }.map(|_| ())
        }

        /// GHST's criminal profile for one protagonist: the score moved until the tier is `want`.
        /// Whether that protagonist's temperament was there.
        unsafe fn criminal_of(&self, who: u32, level: usize) -> Result<bool, Why> {
            // SAFETY: forwarded.
            unsafe {
                let now = self.tier(who)?;
                if now == super::TIER_NOT_FOUND {
                    return Ok(false);
                }
                let want = super::CRIMINAL_TIERS[level.clamp(1, 4) - 1];
                self.call(n::SET_IRREDEEMABLE_STATE, &[u64::from(who), 0])?;
                if now == want {
                    return Ok(true);
                }
                let original = out_f(&self.call(n::GET_TEMPERAMENT_SCORE, &[u64::from(who)])?);
                let chosen = match level {
                    1 | 4 => {
                        let sign = if level == 1 { -1.0 } else { 1.0 };
                        let mut got = None;
                        for score in [100.0 * sign, 1000.0 * sign] {
                            self.set_score(who, score)?;
                            if self.tier(who)? == want {
                                got = Some(score);
                                break;
                            }
                        }
                        got
                    }
                    _ => {
                        let (mut lo, mut hi) = (-1000.0f32, 1000.0f32);
                        for _ in 0..14 {
                            let mid = 0.5 * (lo + hi);
                            self.set_score(who, mid)?;
                            if self.tier(who)? < want { lo = mid } else { hi = mid }
                        }
                        let band_lo = hi;
                        let (mut lo, mut hi) = (band_lo, 1000.0f32);
                        for _ in 0..14 {
                            let mid = 0.5 * (lo + hi);
                            self.set_score(who, mid)?;
                            if self.tier(who)? <= want { lo = mid } else { hi = mid }
                        }
                        let mid = 0.5 * (band_lo + lo);
                        self.set_score(who, mid)?;
                        (self.tier(who)? == want).then_some(mid)
                    }
                };
                if chosen.is_none() {
                    let _ = self.set_score(who, original);
                    return Err(Why::Failed("the game kept its profile".into()));
                }
            }
            Ok(true)
        }

        unsafe fn criminal(&self, level: usize) -> Result<(), Why> {
            let mut done = 0;
            for candidates in super::PROTAGONIST_CANDIDATES {
                for who in candidates {
                    // SAFETY: forwarded.
                    if unsafe { self.criminal_of(who, level) }? {
                        done += 1;
                        break;
                    }
                }
            }
            if done == 0 { Err(Why::Failed("no protagonist found".into())) } else { Ok(()) }
        }

        /// oakboat's attribute ranks: the rank for the attribute and its pair (+30), then the
        /// two statistics behind it.
        unsafe fn attribute(&self, c: usize, a: usize, rank: u32) -> Result<(), Why> {
            #[repr(C, align(16))]
            struct StatId {
                kind: u32,
                item: u32,
                scope: u32,
                index: i32,
            }
            let (c, a) = (c.min(1), a.min(3));
            // SAFETY: forwarded; the rank native takes three ints, STAT_ID_SET_INT a pointer to
            // the id (alive through the call) and a value.
            unsafe {
                let who = u64::from(super::ATTR_CHARACTERS[c]);
                self.call(n::ATTRIBUTE_RANK_SET, &[who, a as u64, u64::from(rank)])?;
                self.call(n::ATTRIBUTE_RANK_SET, &[who, a as u64 + 30, u64::from(rank)])?;
                for kind in super::ATTR_KINDS {
                    let id = StatId { kind, item: super::ATTR_ITEMS[a], scope: super::ATTR_SCOPES[c], index: -1 };
                    if !out_b(&self.call(n::STAT_ID_SET_INT, &[&raw const id as u64, u64::from(rank)])?) {
                        return Err(Why::Failed("the game refused the statistic".into()));
                    }
                }
            }
            Ok(())
        }

        /// What the player looks at: a line ahead of them (VIper's port in GHST).
        unsafe fn look(&self) -> Result<Note, Why> {
            // SAFETY: forwarded; the probe takes two vectors, flags, the ped to skip and an
            // int; the result native writes through the pointers given, alive through the call.
            unsafe {
                let me = self.me()?;
                let eye = self.coords(me)?;
                let eye = [eye[0], eye[1], eye[2] + 0.6];
                let ahead = self.offset(me, [0.0, 50.0, 0.6])?;
                let (a, b) = (v3(eye), v3(ahead));
                let test = self.call(n::START_SHAPE_TEST_LOS_PROBE_SYNC, &[a[0], a[1], b[0], b[1], u64::MAX, me[0], me[1], 0])?[0] as u32;
                if test == 0 {
                    return Err(Why::Failed("no free shape test".into()));
                }
                let (mut hit, mut end, mut normal, mut ent) = (Out::new(), Out::new(), Out::new(), Out::new());
                let status = out_i(&self.call(n::GET_SHAPE_TEST_RESULT, &[u64::from(test), hit.at(), end.at(), normal.at(), ent.at(), 0])?);
                if status != 2 || hit.0[0] as u32 == 0 {
                    return Ok(Note::Look(None, 0.0));
                }
                let p = out_v3(&end.0);
                let d = len3([p[0] - eye[0], p[1] - eye[1], p[2] - eye[2]]);
                let e = [ent.0[0], ent.0[1]];
                if e == [0, 0] {
                    return Ok(Note::Look(Some(None), d));
                }
                let model = self.call(n::GET_ENTITY_MODEL, &[e[0], e[1]]).map(|r| r[0]).unwrap_or(0);
                Ok(Note::Look(Some((model != 0).then_some(model)), d))
            }
        }

        /// Explosive bullets and one-shot kills (ViceMenu): what the player aims at while shooting.
        unsafe fn aimed_shot(&self, explode: bool) -> Result<(), Why> {
            // SAFETY: forwarded; the aim native writes an entity reference through the pointer.
            unsafe {
                let me = self.me()?;
                if !out_b(&self.call(n::IS_PED_SHOOTING, &[me[0], me[1]])?) {
                    return Ok(());
                }
                let player = self.call(n::GET_PLAYER_INDEX, &[])?[0] & 0xFFFF_FFFF;
                let mut target = Out::new();
                let aiming = out_b(&self.call(n::GET_ENTITY_PLAYER_IS_FREE_AIMING_AT, &[player, target.at()])?);
                let t = [target.0[0], target.0[1]];
                if !aiming || t == [0, 0] {
                    return Ok(());
                }
                if !explode && out_b(&self.call(n::IS_ENTITY_A_PED, &[t[0], t[1]])?) {
                    self.call(n::SET_ENTITY_HEALTH, &[t[0], t[1], 0, me[0], me[1], 0, 0])?;
                }
                if explode {
                    let s = v3(self.coords(t)?);
                    self.call(n::ADD_EXPLOSION, &[s[0], s[1], 2, f(1.0), 1, 0, f(0.5)])?;
                }
            }
            Ok(())
        }

        /// ViceMenu's noclip: frozen, no collision, moved along the camera's view.
        unsafe fn noclip(&self, on: bool) -> Result<(), Why> {
            // SAFETY: forwarded.
            unsafe {
                let e = self.mover()?;
                if !on {
                    self.call(n::FREEZE_ENTITY_POSITION, &[e[0], e[1], 0])?;
                    self.call(n::SET_ENTITY_COLLISION, &[e[0], e[1], 1, 1, 0])?;
                    return Ok(());
                }
                self.call(n::FREEZE_ENTITY_POSITION, &[e[0], e[1], 1])?;
                self.call(n::SET_ENTITY_COLLISION, &[e[0], e[1], 0, 0, 0])?;
                let p = self.coords(e)?;
                let c = out_v3(&self.call(n::GET_GAMEPLAY_CAM_COORD, &[])?);
                let d = [p[0] - c[0], p[1] - c[1], p[2] - c[2]];
                let len = len3(d);
                if !(0.01..1.0e4).contains(&len) {
                    return Ok(());
                }
                let dt = out_f(&self.call(n::GET_FRAME_TIME, &[])?).clamp(0.0, 0.2);
                // srmoon's keys (2026-12-05): W and S along the view, A and D to the sides,
                // Shift up, Ctrl down, Space faster.
                let speed = if key_down(0x20) { 60.0 } else { 15.0 } * dt;
                let held = |vk: u16| f32::from(u8::from(key_down(vk)));
                let fwd = held(u16::from(b'W')) - held(u16::from(b'S'));
                let side = held(u16::from(b'D')) - held(u16::from(b'A'));
                let up = held(0x10) - held(0x11);
                let Some(step) = super::noclip_step([d[0] / len, d[1] / len, d[2] / len], fwd, side, up, speed) else {
                    return Ok(());
                };
                self.put(e, [p[0] + step[0], p[1] + step[1], p[2] + step[2]])
            }
        }

        /// JUGGERNAUT: the player's vehicle takes no damage, and the vehicles around it are
        /// thrown away from it; a hit that slowed it gives its speed back. Mission vehicles are
        /// left alone.
        unsafe fn juggernaut(&self, r: &mut Runner, on: bool) -> Result<(), Why> {
            let frame = r.frames;
            // SAFETY: forwarded.
            unsafe {
                let v = self.my_vehicle()?;
                if !on {
                    self.call(n::SET_ENTITY_CAN_BE_DAMAGED, &[v[0], v[1], 1])?;
                    self.call(n::SET_VEHICLE_CAN_BE_VISIBLY_DAMAGED, &[v[0], v[1], 1])?;
                    return Ok(());
                }
                if frame.is_multiple_of(30) {
                    self.call(n::SET_ENTITY_INVINCIBLE, &[v[0], v[1], 1])?;
                    self.call(n::SET_ENTITY_CAN_BE_DAMAGED, &[v[0], v[1], 0])?;
                    self.call(n::SET_VEHICLE_CAN_BE_VISIBLY_DAMAGED, &[v[0], v[1], 0])?;
                }
                let here = self.coords(v)?;
                let speed = out_f(&self.call(n::GET_ENTITY_SPEED, &[v[0], v[1]])?);
                let strength = cheats::number("juggernaut_strength");
                r.jugger.1.retain(|(_, at)| frame < at + super::JUGGERNAUT_AGAIN);
                let mut thrown = false;
                for probe in super::PROBES {
                    let at = self.offset(v, probe)?;
                    let Some(other) = self.closest_vehicle(at, super::PROBE_RADIUS) else { continue };
                    if other == v || r.jugger.1.iter().any(|(h, _)| *h == other) {
                        continue;
                    }
                    if out_b(&self.call(n::IS_ENTITY_A_MISSION_ENTITY, &[other[0], other[1]])?) {
                        continue;
                    }
                    let Ok(there) = self.coords(other) else { continue };
                    let Some(push) = super::juggernaut_push(here, there, strength) else { continue };
                    let s = v3(push);
                    // (entity, impulse 1, force, false, world direction, scaled by mass, true).
                    self.call(n::APPLY_FORCE_TO_ENTITY_CENTER_OF_MASS, &[other[0], other[1], 1, s[0], s[1], 0, 0, 1, 1])?;
                    r.jugger.1.push((other, frame));
                    thrown = true;
                }
                if thrown && speed.is_finite() && r.jugger.0 > speed + 1.0 {
                    self.call(n::SET_VEHICLE_FORWARD_SPEED, &[v[0], v[1], f(r.jugger.0), 0])?;
                } else if speed.is_finite() {
                    r.jugger.0 = speed;
                }
            }
            Ok(())
        }

        /// A toggle given (`on`) or undone. `slow`: the half-second group is due.
        unsafe fn keep(&self, r: &mut Runner, id: &str, on: bool, slow: bool) -> Result<(), Why> {
            let b = u64::from(on);
            let nb = u64::from(!on);
            // SAFETY: each call is a native found by its hash with its slots, on the title's
            // thread (the caller's).
            unsafe {
                match id {
                    "god" => {
                        let me = self.me()?;
                        self.call(n::SET_ENTITY_INVINCIBLE, &[me[0], me[1], b])?;
                    }
                    "ammo" => {
                        let me = self.me()?;
                        self.call(n::SET_PED_INFINITE_AMMO_CLIP, &[me[0], me[1], b])?;
                    }
                    "stamina" => {
                        let me = self.me()?;
                        self.call(n::SET_PED_CONFIG_FLAG, &[me[0], me[1], super::CONFIG_FLAG_INFINITE_STAMINA, b])?;
                    }
                    "fast_run" => {
                        let me = self.me()?;
                        self.call(n::SET_PED_MOVE_RATE_OVERRIDE, &[me[0], me[1], f(if on { super::FAST_RUN } else { 1.0 })])?;
                    }
                    id if id.starts_with("proof_") => {
                        let me = self.me()?;
                        let kind = super::DAMAGE_KINDS.iter().find(|(row, _)| *row == id).map_or(4, |(_, k)| *k);
                        self.call(n::SET_PED_DAMAGE_TYPE_MULTIPLIER, &[me[0], me[1], kind, f(if on { 0.0 } else { 1.0 })])?;
                    }
                    "no_ragdoll" => {
                        let me = self.me()?;
                        self.call(n::SET_PED_CAN_RAGDOLL, &[me[0], me[1], nb])?;
                    }
                    "vitals" if on => self.vitals(self.me()?)?,
                    "focus" if on => self.focus(r, self.me()?)?,
                    "never_wanted" => {
                        self.call(n::SET_MAX_WANTED_LEVEL, &[if on { 0 } else { super::MOST_STARS }])?;
                        if on {
                            let me = self.me()?;
                            self.call(n::CLEAR_PLAYER_WANTED_LEVEL, &[me[0], me[1]])?;
                            self.call(n::CANCEL_ALL_POLICE_REPORTS, &[])?;
                        }
                    }
                    "invisible" => {
                        let me = self.me()?;
                        self.call(n::SET_ENTITY_VISIBLE, &[me[0], me[1], nb])?;
                    }
                    "police_ignore" => {
                        let me = self.me()?;
                        self.call(n::SET_POLICE_IGNORE_PLAYER, &[me[0], me[1], b])?;
                    }
                    "everyone_ignore" => {
                        let me = self.me()?;
                        self.call(n::SET_EVERYONE_IGNORE_PLAYER, &[me[0], me[1], b])?;
                    }
                    "freeze" => {
                        let me = self.me()?;
                        self.call(n::FREEZE_ENTITY_POSITION, &[me[0], me[1], b])?;
                    }
                    "breath" => {
                        let me = self.me()?;
                        self.call(n::SET_PED_MAX_TIME_UNDERWATER, &[me[0], me[1], f(if on { 100_000.0 } else { 10.0 })])?;
                    }
                    "super_jump" if on => {
                        let me = self.me()?;
                        let jumping = out_b(&self.call(n::IS_PED_JUMPING, &[me[0], me[1]])?);
                        // Once per jump.
                        if jumping && !r.jumped {
                            self.launch(me, 8.0, 16.0)?;
                        }
                        r.jumped = jumping;
                    }
                    "noclip" => self.noclip(on)?,
                    "explosive" if on => self.aimed_shot(true)?,
                    "one_shot" if on => self.aimed_shot(false)?,
                    "vehicle_god" => {
                        let v = self.my_vehicle()?;
                        self.call(n::SET_ENTITY_INVINCIBLE, &[v[0], v[1], b])?;
                        self.call(n::SET_ENTITY_CAN_BE_DAMAGED, &[v[0], v[1], nb])?;
                        self.call(n::SET_VEHICLE_CAN_BE_VISIBLY_DAMAGED, &[v[0], v[1], nb])?;
                        self.call(n::SET_VEHICLE_TYRES_CAN_BURST, &[v[0], v[1], nb])?;
                    }
                    "engine_off" => {
                        let v = self.my_vehicle()?;
                        // (vehicle, on, at once, no starting by itself).
                        self.call(n::SET_VEHICLE_ENGINE_ON, &[v[0], v[1], nb, 1, b])?;
                    }
                    "power" => {
                        let v = self.my_vehicle()?;
                        self.call(n::MODIFY_VEHICLE_TOP_SPEED, &[v[0], v[1], f(if on { super::POWER_PERCENT } else { 0.0 })])?;
                    }
                    "veh_tyres" => {
                        let v = self.my_vehicle()?;
                        self.call(n::SET_VEHICLE_TYRES_CAN_BURST, &[v[0], v[1], nb])?;
                    }
                    "veh_autorepair" if on => self.repair(self.my_vehicle()?)?,
                    "veh_invisible" => {
                        let v = self.my_vehicle()?;
                        self.call(n::SET_ENTITY_VISIBLE, &[v[0], v[1], nb])?;
                    }
                    "veh_seatbelt" => {
                        let me = self.me()?;
                        self.call(n::SET_PED_CAN_BE_KNOCKED_OFF_VEHICLE, &[me[0], me[1], nb])?;
                    }
                    "nos" if on && key_down(0xA0) => {
                        let v = self.my_vehicle()?;
                        let speed = out_f(&self.call(n::GET_ENTITY_SPEED, &[v[0], v[1]])?);
                        if speed.is_finite() {
                            let to = (speed + cheats::number("nos_strength").clamp(1.0, 10.0) * super::NOS_STEP).min(super::NOS_TOP);
                            self.call(n::SET_VEHICLE_FORWARD_SPEED, &[v[0], v[1], f(to), 0])?;
                        }
                    }
                    "juggernaut" => self.juggernaut(r, on)?,
                    "nitrous" if on => {
                        let v = self.my_vehicle()?;
                        if !slow {
                            // Switched on: the part fitted (oakboat's trainer).
                            self.call(n::VEHICLE_PART_ADD, &[v[0], v[1], u64::from(super::NITRO_PART)])?;
                        }
                        self.call(n::NITRO_FILL, &[v[0], v[1], f(1.0)])?;
                    }
                    "slow" => {
                        self.call(n::SET_TIME_SCALE, &[f(if on { super::SLOW } else { 1.0 })])?;
                    }
                    "freeze_time" => {
                        self.call(n::PAUSE_CLOCK, &[b, 0])?;
                    }
                    "clock_sync" if on => {
                        // SAFETY: a plain-data struct, all zero.
                        let mut t = std::mem::zeroed::<windows_sys::Win32::Foundation::SYSTEMTIME>();
                        // SAFETY: room for the answer.
                        windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t);
                        if r.clock_minute != Some(t.wMinute) {
                            self.clock(i32::from(t.wHour), i32::from(t.wMinute))?;
                            r.clock_minute = Some(t.wMinute);
                        }
                    }
                    "clock_sync" => r.clock_minute = None,
                    // Given once when switched on or off; the engine keeps it applied.
                    "skip_checkpoint" if !slow => {
                        let e = self.engine_for(Work::SkipCheckpoint)?;
                        let line = e.skip_checkpoint(self, on).map_err(Why::Failed)?;
                        tracing::info!(%line, "cheats engine");
                    }
                    "weather_freeze" => {
                        self.call(n::SET_WEATHER_TYPE_FROZEN, &[b])?;
                    }
                    "no_cops" => {
                        self.call(n::SET_CREATE_RANDOM_COPS, &[nb])?;
                    }
                    "no_trains" => {
                        self.call(n::SET_RANDOM_TRAINS, &[nb])?;
                    }
                    "no_boats" => {
                        self.call(n::SET_RANDOM_BOATS, &[nb])?;
                    }
                    "peds_flee" if on => {
                        let me = self.me()?;
                        self.call(n::SET_ALL_RANDOM_PEDS_FLEE_THIS_FRAME, &[me[0], me[1]])?;
                    }
                    // Empty streets is given with the densities, every update.
                    _ => {}
                }
            }
            Ok(())
        }

        /// A row asked for once: an action, or a number or choice given. `Ok(None)`: nothing
        /// to say (a value the runner keeps up by itself).
        unsafe fn act(&self, r: &mut Runner, i: usize) -> Result<Option<Note>, Why> {
            let row = &ROWS[i];
            let value = cheats::value(i);
            let done = Ok(Some(Note::Done));
            // SAFETY: as in `keep`.
            unsafe {
                if let Some((c, a)) = super::attribute_of(row.id) {
                    self.attribute(c, a, value.clamp(0.0, 100.0) as u32)?;
                    return done;
                }
                if let Some((_, set)) = super::WEAPON_SETS.iter().find(|(id, _)| *id == row.id) {
                    let me = self.me()?;
                    // (ped, collection, "loadout").
                    self.call(n::GIVE_WEAPON_COLLECTION_TO_PED, &[me[0], me[1], u64::from(super::joaat(set)), u64::from(super::joaat("loadout"))])?;
                    return done;
                }
                match row.id {
                    // The game's loadouts with a suppressed weapon (the cheats' lists): no native
                    // puts a suppressor on a weapon one has.
                    "weapon_suppressed" => {
                        let sets = &sixmoon_gpu::cheats::lists().loadouts;
                        if sets.is_empty() {
                            return Ok(Some(Note::NoList));
                        }
                        let me = self.me()?;
                        for set in sets {
                            self.call(n::GIVE_WEAPON_COLLECTION_TO_PED, &[me[0], me[1], u64::from(set.hash), u64::from(super::joaat("loadout"))])?;
                        }
                    }
                    "heal" => {
                        let me = self.me()?;
                        let most = out_i(&self.call(n::GET_ENTITY_MAX_HEALTH, &[me[0], me[1], 0])?);
                        if most > 0 {
                            // (ped, health, no culprit (two slots), false, false).
                            self.call(n::SET_ENTITY_HEALTH, &[me[0], me[1], most as u64, 0, 0, 0, 0])?;
                        }
                        let _ = self.vitals(me);
                    }
                    "armour" => self.vitals(self.me()?)?,
                    "wanted" => self.wanted(value as i32)?,
                    "clear_wanted" => {
                        self.wanted(0)?;
                        self.call(n::CANCEL_ALL_POLICE_REPORTS, &[])?;
                    }
                    // What witnesses told the police about the player (NativeDB: corroborated).
                    "clear_reports" => self.forget()?,
                    "wanted_up" => {
                        let me = self.me()?;
                        let level = out_i(&self.call(n::GET_PLAYER_WANTED_LEVEL, &[me[0], me[1]])?).clamp(0, 5);
                        self.call(n::VI_RAISE_PLAYER_WANTED_LEVEL, &[me[0], me[1], (level + 1) as u64])?;
                    }
                    "relationship" if value >= 1.0 => self.relationship(value as usize)?,
                    "criminal" if value >= 1.0 => self.criminal(value as usize)?,
                    "repair" => self.repair(self.my_vehicle()?)?,
                    "flip" => {
                        let v = self.my_vehicle()?;
                        // Its heading kept, upright: (entity, rotation, order 2, true).
                        let rot = out_v3(&self.call(n::GET_ENTITY_ROTATION, &[v[0], v[1], 2])?);
                        let yaw = if rot[2].is_finite() { rot[2] } else { 0.0 };
                        let up = v3([0.0, 0.0, yaw]);
                        self.call(n::SET_ENTITY_ROTATION, &[v[0], v[1], up[0], up[1], 2, 1])?;
                    }
                    "boost" => {
                        let v = self.my_vehicle()?;
                        let now = out_f(&self.call(n::GET_ENTITY_SPEED, &[v[0], v[1]])?);
                        let to = if now.is_finite() { now.max(super::BOOST_SPEED) } else { super::BOOST_SPEED };
                        self.call(n::SET_VEHICLE_FORWARD_SPEED, &[v[0], v[1], f(to), 0])?;
                    }
                    "veh_fix_tyres" => {
                        let v = self.my_vehicle()?;
                        for t in 0..8u64 {
                            self.call(n::SET_VEHICLE_TYRE_FIXED, &[v[0], v[1], t])?;
                        }
                    }
                    "veh_doors_open" => {
                        let v = self.my_vehicle()?;
                        for d in 0..6u64 {
                            self.call(n::SET_VEHICLE_DOOR_OPEN, &[v[0], v[1], d, 0, 0])?;
                        }
                    }
                    "veh_doors_shut" => {
                        let v = self.my_vehicle()?;
                        self.call(n::SET_VEHICLE_DOORS_SHUT, &[v[0], v[1], 0])?;
                    }
                    "veh_lock" | "veh_unlock" => {
                        let v = self.my_vehicle()?;
                        // 2 locked, 1 unlocked.
                        self.call(n::SET_VEHICLE_DOORS_LOCKED, &[v[0], v[1], if row.id == "veh_lock" { 2 } else { 1 }])?;
                    }
                    "veh_lights" => {
                        let v = self.my_vehicle()?;
                        // 0 normal, 3 on, 1 off (the earlier games' value).
                        self.call(n::SET_VEHICLE_LIGHTS, &[v[0], v[1], [0u64, 3, 1][(value as usize).min(2)]])?;
                    }
                    "veh_windows_down" => {
                        let v = self.my_vehicle()?;
                        self.call(n::ROLL_DOWN_WINDOWS, &[v[0], v[1]])?;
                    }
                    "veh_windows_up" => {
                        let v = self.my_vehicle()?;
                        for w in 0..8u64 {
                            self.call(n::ROLL_UP_WINDOW, &[v[0], v[1], w])?;
                        }
                    }
                    "veh_jump" => {
                        let v = self.my_vehicle()?;
                        let speed = out_f(&self.call(n::GET_ENTITY_SPEED, &[v[0], v[1]])?);
                        self.launch(v, if speed.is_finite() { speed } else { 0.0 }, 9.0)?;
                    }
                    "veh_stop" => {
                        let v = self.my_vehicle()?;
                        self.call(n::SET_VEHICLE_FORWARD_SPEED, &[v[0], v[1], f(0.0), 0])?;
                    }
                    "veh_power" => {
                        r.power_dirty = true;
                        return Ok(None);
                    }
                    "veh_speed_limit" => {
                        let v = self.my_vehicle()?;
                        self.call(n::SET_VEHICLE_MAX_SPEED, &[v[0], v[1], f(value.max(0.0))])?;
                    }
                    "veh_dirt" => {
                        let v = self.my_vehicle()?;
                        self.call(n::SET_VEHICLE_DIRT_LEVEL, &[v[0], v[1], f(value.clamp(0.0, 15.0))])?;
                    }
                    "veh_enter_nearest" | "tp_nearest_vehicle" => {
                        let me = self.me()?;
                        let at = self.coords(me)?;
                        let v = self.closest_vehicle(at, 50.0).ok_or(Why::NoVehicle)?;
                        // The driver's seat, -1.
                        self.call(n::SET_PED_INTO_VEHICLE, &[me[0], me[1], v[0], v[1], u64::from(-1i32 as u32)])?;
                    }
                    "veh_explode" => {
                        let v = self.my_vehicle()?;
                        // (vehicle, true, false, no culprit).
                        self.call(n::EXPLODE_VEHICLE, &[v[0], v[1], 1, 0, 0, 0])?;
                    }
                    "waypoint" => {
                        if !out_b(&self.call(n::IS_WAYPOINT_ACTIVE, &[])?) {
                            return Err(Why::NoWaypoint);
                        }
                        let p = out_v3(&self.call(n::GET_WAYPOINT_COORDS, &[])?);
                        if !(p[0].is_finite() && p[1].is_finite()) || (p[0] == 0.0 && p[1] == 0.0) {
                            return Err(Why::NoWaypoint);
                        }
                        // High above it at once, frozen, and onto the ground once it has loaded.
                        let e = self.mover()?;
                        self.put(e, [p[0], p[1], 800.0])?;
                        self.call(n::FREEZE_ENTITY_POSITION, &[e[0], e[1], 1])?;
                        r.landing = Some(Landing { e, x: p[0], y: p[1], since: Instant::now() });
                        return Ok(Some(Note::Working));
                    }
                    id if id.starts_with("save_pos") || id.starts_with("load_pos") => {
                        let slot = id.trim_start_matches(|c: char| !c.is_ascii_digit()).parse::<usize>().unwrap_or(1).clamp(1, 3) - 1;
                        let e = self.mover()?;
                        if id.starts_with("save") {
                            r.saved[slot] = Some(self.coords(e)?);
                        } else {
                            self.put(e, r.saved[slot].ok_or(Why::NothingSaved)?)?;
                        }
                    }
                    "forward" | "forward50" | "up10" | "down10" => {
                        let e = self.mover()?;
                        let by = match row.id {
                            "forward" => [0.0, 10.0, 0.0],
                            "forward50" => [0.0, 50.0, 0.0],
                            "up10" => [0.0, 0.0, 10.0],
                            _ => [0.0, 0.0, -10.0],
                        };
                        let to = self.offset(e, by)?;
                        self.put(e, to)?;
                    }
                    "go_other" | "bring_other" => {
                        let o = self.call(n::VI_GET_SECONDARY_PLAYER_PED, &[])?;
                        let o = nonzero([o[0], o[1]]).ok_or(Why::NoOther)?;
                        if row.id == "go_other" {
                            // A parked character sits off the map.
                            if !(-100.0..=3000.0).contains(&self.coords(o)?[2]) {
                                return Err(Why::NoOther);
                            }
                            let to = self.offset(o, [0.0, -2.5, 0.0])?;
                            self.put(self.mover()?, to)?;
                        } else {
                            let to = self.offset(self.me()?, [0.0, 2.5, 0.0])?;
                            self.put(o, to)?;
                        }
                    }
                    "morning" => self.clock(8, 0)?,
                    "noon" => self.clock(12, 0)?,
                    "evening" => self.clock(19, 0)?,
                    "night" => self.clock(0, 0)?,
                    "sunrise" => self.clock(6, 0)?,
                    "hour" => self.clock(value as i32, 0)?,
                    "hour_fwd" | "hour_back" => {
                        let h = out_i(&self.call(n::GET_CLOCK_HOURS, &[])?);
                        let m = out_i(&self.call(n::GET_CLOCK_MINUTES, &[])?);
                        self.clock(h + if row.id == "hour_fwd" { 1 } else { -1 }, m)?;
                    }
                    "weather" => {
                        let hash = sixmoon_gpu::cheats::WEATHER_HASHES[(value as usize).min(sixmoon_gpu::cheats::WEATHER_HASHES.len() - 1)];
                        // (type, true, true, no transition, 0 s, false, false): now.
                        self.call(n::SET_WEATHER_TYPE, &[u64::from(hash), 1, 1, 0, f(0.0), 0, 0])?;
                    }
                    "weather_natural" => {
                        self.call(n::CLEAR_WEATHER_TYPE_PERSIST, &[])?;
                        self.call(n::CLEAR_OVERRIDE_WEATHER, &[])?;
                    }
                    "gravity" => {
                        self.call(n::SET_GRAVITY_LEVEL, &[(value as u64).min(3)])?;
                    }
                    "rain" => {
                        self.call(n::SET_RAIN, &[f(value.clamp(0.0, 1.0))])?;
                    }
                    "wind" => {
                        self.call(n::SET_WIND_SPEED, &[f(value.clamp(0.0, 12.0))])?;
                    }
                    "clear_effects" => {
                        self.call(n::CLEAR_TIMECYCLE_MODIFIER, &[])?;
                    }
                    "stop_shake" => {
                        self.call(n::STOP_GAMEPLAY_CAM_SHAKING, &[1])?;
                    }
                    "next_radio" => {
                        self.call(n::SKIP_RADIO_FORWARD, &[])?;
                    }
                    "look" => return self.look().map(Some),
                    "info_position" => return Ok(Some(Note::Position(self.coords(self.mover()?)?))),
                    "info_speed" => {
                        let e = self.mover()?;
                        return Ok(Some(Note::Speed(out_f(&self.call(n::GET_ENTITY_SPEED, &[e[0], e[1]])?))));
                    }
                    "info_health" => {
                        let me = self.me()?;
                        let hp = out_i(&self.call(n::GET_ENTITY_HEALTH, &[me[0], me[1]])?);
                        let most = out_i(&self.call(n::GET_ENTITY_MAX_HEALTH, &[me[0], me[1], 0])?);
                        return Ok(Some(Note::Health(hp, most)));
                    }
                    "info_wanted" => {
                        let me = self.me()?;
                        let w = out_i(&self.call(n::GET_PLAYER_WANTED_LEVEL, &[me[0], me[1]])?);
                        let most = out_i(&self.call(n::GET_MAX_WANTED_LEVEL, &[])?);
                        return Ok(Some(Note::Wanted(w, most)));
                    }
                    "info_fps" => return Ok(Some(Note::Fps(r.fps.2))),
                    "ped_yourself" => {
                        if r.original_model == 0 {
                            return done;
                        }
                        self.start_swap(r, r.original_model, true, Subject::Row(i))?;
                        return Ok(Some(Note::Working));
                    }
                    // What needs the title's own functions: the engine's.
                    "weapons_kit" => {
                        let e = self.engine_for(Work::Weapon)?;
                        let weapons = &cheats::lists().weapons;
                        let mut given = 0;
                        let mut failed = None;
                        for group in ["Pistol", "Rifle", "Shotgun", "SMG"] {
                            let Some(w) = weapons.iter().find(|w| w.group == group) else { continue };
                            match e.give_weapon(self, w.hash, WEAPON_AMMO, given_as_pickup()) {
                                Ok(line) => {
                                    tracing::info!(%line, "cheats engine");
                                    given += 1;
                                }
                                Err(why) => failed = Some(why),
                            }
                        }
                        return match (given, failed) {
                            (0, Some(why)) => Err(Why::Failed(why)),
                            (0, None) => Ok(Some(Note::NoList)),
                            _ => done,
                        };
                    }
                    "companion" => return engine_said(self.engine_for(Work::Companion)?.companion(self)),
                    "prop" => return engine_said(self.engine_for(Work::Prop)?.prop(self)),
                    "clear_area" => return engine_said(self.engine_for(Work::ClearArea)?.clear_area(self)),
                    "skip_cutscene" => return engine_said(self.engine_for(Work::SkipCutscene)?.skip_cutscene(self)),
                    "skip_mission" => return engine_said(self.engine_for(Work::SkipMission)?.skip_mission(self)),
                    "money_add" | "money_set" => {
                        let amounts = &cheats::MONEY_AMOUNTS;
                        let amount = amounts[(cheats::number("money_amount").max(0.0) as usize).min(amounts.len() - 1)];
                        let e = self.engine_for(Work::Money)?;
                        return engine_said(if row.id == "money_add" { e.add_money(self, amount) } else { e.set_cash(self, amount) });
                    }
                    // Values the runner keeps up by itself.
                    _ if matches!(row.kind, Kind::Number { .. } | Kind::Choice { .. }) => return Ok(None),
                    _ => {}
                }
            }
            done
        }

        /// The engine, when `what` can be done in this run; else why not.
        fn engine_for(&self, what: Work) -> Result<&Engine, Why> {
            let e = self.engine.as_ref().map_err(|why| Why::Failed(why.clone()))?;
            match e.missing(what) {
                Some(why) => Err(Why::Failed(why)),
                None => Ok(e),
            }
        }

        /// Starts a change of the player's model (on foot only).
        unsafe fn start_swap(&self, r: &mut Runner, model: u64, yourself: bool, what: Subject) -> Result<(), Why> {
            // SAFETY: forwarded; (ped, three flags), (entity).
            unsafe {
                let me = self.me()?;
                if out_b(&self.call(n::IS_PED_IN_ANY_VEHICLE, &[me[0], me[1], 0, 0, 0])?) {
                    return Err(Why::OnFoot);
                }
                let now = self.call(n::GET_ENTITY_MODEL, &[me[0], me[1]])?[0];
                if now == model {
                    return Ok(());
                }
                if r.original_model == 0 {
                    r.original_model = now;
                }
            }
            r.swap = Some(Swap { model, yourself, since: Instant::now(), what });
            Ok(())
        }

        /// A waiting model change, one step: asked for, put on once loaded, or given up (5 s).
        unsafe fn keep_swap(&self, r: &mut Runner) {
            let Some(s) = r.swap.take() else { return };
            // SAFETY: forwarded; REQUEST_MODEL (hash, true), HAS_MODEL_LOADED (hash),
            // SET_PLAYER_MODEL (player 0, hash, false).
            let step = unsafe {
                (|| -> Result<bool, Why> {
                    let me = self.me()?;
                    if out_b(&self.call(n::IS_PED_IN_ANY_VEHICLE, &[me[0], me[1], 0, 0, 0])?) {
                        return Err(Why::OnFoot);
                    }
                    self.call(n::REQUEST_MODEL, &[s.model, 1])?;
                    if !out_b(&self.call(n::HAS_MODEL_LOADED, &[s.model])?) {
                        return Ok(false);
                    }
                    self.call(n::SET_PLAYER_MODEL, &[0, s.model, 0])?;
                    let _ = self.call(n::SET_MODEL_AS_NO_LONGER_NEEDED, &[s.model]);
                    let got = self.call(n::GET_ENTITY_MODEL, &[me[0], me[1]]).map_or(0, |r| r[0]);
                    if got != s.model {
                        return Err(Why::Failed("the game kept the model".into()));
                    }
                    Ok(true)
                })()
            };
            match step {
                Ok(true) => {
                    if s.yourself {
                        r.original_model = 0;
                    }
                    cheats::note(Some(s.what), Note::Done);
                }
                Ok(false) if s.since.elapsed() < Duration::from_secs(5) => r.swap = Some(s),
                Ok(false) => {
                    // SAFETY: as above.
                    let _ = unsafe { self.call(n::SET_MODEL_AS_NO_LONGER_NEEDED, &[s.model]) };
                    cheats::note(Some(s.what), Note::Failed("the model did not load".into()));
                }
                Err(Why::NoPlayer) if s.since.elapsed() < Duration::from_secs(5) => r.swap = Some(s),
                Err(why) => cheats::note(Some(s.what), note_of(why)),
            }
        }

        /// A waiting waypoint teleport, one step: onto the ground once it has loaded (8 s).
        unsafe fn keep_landing(&self, r: &mut Runner) {
            let Some(l) = r.landing.take() else { return };
            let what = cheats::index("waypoint").map(Subject::Row);
            let mut z = Out::new();
            let mut normal = Out::new();
            let probe = v3([l.x, l.y, 1000.0]);
            // SAFETY: forwarded; (place, float*, vector*), both alive through the call.
            let found = unsafe { self.call(n::GET_GROUND_Z_AND_NORMAL_FOR_3D_COORD, &[probe[0], probe[1], z.at(), normal.at()]) }.map(|r| out_b(&r)).unwrap_or(false);
            let ground = f32::from_bits(z.0[0] as u32);
            let landed = found && ground.is_finite() && ground.abs() < 5000.0;
            if !landed && l.since.elapsed() < Duration::from_secs(8) {
                r.landing = Some(l);
                return;
            }
            // SAFETY: as above.
            unsafe {
                let _ = self.call(n::FREEZE_ENTITY_POSITION, &[l.e[0], l.e[1], 0]);
                if landed {
                    let _ = self.put(l.e, [l.x, l.y, ground + 1.0]);
                }
            }
            cheats::note(what, if landed { Note::Done } else { Note::Failed("the ground did not load".into()) });
        }
    }

    /// The rounds a weapon is given with (GHST's).
    const WEAPON_AMMO: u32 = 250;

    /// Whether weapons are dropped at the player's feet (Give to: On the ground).
    fn given_as_pickup() -> bool {
        cheats::number("give_to") >= 1.0
    }

    /// What an engine row answered, as the menu's note (its own line in the log).
    fn engine_said(r: Result<String, String>) -> Result<Option<Note>, Why> {
        match r {
            Ok(line) => {
                tracing::info!(%line, "cheats engine");
                Ok(Some(Note::Done))
            }
            Err(why) => Err(Why::Failed(why)),
        }
    }

    /// The toggles kept up every update (the game forgets them, or they act on what happens now).
    fn every_update(id: &str) -> bool {
        matches!(id, "fast_run" | "slow" | "super_jump" | "noclip" | "explosive" | "one_shot" | "nos" | "juggernaut" | "peds_flee")
    }

    /// The title asked for its pads' reading: on its update thread, what was asked for is done,
    /// and what is switched on is kept on (each a few times a second; what the game forgets
    /// every update, each time).
    pub fn frame() {
        if !cheats::busy() {
            return;
        }
        let Ok(mut guard) = RUNNER.try_lock() else { return };
        let r = &mut *guard;
        let now = Instant::now();
        if r.last_tick.is_some_and(|t| now.duration_since(t) < Duration::from_millis(8)) {
            return;
        }
        r.last_tick = Some(now);
        r.frames += 1;
        match r.fps.1 {
            Some(at) if now.duration_since(at).as_secs_f32() >= 1.0 => r.fps = (r.frames, Some(now), (r.frames - r.fps.0) as f32 / now.duration_since(at).as_secs_f32()),
            None => r.fps = (r.frames, Some(now), 0.0),
            _ => {}
        }
        if !r.told_thread {
            r.told_thread = true;
            // SAFETY: no arguments.
            let id = unsafe { windows_sys::Win32::System::Threading::GetCurrentThreadId() };
            tracing::info!(thread = id, "cheats: run on the thread that asks for the pads' reading");
        }
        r.waiting.extend(cheats::take_asked().into_iter().map(|a| (a, now)));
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
                cheats::scripted_due(now.duration_since(since).as_secs_f32());
                r.waiting.extend(cheats::take_asked().into_iter().map(|a| (a, now)));
            }
        }
        // Asked for: done now, or kept while there is no player (10 s at most).
        let waiting = std::mem::take(&mut r.waiting);
        for (ask, since) in waiting {
            // SAFETY: on the title's thread (the pads' reading is asked for on its update).
            let result = unsafe {
                match ask {
                    Ask::Row(i) => game.act(r, i),
                    Ask::Ped(p) => match cheats::lists().peds.get(p) {
                        Some(ped) => game.start_swap(r, ped.hash, false, Subject::Ped(p)).map(|()| Some(Note::Working)),
                        None => Err(Why::NotHere),
                    },
                    // Spawning a vehicle and giving one weapon: the title's own functions.
                    Ask::Vehicle(v) => match cheats::lists().vehicles.get(v) {
                        Some(vehicle) => game.engine_for(Work::SpawnVehicle).and_then(|e| match e.spawn_vehicle(game, &vehicle.model) {
                            Ok(line) => {
                                tracing::info!(%line, "cheats engine");
                                Ok(Some(Note::Working))
                            }
                            Err(why) => Err(Why::Failed(why)),
                        }),
                        None => Err(Why::NotHere),
                    },
                    Ask::Weapon(w) => match cheats::lists().weapons.get(w) {
                        Some(weapon) => game.engine_for(Work::Weapon).and_then(|e| engine_said(e.give_weapon(game, weapon.hash, WEAPON_AMMO, given_as_pickup()))),
                        None => Err(Why::NotHere),
                    },
                }
            };
            match result {
                Ok(Some(note)) => cheats::note(Some(ask.into()), note),
                Ok(None) => {}
                Err(Why::NoPlayer) if now.duration_since(since) < Duration::from_secs(10) => r.waiting.push((ask, since)),
                Err(why) => cheats::note(Some(ask.into()), note_of(why)),
            }
        }
        // SAFETY: on the title's thread, as above.
        unsafe {
            game.keep_swap(r);
            game.keep_landing(r);
            // The engine's work that takes more than one update (a held spawn, a loading model,
            // the mission's bytes put back, money read back): its lines go to the log, and the
            // ones that say something did not work to the menu as well.
            if let Ok(e) = &game.engine {
                for line in e.keep(game) {
                    tracing::info!(%line, "cheats engine");
                    let lower = line.to_ascii_lowercase();
                    if lower.contains(" not ") || lower.contains("failed") || lower.contains("refused") {
                        cheats::note(None, Note::Failed(line));
                    }
                }
            }
        }
        // Toggles: the per-update ones each time; the rest twice a second; one switched off
        // undone once.
        let slow = r.last_slow.is_none_or(|t| now.duration_since(t) >= Duration::from_millis(500));
        let vitals_due = r.last_vitals.is_none_or(|t| now.duration_since(t) >= Duration::from_millis(250));
        if slow {
            r.last_slow = Some(now);
        }
        if vitals_due {
            r.last_vitals = Some(now);
        }
        for (i, row) in ROWS.iter().enumerate().filter(|(_, row)| row.kind == Kind::Toggle) {
            let on = cheats::on(row.id);
            let was = r.applied[i];
            let due = match row.id {
                "vitals" | "focus" => vitals_due,
                id if every_update(id) => true,
                _ => slow,
            };
            if !(on && (due || !was)) && !(was && !on) {
                continue;
            }
            // SAFETY: on the title's thread, as above.
            match unsafe { game.keep(r, row.id, on, was == on) } {
                Ok(()) => {
                    if was != on {
                        cheats::note(Some(Subject::Row(i)), Note::Done);
                    }
                    r.applied[i] = on;
                }
                Err(Why::NoPlayer) => {}
                Err(why) => {
                    if was != on {
                        cheats::note(Some(Subject::Row(i)), note_of(why));
                    }
                    r.applied[i] = on;
                }
            }
        }
        // The per-update numbers: traffic and people (none with Empty streets), and the power
        // multiplier of the vehicle the player is in.
        let empty = cheats::on("empty_streets");
        let traffic = if empty { 0.0 } else { cheats::number("traffic") };
        let peds = if empty { 0.0 } else { cheats::number("peds") };
        // SAFETY: on the title's thread, as above; each takes one float (or the vehicle and one).
        unsafe {
            if (traffic - 1.0).abs() > 1e-3 {
                for d in [n::SET_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME, n::SET_RANDOM_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME, n::SET_PARKED_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME] {
                    let _ = game.call(d, &[f(traffic.max(0.0))]);
                }
            }
            if (peds - 1.0).abs() > 1e-3 {
                for d in [n::SET_PED_DENSITY_MULTIPLIER_THIS_FRAME, n::SET_SCENARIO_PED_DENSITY_MULTIPLIER_THIS_FRAME] {
                    let _ = game.call(d, &[f(peds.max(0.0))]);
                }
            }
            let power = cheats::number("veh_power");
            if ((power - 1.0).abs() > 1e-3 || std::mem::take(&mut r.power_dirty))
                && let Ok(v) = game.my_vehicle()
            {
                let _ = game.call(n::SET_VEHICLE_CHEAT_POWER_INCREASE, &[v[0], v[1], f(power.clamp(1.0, 50.0))]);
            }
        }
        // The story's pins (relationship, criminal profile), given again every 2 s as the story
        // moves them.
        if r.last_pins.is_none_or(|t| now.duration_since(t) >= Duration::from_secs(2)) {
            r.last_pins = Some(now);
            let (rel, crim) = (cheats::number("relationship") as usize, cheats::number("criminal") as usize);
            // SAFETY: on the title's thread, as above.
            unsafe {
                if rel >= 1 {
                    let _ = game.relationship(rel);
                }
                if crim >= 1 {
                    let _ = game.criminal(crim);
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

    #[test]
    fn every_native_is_named_once_and_takes_few_slots() {
        let mut hashes: Vec<u64> = ALL.iter().map(|n| n.hash).collect();
        hashes.sort_unstable();
        let before = hashes.len();
        hashes.dedup();
        assert_eq!(hashes.len(), before, "a native listed twice");
        assert!(ALL.iter().all(|n| n.slots <= 9 && n.hash != 0));
    }

    #[test]
    fn rows_the_runner_reads_exist_and_attributes_parse() {
        for id in ["juggernaut_strength", "nos_strength", "traffic", "peds", "veh_power", "relationship", "criminal", "empty_streets", "waypoint"] {
            assert!(sixmoon_gpu::cheats::index(id).is_some(), "{id}");
        }
        for id in WEAPON_SETS.iter().map(|w| w.0).chain(DAMAGE_KINDS.iter().map(|d| d.0)) {
            assert!(sixmoon_gpu::cheats::index(id).is_some(), "{id}");
        }
        assert_eq!(attribute_of("attr_jason_focus"), Some((1, 3)));
        assert_eq!(attribute_of("attr_lucia_health"), Some((0, 0)));
        assert_eq!(attribute_of("attr_mandy_health"), None);
        let p = juggernaut_push([0.0, 0.0, 0.0], [3.0, 4.0, 0.0], 5.0).unwrap();
        assert!(p[0] > 0.0 && p[1] > 0.0 && p[2] > 0.0);
        assert!(juggernaut_push([0.0, 0.0, 0.0], [9.0, 0.0, 0.0], 5.0).is_none());
    }

    #[test]
    fn noclip_keys_move_ahead_to_the_sides_and_up() {
        // Looking along +Y: D goes to +X (right), A to -X, level; Shift straight up.
        let view = [0.0, 1.0, 0.0];
        assert_eq!(noclip_step(view, 0.0, 0.0, 0.0, 1.0), None);
        assert_eq!(noclip_step(view, 1.0, 0.0, 0.0, 2.0), Some([0.0, 2.0, 0.0]));
        assert_eq!(noclip_step(view, 0.0, 1.0, 0.0, 1.0), Some([1.0, 0.0, 0.0]));
        assert_eq!(noclip_step(view, 0.0, -1.0, 0.0, 1.0), Some([-1.0, 0.0, 0.0]));
        assert_eq!(noclip_step(view, 0.0, 0.0, 1.0, 1.0), Some([0.0, 0.0, 1.0]));
        // Looking down at a slope, sideways still stays flat.
        let s = noclip_step([0.6, 0.0, -0.8], 0.0, 1.0, 0.0, 1.0).unwrap();
        assert!(s[2] == 0.0 && s[1] < 0.0);
    }
}
