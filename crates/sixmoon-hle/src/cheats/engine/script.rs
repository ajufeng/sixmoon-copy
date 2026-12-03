//! Skip cutscene, skip mission and skip checkpoint on fail, as GHST Trainer ports them from VIper
//! (yrndeen/ghst-trainer `game_actions/viper_port.rs`, after viper-community/viper's `story` and
//! `cutscene`, GPL-3.0-or-later).
//!
//! - **Cutscene**: the animated scenes the title's scene manager holds (read under its own reader
//!   lock) that are cutscenes, starting or playing, and not skipped yet, are skipped through the
//!   title's own "can it be skipped" and "skip". When none could be, those the script has not marked
//!   skippable yet are so marked and tried again (VIper's forced path; [`Engine::force_scenes`]).
//! - **Mission**: the mission controller script's bytecode has a conditional jump that, armed, sends
//!   it down its "passed" path. The script's code is found among the running script threads (and
//!   the programs they import) by its name's hash; the 25 bytes there must be exactly the build's
//!   (or already armed) before anything is written; the payload goes in first and the jump is armed
//!   after it; 150 ms later the jump is put back, and 50 ms after that the payload (VIper's delays).
//! - **Checkpoint on fail**: two short changes in the controller and the fail screen's scripts, each
//!   checked against the bytes around it before it is written or undone; re-applied every two
//!   seconds while on, since a new mission loads its scripts anew.
//!
//! The scripts' bytes and where they go are in the data file, never here.

use std::time::{Duration, Instant};

use super::data::Data;
use super::{Engine, S, Work, mem};

/// What [`Engine::patch_checkpoint`] says when no mission's scripts are loaded.
const NOT_IN_MISSION: &str = "not loaded (not in a mission)";
/// VIper's delays: the armed jump is put back after this, and the payload after that.
const DISARM_AFTER: Duration = Duration::from_millis(150);
const RESTORE_AFTER: Duration = Duration::from_millis(50);
/// How often skip checkpoint is applied again while on (VIper's trainer: about 2 s).
const CHECKPOINT_EVERY: Duration = Duration::from_secs(2);

/// One change of skip checkpoint: in the script whose name hashes to `script`, `new` at `offset`,
/// where `around` (which begins `at` bytes before it) must be the build's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Patch {
    script: u32,
    offset: usize,
    at: usize,
    around: Vec<u8>,
    new: Vec<u8>,
}

/// Skip mission's change: in the controller script, the jump at `jump` (its third byte armed with
/// `arm`) and the payload right after it, where `original` must be the build's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Mission {
    script: u32,
    jump: usize,
    payload_at: usize,
    original: Vec<u8>,
    arm: u8,
    payload: Vec<u8>,
}

impl Mission {
    pub(super) fn load(d: &Data) -> Result<Mission, String> {
        let m = Mission {
            script: d.get("skip_mission.script")?,
            jump: d.get("skip_mission.jump")?,
            payload_at: d.get("skip_mission.payload_at")?,
            original: d.bytes("skip_mission.original")?,
            arm: d.get("skip_mission.arm")?,
            payload: d.bytes("skip_mission.payload")?,
        };
        // The payload follows the jump's three bytes and is as long as the rest of the original.
        if m.original.len() < 4 || m.payload_at != m.jump + 3 || m.payload.len() != m.original.len() - 3 {
            return Err("skip_mission in the trainer's data file does not hold together".into());
        }
        Ok(m)
    }
}

/// Skip checkpoint's changes: `skip_checkpoint.<n> = <script> | <offset> | <at> | <around> | <new>`.
pub(super) fn load_patches(d: &Data) -> Result<Vec<Patch>, String> {
    let patches = d
        .with_prefix("skip_checkpoint.")
        .map(|(key, value)| {
            let f: Vec<&str> = value.split('|').map(str::trim).collect();
            let bad = || format!("{key} in the trainer's data file does not read");
            let [script, offset, at, around, new] = f[..] else { return Err(bad()) };
            let int = |t: &str| super::data::int(t).and_then(|v| usize::try_from(v).ok());
            let p = Patch {
                script: int(script).and_then(|v| u32::try_from(v).ok()).ok_or_else(bad)?,
                offset: int(offset).ok_or_else(bad)?,
                at: int(at).ok_or_else(bad)?,
                around: super::data::bytes(around).ok_or_else(bad)?,
                new: super::data::bytes(new).ok_or_else(bad)?,
            };
            (p.at + p.new.len() <= p.around.len() && p.offset >= p.at).then_some(p).ok_or_else(bad)
        })
        .collect::<Result<Vec<Patch>, String>>()?;
    if patches.is_empty() {
        return Err("the trainer's data file has no skip_checkpoint".into());
    }
    Ok(patches)
}

