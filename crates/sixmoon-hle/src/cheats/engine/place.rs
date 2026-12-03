//! Putting things down: the decisions behind setting a spawned vehicle on the ground or a boat on the
//! water, platform-free so they are tested anywhere; the engine reads the title and does what these
//! say, on the title's thread, one update at a time.
//!
//! After GHST Trainer's `place.rs` (yrndeen/ghst-trainer, GPL-3.0-or-later), itself after VIper's
//! runtime (viper-community/viper, `game.rs`, GPL-3.0-or-later). GHST counts the title's updates;
//! sixmoon's runner has no update number, so the waits here are times.

use std::time::{Duration, Instant};

/// How long a spawn waits for its vehicle to show up in the world (GHST: 300 updates, about 5 s).
pub(super) const SPAWN_WAIT: Duration = Duration::from_secs(5);
/// How long a vehicle's model is asked for before the spawn (GHST's hold).
pub(super) const MODEL_HOLD: Duration = Duration::from_millis(2000);
/// How long a companion's model may take to load (GHST: 300 updates).
pub(super) const MODEL_WAIT: Duration = Duration::from_secs(5);
/// A probe for the ground starts this far above where it looks.
pub(super) const PROBE_ABOVE: f32 = 50.0;
/// Where a vehicle is set above the ground found.
pub(super) const VEHICLE_ABOVE_GROUND: f32 = 0.5;
/// A spawned vehicle this far above the ground after the title's own settling is set down.
pub(super) const STILL_IN_THE_AIR: f32 = 1.5;
/// A spawned vehicle is looked for this near the player.
pub(super) const SPAWN_NEAR: f32 = 40.0;
/// A boat is spawned only with water this near the player; the probes go out in rings this far
/// apart, eight to a ring.
pub(super) const WATER_NEAR: f32 = 40.0;
pub(super) const WATER_RING: f32 = 10.0;
/// A boat is set this far above the water's surface.
pub(super) const BOAT_ABOVE_WATER: f32 = 0.5;
/// Water the ground is above by more than this is not open water (a lake under a road).
pub(super) const WATER_UNDER_GROUND: f32 = 0.5;
/// Coordinates the map can have: the world is far smaller than this.
pub(super) const WORLD_EDGE: f32 = 20_000.0;

/// A world position from an entity's packed one (`f32 x rem, f32 y rem, f32 z, i16 cell x, i16 cell
/// y`; world = rem + `cell` * cell index).
pub(super) fn unpack(packed: &[u8; 16], cell: f32) -> [f32; 3] {
    let f = |i: usize| f32::from_le_bytes([packed[i], packed[i + 1], packed[i + 2], packed[i + 3]]);
    let c = |i: usize| f32::from(i16::from_le_bytes([packed[i], packed[i + 1]]));
    [f(0) + cell * c(12), f(4) + cell * c(14), f(8)]
}

/// A height the terrain height map gives, if it is one (it gives 0 where it is not loaded).
pub(super) fn terrain(h: f32) -> Option<f32> {
    (h != 0.0 && h.is_finite()).then_some(h)
}

/// The ground under a spawned vehicle: the collision probe, else the terrain height map, else the
/// player's height.
pub(super) fn ground_for_spawn(probe: Option<f32>, terrain_height: Option<f32>, player_z: f32) -> (f32, &'static str) {
    match (probe.filter(|z| z.is_finite()), terrain_height) {
        (Some(z), _) => (z, "the collision probe"),
        (None, Some(h)) => (h, "the terrain height map"),
        (None, None) => (player_z, "the player's height"),
    }
}

/// Where the water is probed for a boat around `at`: rings out to [`WATER_NEAR`], nearest first. Not
/// under the player, so a boat is never set on top of them.
pub(super) fn water_probes(at: [f32; 3]) -> Vec<[f32; 2]> {
    let mut out = Vec::new();
    let rings = (WATER_NEAR / WATER_RING) as usize;
    for ring in 1..=rings {
        let r = WATER_RING * ring as f32;
        for k in 0..8 {
            let a = std::f32::consts::FRAC_PI_4 * k as f32;
            out.push([at[0] + r * a.cos(), at[1] + r * a.sin()]);
        }
    }
    out
}

/// The water surface at a probe, if it is open water: water was found there, and the ground (if the
/// probe found any) is not above it.
pub(super) fn open_water(water: Option<f32>, ground: Option<f32>) -> Option<f32> {
    let h = water.filter(|h| h.is_finite() && h.abs() < WORLD_EDGE)?;
    ground.filter(|g| g.is_finite()).is_none_or(|g| g <= h + WATER_UNDER_GROUND).then_some(h)
}