/// Whether `buf` (the bytes around a change) is the build's (`Some(false)`), changed
/// (`Some(true)`), or neither.
pub(super) fn check_patch(buf: &[u8], p: &Patch) -> Option<bool> {
    let n = p.new.len();
    if buf.len() != p.around.len() || buf[..p.at] != p.around[..p.at] || buf[p.at + n..] != p.around[p.at + n..] {
        return None;
    }
    if buf[p.at..p.at + n] == p.around[p.at..p.at + n] {
        Some(false)
    } else if buf[p.at..p.at + n] == p.new[..] {
        Some(true)
    } else {
        None
    }
}

/// Whether `buf` (the bytes from the jump on) is the build's (`Some(false)`), armed or still holding
/// the payload (`Some(true)`), or neither.
pub(super) fn check_mission(buf: &[u8], m: &Mission) -> Option<bool> {
    if buf.len() != m.original.len() {
        return None;
    }
    if buf == m.original {
        Some(false)
    } else if buf[..2] == m.original[..2] && (buf[2] == m.arm || buf[2] == m.original[2]) && buf[3..] == m.payload[..] {
        Some(true)
    } else {
        None
    }
}

/// Skip mission, armed: where the controller's code is, and when to put each part back.
pub(super) struct Armed {
    code: usize,
    disarm_at: Option<Instant>,
    restore_at: Option<Instant>,
}

/// Skip checkpoint, on: when it was last applied, and whether "waiting for a mission" was said.
pub(super) struct Checkpoint {
    at: Instant,
    said: bool,
}

/// An animated scene as read from the manager.
struct Scene {
    id: u32,
    ptr: usize,
    state: u32,
    def_flags: u8,
    script_skippable: bool,
    was_skipped: bool,
}

super::data::layout!(
    /// A running script thread and its program, as VIper reads them.
    Threads = "script_thread" {
        program: usize, state: usize, live_min: u8, live_max: u8, id: usize, program_hash: usize, program_code: usize,
        program_code_len: usize, import_count: usize, imports: usize, import_stride: usize,
    }
);

super::data::layout!(
    /// The animated-scene manager, its groups' slots and a scene, as VIper reads them.
    Anim = "anim_scene" {
        group_count: usize, groups: usize, group_size: usize, slots: usize, slot_empty_from: u8, entries: usize,
        entry_size: usize, entry_id: usize, entry_scene: usize, ref_id: usize, definition: usize, state: usize,
        flags: usize, skippable_by_script: u8, was_skipped: u8, def_flags: usize, def_skippable: u8, def_cutscene: u8,
        state_starting: u32, state_playing: u32,
    }
);

impl Engine {
    /// The programs of the running script threads and those they import.
    fn programs(&self) -> Result<Vec<usize>, String> {
        let t = self.threads.clone()?;
        let table = mem::read_ptr(self.at(S::ScriptThreads)?).unwrap_or(0);
        let count = mem::read_u32(self.at(S::ScriptThreadCount)?).map_or(0, |v| usize::from(v as u16)).min(1024);
        if !mem::plausible(table) {
            return Err("the script thread table does not read".into());
        }
        let mut programs = Vec::new();
        for i in 0..count {
            let Some(thread) = mem::read_ptr(table + 8 * i).filter(|p| mem::plausible(*p)) else { continue };
            let id = mem::read_u32(thread + t.id).unwrap_or(0);
            let state = mem::read_u8(thread + t.state).unwrap_or(0);
            if id == 0 || !(t.live_min..=t.live_max).contains(&state) {
                continue;
            }
            if let Some(p) = mem::read_ptr(thread + t.program).filter(|p| mem::plausible(*p))
                && !programs.contains(&p)
            {
                programs.push(p);
            }
        }
        let mut i = 0;
        while i < programs.len() && programs.len() < 400 {
            let p = programs[i];
            i += 1;
            let n = mem::read_u32(p + t.import_count).unwrap_or(0) as usize;
            let imports = mem::read_ptr(p + t.imports).unwrap_or(0);
            if n == 0 || n > 1000 || !mem::plausible(imports) {
                continue;
            }
            for k in 0..n {
                if let Some(m) = mem::read_ptr(imports + t.import_stride * k).filter(|m| mem::plausible(*m))
                    && !programs.contains(&m)
                {
                    programs.push(m);
                }
            }
        }
        Ok(programs)
    }

    /// The code (address, length) of the loaded script whose name hashes to `hash`.
    fn script_code(&self, hash: u32) -> Option<(usize, usize)> {
        let t = self.threads.as_ref().ok()?;
        self.programs().ok()?.into_iter().filter(|p| mem::read_u32(p + t.program_hash) == Some(hash)).find_map(|p| {
            let code = mem::read_ptr(p + t.program_code).unwrap_or(0);
            let len = mem::read_u32(p + t.program_code_len).unwrap_or(0) as usize;
            (mem::plausible(code) && len > 0 && len < 32 << 20).then_some((code, len))
        })
    }