/// A vehicle spawn waiting for its vehicle to show up in the world.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct SpawnWatch {
    /// The model's key and name.
    pub(super) key: u64,
    pub(super) name: String,
    /// The vehicles of that model there were before the spawn.
    pub(super) before: Vec<usize>,
    pub(super) since: Instant,
    /// A boat's: the water surface it is set on (x, y, height); else it is set on the ground.
    pub(super) water: Option<[f32; 3]>,
}

impl SpawnWatch {
    /// The spawned vehicle among `seen` (address, position, in the world yet) of its model: a new one
    /// in the world, the nearest to `player` within [`SPAWN_NEAR`].
    pub(super) fn pick(&self, seen: &[(usize, [f32; 3], bool)], player: [f32; 3]) -> Option<usize> {
        let d2 = |p: [f32; 3]| (0..3).map(|i| (p[i] - player[i]).powi(2)).sum::<f32>();
        seen.iter()
            .filter(|(at, p, in_world)| *in_world && !self.before.contains(at) && d2(*p) <= SPAWN_NEAR * SPAWN_NEAR)
            .min_by(|a, b| d2(a.1).total_cmp(&d2(b.1)))
            .map(|(at, _, _)| *at)
    }

    pub(super) fn expired(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.since) >= SPAWN_WAIT
    }
}

/// A heading (radians, 0 along +y) from an entity's forward axis.
pub(super) fn heading(forward_x: f32, forward_y: f32) -> f32 {
    (-forward_x).atan2(forward_y)
}

/// `metres` ahead of `at` along `heading`.
pub(super) fn ahead(at: [f32; 3], heading: f32, metres: f32) -> [f32; 3] {
    [at[0] - heading.sin() * metres, at[1] + heading.cos() * metres, at[2]]
}

pub(super) fn distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// A model's key in the title: the low 64 bits of MurmurHash3_x64_128 (seed 0) of its lower-cased
/// name, as the title's own vehicle cheats hand their models' keys (GHST's `model_key`, after
/// kylepelham/El1xr's finding, GPL-3.0). The hash is Austin Appleby's public-domain algorithm.
pub(super) fn model_key(name: &str) -> u64 {
    murmur3_x64_128_low(&name.to_ascii_lowercase().into_bytes())
}

/// The first 64 bits (h1) of MurmurHash3_x64_128 of `data` with seed 0.
fn murmur3_x64_128_low(data: &[u8]) -> u64 {
    const C1: u64 = 0x87c3_7b91_1142_53d5;
    const C2: u64 = 0x4cf5_ad43_2745_937f;
    fn fmix(mut k: u64) -> u64 {
        k ^= k >> 33;
        k = k.wrapping_mul(0xff51_afd7_ed55_8ccd);
        k ^= k >> 33;
        k = k.wrapping_mul(0xc4ce_b9fe_1a85_ec53);
        k ^ (k >> 33)
    }
    let mix1 = |k: u64| k.wrapping_mul(C1).rotate_left(31).wrapping_mul(C2);
    let mix2 = |k: u64| k.wrapping_mul(C2).rotate_left(33).wrapping_mul(C1);
    let word = |bytes: &[u8]| bytes.iter().rev().fold(0u64, |v, &b| v << 8 | u64::from(b));
    let (mut h1, mut h2) = (0u64, 0u64);
    let blocks = data.chunks_exact(16);
    let tail = blocks.remainder();
    for block in blocks {
        h1 ^= mix1(word(&block[..8]));
        h1 = h1.rotate_left(27).wrapping_add(h2).wrapping_mul(5).wrapping_add(0x52dc_e729);
        h2 ^= mix2(word(&block[8..]));
        h2 = h2.rotate_left(31).wrapping_add(h1).wrapping_mul(5).wrapping_add(0x3849_5ab5);
    }
    if tail.len() > 8 {
        h2 ^= mix2(word(&tail[8..]));
    }
    if !tail.is_empty() {
        h1 ^= mix1(word(&tail[..tail.len().min(8)]));
    }
    h1 ^= data.len() as u64;
    h2 ^= data.len() as u64;
    h1 = h1.wrapping_add(h2);
    h2 = h2.wrapping_add(h1);
    h1 = fmix(h1);
    h2 = fmix(h2);
    h1.wrapping_add(h2)
}