    /// Skip checkpoint's changes made (`on`) or undone, when every place reads as the build's or as
    /// changed; "applied", "already set" or [`NOT_IN_MISSION`].
    fn patch_checkpoint(&self, on: bool) -> Result<&'static str, String> {
        let patches = self.checkpoint.clone()?;
        let mismatch = || "skip checkpoint: the scripts' bytes are not this build's; nothing written".to_owned();
        let mut plan = Vec::new();
        for p in &patches {
            let Some((code, len)) = self.script_code(p.script) else { return Ok(NOT_IN_MISSION) };
            if p.offset + p.new.len() > len {
                return Err(mismatch());
            }
            let buf = mem::read_vec(code + p.offset - p.at, p.around.len()).ok_or("skip checkpoint: the scripts' bytes do not read")?;
            let is_set = check_patch(&buf, p).ok_or_else(mismatch)?;
            plan.push((code, p, is_set));
        }
        if plan.iter().all(|&(_, _, is_set)| is_set == on) {
            return Ok("already set");
        }
        for (code, p, is_set) in plan {
            if is_set == on {
                continue;
            }
            let bytes = if on { &p.new[..] } else { &p.around[p.at..p.at + p.new.len()] };
            if !mem::write(code + p.offset, bytes) {
                return Err("skip checkpoint: the scripts' bytes could not be written".into());
            }
        }
        Ok("applied")
    }

    /// Skip checkpoint on fail, on or off.
    ///
    /// # Safety
    /// On the title's update thread.
    pub(super) unsafe fn checkpoint_toggle(&self, on: bool) -> Result<String, String> {
        if let Some(why) = self.missing(Work::SkipCheckpoint) {
            return Err(why);
        }
        let status = self.patch_checkpoint(on)?;
        self.state().checkpoint = on.then(|| Checkpoint { at: Instant::now(), said: status == NOT_IN_MISSION });
        Ok(match (on, status) {
            (true, NOT_IN_MISSION) => "Skip checkpoint on fail: on; no mission is loaded, so it is applied when one is.".to_owned(),
            (true, _) => "Skip checkpoint on fail: on.".to_owned(),
            (false, _) => "Skip checkpoint on fail: off.".to_owned(),
        })
    }

    /// Skip checkpoint, while on: applied again every two seconds (a new mission's scripts).
    ///
    /// # Safety
    /// On the title's update thread.
    pub(super) unsafe fn keep_checkpoint(&self, now: Instant, lines: &mut Vec<String>) {
        let said = match &self.state().checkpoint {
            Some(c) if now.saturating_duration_since(c.at) >= CHECKPOINT_EVERY => c.said,
            _ => return,
        };
        let result = self.patch_checkpoint(true);
        let mut state = self.state();
        let Some(c) = state.checkpoint.as_mut() else { return };
        c.at = now;
        match result {
            Ok("applied") => {
                c.said = false;
                lines.push("Skip checkpoint on fail: applied to this mission.".into());
            }
            Ok(NOT_IN_MISSION) if !said => {
                c.said = true;
                tracing::info!("cheats engine: skip checkpoint: the mission ended; waiting for the next");
            }
            Ok(_) => {}
            Err(why) => tracing::warn!(%why, "cheats engine: skip checkpoint"),
        }
    }

    /// Skip mission: the controller's jump armed for a moment ([`Engine::keep_skip_mission`]).
    ///
    /// # Safety
    /// On the title's update thread.
    pub(super) unsafe fn mission(&self) -> Result<String, String> {
        if let Some(why) = self.missing(Work::SkipMission) {
            return Err(why);
        }
        let m = self.mission.clone()?;
        if self.state().armed.is_some() {
            return Ok("Skip mission: already armed.".into());
        }
        let Some((code, len)) = self.script_code(m.script) else { return Err("No mission is active.".into()) };
        let mismatch = || "skip mission: the script's bytes are not this build's; nothing written".to_owned();
        if len < m.jump + m.original.len() {
            return Err(mismatch());
        }
        let buf = mem::read_vec(code + m.jump, m.original.len()).ok_or("skip mission: the script's bytes do not read")?;
        match check_mission(&buf, &m) {
            None => return Err(mismatch()),
            Some(true) => return Ok("Skip mission: already armed.".into()),
            Some(false) => {}
        }
        if !mem::write(code + m.payload_at, &m.payload) {
            return Err("skip mission: the script's bytes could not be written".into());
        }
        std::sync::atomic::fence(std::sync::atomic::Ordering::SeqCst);
        if !mem::write(code + m.jump + 2, &[m.arm]) {
            // The payload alone does nothing; it is put back.
            let _ = mem::write(code + m.payload_at, &m.original[3..]);
            return Err("skip mission: the jump could not be armed".into());
        }
        self.state().armed = Some(Armed { code, disarm_at: Some(Instant::now() + DISARM_AFTER), restore_at: None });
        tracing::info!("cheats engine: skip mission armed");
        Ok("Skip mission armed.".into())
    }

    /// Skip mission's bytes put back after VIper's delays (or let go of when the script is gone).
    ///
    /// # Safety
    /// On the title's update thread.
    pub(super) unsafe fn keep_skip_mission(&self, now: Instant) {
        let Ok(m) = self.mission.as_ref() else { return };
        let (code, disarm_at, restore_at) = match &self.state().armed {
            Some(a) => (a.code, a.disarm_at, a.restore_at),
            None => return,
        };
        let still = self.script_code(m.script).is_some_and(|(c, len)| c == code && len >= m.jump + m.original.len());
        let mut state = self.state();
        if let Some(at) = disarm_at
            && now >= at
        {
            if still {
                let _ = mem::write(code + m.jump + 2, &[m.original[2]]);
                std::sync::atomic::fence(std::sync::atomic::Ordering::SeqCst);
                state.armed = Some(Armed { code, disarm_at: None, restore_at: Some(now + RESTORE_AFTER) });
            } else {
                state.armed = None;
            }
            return;
        }
        if let Some(at) = restore_at
            && now >= at
        {
            if still {
                let _ = mem::write(code + m.payload_at, &m.original[3..]);
            }
            state.armed = None;
            tracing::info!(restored = still, "cheats engine: skip mission's script bytes put back");
        }
    }

    /// The scenes the title's scene manager holds, read under its reader lock.
    ///
    /// # Safety
    /// On the title's update thread.
    unsafe fn read_scenes(&self) -> Result<Vec<Scene>, String> {
        let a = self.anim.clone()?;
        let manager = mem::read_ptr(self.at(S::AnimSceneManager)?).unwrap_or(0);
        if !mem::plausible(manager) {
            return Ok(Vec::new());
        }
        let (lock, enter, leave) = (self.at(S::AnimSceneManagerLock)?, self.at(S::ReadLockEnter)?, self.at(S::ReadLockLeave)?);
        let mut guard = 0usize;
        // SAFETY: the title's reader lock on its scene manager, found as GHST finds it: (guard out, lock).
        unsafe { std::mem::transmute::<usize, unsafe extern "system" fn(*mut usize, usize)>(enter)(&raw mut guard, lock) };
        let mut out = Vec::new();
        let groups = mem::read_u32(manager + a.group_count).unwrap_or(0) as usize;
        let base = mem::read_ptr(manager + a.groups).unwrap_or(0);
        if mem::plausible(base) && groups <= 64 {
            for g in 0..groups {
                let group = base + a.group_size * g;
                for j in 0..a.slots {
                    if mem::read_u8(group + j).is_none_or(|b| b >= a.slot_empty_from) {
                        continue;
                    }
                    let entry = group + a.entries + a.entry_size * j;
                    let Some(scene) = mem::read_ptr(entry + a.entry_scene).filter(|s| mem::plausible(*s)) else { continue };
                    let def = mem::read_ptr(scene + a.definition).unwrap_or(0);
                    let flags = mem::read_u8(scene + a.flags).unwrap_or(0);
                    out.push(Scene {
                        id: mem::read_u32(entry + a.entry_id).unwrap_or(0),
                        ptr: scene,
                        state: mem::read_u32(scene + a.state).unwrap_or(0),
                        def_flags: if mem::plausible(def) { mem::read_u8(def + a.def_flags).unwrap_or(0) } else { 0 },
                        script_skippable: flags & a.skippable_by_script != 0,
                        was_skipped: flags & a.was_skipped != 0,
                    });
                }
            }
        }
        // SAFETY: as above: the same lock let go of.
        unsafe { std::mem::transmute::<usize, unsafe extern "system" fn(usize)>(leave)(lock) };
        Ok(out)
    }

    /// Skips the cutscenes among `scenes` the title says can be; `force` marks them skippable first.
    ///
    /// # Safety
    /// On the title's update thread.
    unsafe fn skip_scenes(&self, scenes: &[Scene], force: bool) -> Result<u32, String> {
        let a = self.anim.clone()?;
        if a.ref_id + 4 > 16 || !a.ref_id.is_multiple_of(4) {
            return Err("anim_scene.ref_id in the trainer's data file is not in a scene reference".into());
        }
        let (can_skip, skip) = (self.at(S::AnimSceneCanSkip)?, self.at(S::AnimSceneSkip)?);
        let mut n = 0;
        for s in scenes {
            let cutscene = s.def_flags & (a.def_cutscene | a.def_skippable) != 0 && (a.state_starting..=a.state_playing).contains(&s.state);
            if !cutscene || s.was_skipped {
                continue;
            }
            if force
                && !s.script_skippable
                && let Some(b) = mem::read_u8(s.ptr + a.flags)
            {
                let _ = mem::write(s.ptr + a.flags, &[b | a.skippable_by_script]);
            }
            let mut r = [0u32; 4];
            r[a.ref_id / 4] = s.id;
            // SAFETY: the title's own check and skip of a scene by its reference, found as GHST
            // finds them; the reference lives through both calls.
            unsafe {
                if std::mem::transmute::<usize, unsafe extern "system" fn(*const [u32; 4]) -> u8>(can_skip)(&r) != 0 {
                    std::mem::transmute::<usize, unsafe extern "system" fn(*const [u32; 4])>(skip)(&r);
                    n += 1;
                }
            }
        }
        Ok(n)
    }

    /// Skip cutscene: every cutscene playing that can be skipped; when none could, those not yet
    /// marked skippable are marked and tried again (unless [`Engine::force_scenes`] is off).
    ///
    /// # Safety
    /// On the title's update thread.
    pub(super) unsafe fn cutscene(&self) -> Result<String, String> {
        if let Some(why) = self.missing(Work::SkipCutscene) {
            return Err(why);
        }
        // SAFETY: forwarded.
        let scenes = unsafe { self.read_scenes() }?;
        // SAFETY: forwarded.
        let mut n = unsafe { self.skip_scenes(&scenes, false) }?;
        let force = self.force_scenes.load(std::sync::atomic::Ordering::Relaxed);
        let forced = n == 0 && force;
        if forced {
            // SAFETY: forwarded.
            n = unsafe { self.skip_scenes(&scenes, true) }?;
        }
        tracing::info!(scenes = scenes.len(), skipped = n, forced, "cheats engine: skip cutscene");
        if n > 0 {
            Ok(format!("Skipped {n} cutscene{}{}.", if n == 1 { "" } else { "s" }, if forced { " (forced)" } else { "" }))
        } else {
            Err("No cutscene could be skipped now (none is playing).".into())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data() -> Data {
        // Made-up script bytes, not the title's.
        Data::parse(
            "skip_mission.script = 0x1234\n\
             skip_mission.jump = 0x10\n\
             skip_mission.payload_at = 0x13\n\
             skip_mission.original = 01 02 03 04 05 06\n\
             skip_mission.arm = 0x99\n\
             skip_mission.payload = AA BB CC\n\
             skip_checkpoint.1 = 0x1234 | 0x40 | 2 | 10 11 12 13 14 | EE\n\
             skip_checkpoint.2 = 0x5678 | 0x8 | 1 | 20 21 22 | F0 F1\n",
        )
        .unwrap()
    }

    #[test]
    fn the_mission_change_reads_and_tells_its_states_apart() {
        let m = Mission::load(&data()).unwrap();
        assert_eq!((m.script, m.jump, m.payload_at, m.arm), (0x1234, 0x10, 0x13, 0x99));
        assert_eq!(check_mission(&[1, 2, 3, 4, 5, 6], &m), Some(false), "the build's");
        assert_eq!(check_mission(&[1, 2, 0x99, 0xAA, 0xBB, 0xCC], &m), Some(true), "armed");
        assert_eq!(check_mission(&[1, 2, 3, 0xAA, 0xBB, 0xCC], &m), Some(true), "disarmed, payload still in");
        assert_eq!(check_mission(&[0, 2, 3, 4, 5, 6], &m), None, "another build");
        assert_eq!(check_mission(&[1, 2, 3, 4, 5], &m), None, "cut short");
        // A payload that does not follow the jump, or is not as long as the rest, is refused.
        let bad = Data::parse("skip_mission.script = 1\nskip_mission.jump = 0\nskip_mission.payload_at = 4\nskip_mission.original = 01 02 03 04\nskip_mission.arm = 0\nskip_mission.payload = 05\n").unwrap();
        assert!(Mission::load(&bad).is_err());
    }

    #[test]
    fn checkpoint_changes_read_and_are_checked_around_them() {
        let patches = load_patches(&data()).unwrap();
        assert_eq!(patches.len(), 2);
        let p = &patches[0];
        assert_eq!((p.script, p.offset, p.at), (0x1234, 0x40, 2));
        assert_eq!(check_patch(&[0x10, 0x11, 0x12, 0x13, 0x14], p), Some(false));
        assert_eq!(check_patch(&[0x10, 0x11, 0xEE, 0x13, 0x14], p), Some(true));
        assert_eq!(check_patch(&[0x10, 0x11, 0x55, 0x13, 0x14], p), None, "neither");
        assert_eq!(check_patch(&[0x00, 0x11, 0xEE, 0x13, 0x14], p), None, "not the bytes around it");
        let q = &patches[1];
        assert_eq!(check_patch(&[0x20, 0xF0, 0xF1], q), Some(true));
        assert_eq!(check_patch(&[0x20, 0x21, 0x22], q), Some(false));
        // A change past the bytes around it, or none at all, is refused.
        assert!(load_patches(&Data::parse("skip_checkpoint.1 = 1 | 8 | 2 | 10 11 | EE\n").unwrap()).is_err());
        assert!(load_patches(&Data::parse("skip_checkpoint.1 = 1 | 1 | 2 | 10 11 12 | EE\n").unwrap()).is_err(), "before the script's start");
        assert!(load_patches(&Data::default()).is_err());
    }
}