/// Whether `name` can be a model's name: letters, digits and `_`, 64 at most.
pub(super) fn model_name(name: &str) -> bool {
    (1..=64).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packed_positions_unpack_with_their_cells() {
        let mut b = [0u8; 16];
        b[0..4].copy_from_slice(&1.5f32.to_le_bytes());
        b[4..8].copy_from_slice(&(-2.0f32).to_le_bytes());
        b[8..12].copy_from_slice(&30.25f32.to_le_bytes());
        b[12..14].copy_from_slice(&10i16.to_le_bytes());
        b[14..16].copy_from_slice(&(-3i16).to_le_bytes());
        assert_eq!(unpack(&b, 32.0), [321.5, -98.0, 30.25]);
    }

    #[test]
    fn a_spawn_stands_on_the_probe_else_the_terrain_else_the_players_height() {
        assert_eq!(terrain(0.0), None);
        assert_eq!(terrain(f32::NAN), None);
        assert_eq!(ground_for_spawn(Some(4.0), Some(3.0), 9.0), (4.0, "the collision probe"));
        assert_eq!(ground_for_spawn(None, terrain(3.0), 9.0), (3.0, "the terrain height map"));
        assert_eq!(ground_for_spawn(Some(f32::NAN), None, 9.0), (9.0, "the player's height"));
    }

    #[test]
    fn the_spawned_vehicle_is_the_new_one_nearest_the_player() {
        let since = Instant::now();
        let w = SpawnWatch { key: 7, name: "x".into(), before: vec![0x100], since, water: None };
        let me = [0.0, 0.0, 0.0];
        let seen = [
            (0x100, [1.0, 0.0, 0.0], true),   // there before
            (0x200, [10.0, 0.0, 0.0], true),  // new, farther
            (0x300, [5.0, 0.0, 0.0], false),  // new, not in the world yet
            (0x400, [6.0, 0.0, 0.0], true),   // new, nearest in the world
            (0x500, [300.0, 0.0, 0.0], true), // new, too far
        ];
        assert_eq!(w.pick(&seen, me), Some(0x400));
        assert_eq!(w.pick(&seen[..1], me), None);
        assert!(!w.expired(since + SPAWN_WAIT - Duration::from_millis(1)));
        assert!(w.expired(since + SPAWN_WAIT));
    }

    #[test]
    fn water_is_probed_nearest_first_and_must_be_open() {
        let p = water_probes([100.0, 50.0, 3.0]);
        assert_eq!(p.len(), 8 * 4);
        let d = |q: [f32; 2]| ((q[0] - 100.0).powi(2) + (q[1] - 50.0).powi(2)).sqrt();
        assert!((d(p[0]) - WATER_RING).abs() < 1e-3, "not under the player");
        assert!(p.windows(2).all(|w| d(w[0]) <= d(w[1]) + 1e-3));
        assert!((d(p[p.len() - 1]) - WATER_NEAR).abs() < 1e-3);
        assert_eq!(open_water(Some(0.2), Some(-4.0)), Some(0.2), "sea over the seabed");
        assert_eq!(open_water(Some(0.2), None), Some(0.2));
        assert_eq!(open_water(Some(0.2), Some(0.6)), Some(0.2), "a shore within the margin");
        assert_eq!(open_water(Some(0.2), Some(12.0)), None, "water under a road");
        assert_eq!(open_water(None, Some(1.0)), None);
        assert_eq!(open_water(Some(f32::NAN), None), None);
    }

    #[test]
    fn ahead_is_along_the_heading() {
        // Facing +y: forward (0, 1).
        let h = heading(0.0, 1.0);
        assert!(h.abs() < 1e-6);
        let p = ahead([1.0, 2.0, 3.0], h, 3.0);
        assert!((p[0] - 1.0).abs() < 1e-5 && (p[1] - 5.0).abs() < 1e-5 && p[2] == 3.0);
        // Facing +x: forward (1, 0).
        let p = ahead([0.0, 0.0, 0.0], heading(1.0, 0.0), 2.0);
        assert!((p[0] - 2.0).abs() < 1e-5 && p[1].abs() < 1e-5);
        assert!((distance([0.0, 0.0, 0.0], [3.0, 4.0, 0.0]) - 5.0).abs() < 1e-6);
    }

    /// MurmurHash3_x64_128 (seed 0), its first 64 bits, of two public strings: as the reference
    /// implementation and Python's `mmh3` give them.
    const MURMUR3_HELLO: u64 = 0xcbd8_a7b3_41bd_9b02;
    const MURMUR3_FOX: u64 = 0xe34b_bc7b_bc07_1b6c;

    #[test]
    fn model_keys_are_murmur3_of_the_lower_cased_name() {
        // MurmurHash3_x64_128, seed 0: the empty input hashes to zero; "hello" to the reference
        // implementation's first half.
        assert_eq!(murmur3_x64_128_low(b""), 0);
        assert_eq!(model_key("hello"), MURMUR3_HELLO);
        assert_eq!(model_key("HeLLo"), MURMUR3_HELLO);
        // Past one block and into the second half of a tail.
        assert_eq!(murmur3_x64_128_low(b"The quick brown fox jumps over the lazy dog"), MURMUR3_FOX);
        assert_eq!(model_key("The Quick Brown Fox"), murmur3_x64_128_low(b"the quick brown fox"));
        assert!(model_name("sanchez2") && !model_name("not a name") && !model_name(""));
    }
}
