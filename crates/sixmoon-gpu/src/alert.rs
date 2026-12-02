//! Clear problems said on the picture while the game runs: Windows out of committed memory
//! (the memory guard waited 15 s), the RAM full (Windows pages to the disk) and other programs
//! holding much of the card's memory (OBS, a browser). Each shows for [`SHOWN_FOR`] as a card at
//! the top of the picture (`host::menu`, in the menu's language), no sooner than [`AGAIN_MS`]
//! after it last showed, and is said in the log as `in-game alert: <name>` (the launcher reads
//! that after a crash to say what went wrong). `SIXMOON_ALERTS=0`: none; `SIXMOON_ALERTS=test-card`
//! (`test-ram`, `test-commit`): that one, once, half a minute into the run (to see how it looks).

use std::sync::atomic::{AtomicU64, AtomicU8, Ordering};
use std::time::Duration;

/// A problem to say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    /// Windows has (almost) no committed memory left.
    Commit = 1,
    /// The RAM is (almost) full.
    Ram = 2,
    /// Other programs hold much of the card's memory.
    Card = 3,
}

impl Kind {
    fn of(n: u8) -> Option<Kind> {
        match n {
            1 => Some(Kind::Commit),
            2 => Some(Kind::Ram),
            3 => Some(Kind::Card),
            _ => None,
        }
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            Kind::Commit => "commit",
            Kind::Ram => "ram",
            Kind::Card => "card",
        }
    }
}

/// How long an alert shows.
pub(crate) const SHOWN_FOR: Duration = Duration::from_secs(15);
/// The same alert again no sooner than this after it showed.
const AGAIN_MS: u64 = 10 * 60_000;
/// How often the PC's memory is looked at ([`poll`]).
const POLL_MS: u64 = 2_000;
/// Looks in a row a shortage must last before it is said (a moment's peak is not).
const LOOKS: u8 = 3;

/// The alert waiting to show (a [`Kind`] as its number; 0: none).
static PENDING: AtomicU8 = AtomicU8::new(0);
/// When each kind last showed (ms, [`crate::host::now_ms`]; 0: never).
static LAST: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];
/// When the PC's memory was last looked at.
static POLLED: AtomicU64 = AtomicU64::new(0);
/// Looks in a row each kind was short.
static SHORT: [AtomicU8; 4] = [const { AtomicU8::new(0) }; 4];
/// Extra GB of the card's memory other programs hold, at the last look (for the text).
static CARD_TAKEN_MB: AtomicU64 = AtomicU64::new(0);

fn off() -> bool {
    std::env::var_os("SIXMOON_ALERTS").is_some_and(|v| v == "0")
}

/// `kind` is to be said, unless it showed less than [`AGAIN_MS`] ago or another is waiting.
pub(crate) fn raise(kind: Kind) {
    if off() {
        return;
    }
    let now = crate::host::now_ms();
    if !due(LAST[kind as usize].load(Ordering::Relaxed), now) {
        return;
    }
    if PENDING.compare_exchange(0, kind as u8, Ordering::Relaxed, Ordering::Relaxed).is_ok() {
        tracing::warn!(alert = kind.name(), card_taken_mb = CARD_TAKEN_MB.load(Ordering::Relaxed), "in-game alert: {}", kind.name());
    }
}

/// Whether an alert last shown at `last` (0: never) may show again at `now`.
fn due(last: u64, now: u64) -> bool {
    last == 0 || now.saturating_sub(last) >= AGAIN_MS
}

/// The alert to show now, if one waits: taken, and noted as shown.
pub(crate) fn take() -> Option<Kind> {
    let kind = Kind::of(PENDING.swap(0, Ordering::Relaxed))?;
    LAST[kind as usize].store(crate::host::now_ms().max(1), Ordering::Relaxed);
    Some(kind)
}

/// The GB of the card's memory other programs hold, at the last look.
pub(crate) fn card_taken_gb() -> f64 {
    CARD_TAKEN_MB.load(Ordering::Relaxed) as f64 / 1024.0
}

/// Whether the RAM is short: less free than 768 MB or 4% of it.
pub(crate) fn ram_short(free: u64, total: u64) -> bool {
    total != 0 && free < (768u64 << 20).max(total / 25)
}

/// What of the card's memory other programs hold, if it is much: the card's own memory less
/// what Windows lets this game use (`budget`), past what Windows itself keeps (about a tenth),
/// when that is 1.5 GB or more and a fifth of the card or more.
pub(crate) fn card_taken(dedicated: u64, budget: u64) -> Option<u64> {
    if dedicated < (4u64 << 30) || budget == 0 {
        return None;
    }
    let taken = dedicated.saturating_sub(budget).saturating_sub(dedicated / 10);
    (taken >= (3u64 << 29) && taken >= dedicated / 5).then_some(taken)
}

/// Counts a look at a shortage of `kind`: whether it has lasted [`LOOKS`] looks.
fn lasted(kind: Kind, short: bool) -> bool {
    let n = &SHORT[kind as usize];
    if !short {
        n.store(0, Ordering::Relaxed);
        return false;
    }
    n.fetch_add(1, Ordering::Relaxed).saturating_add(1) >= LOOKS
}

/// Looks at the PC's memory every [`POLL_MS`] (called with each frame shown) and raises what
/// is short. `card`: the card's own memory and Windows' budget for this game, when known.
pub(crate) fn poll(card: impl FnOnce() -> Option<(u64, u64)>) {
    if off() {
        return;
    }
    let now = crate::host::now_ms();
    let last = POLLED.load(Ordering::Relaxed);
    test(now);
    if now.saturating_sub(last) < POLL_MS || POLLED.compare_exchange(last, now, Ordering::Relaxed, Ordering::Relaxed).is_err() {
        return;
    }
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    // SAFETY: plain data the call fills in.
    let mut m: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    m.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
    // SAFETY: a sized structure.
    if unsafe { GlobalMemoryStatusEx(&mut m) } != 0 && lasted(Kind::Ram, ram_short(m.ullAvailPhys, m.ullTotalPhys)) {
        raise(Kind::Ram);
    }
    let taken = card().and_then(|(dedicated, budget)| card_taken(dedicated, budget));
    if let Some(taken) = taken {
        CARD_TAKEN_MB.store(taken >> 20, Ordering::Relaxed);
    }
    if lasted(Kind::Card, taken.is_some()) {
        raise(Kind::Card);
    }
}

/// `SIXMOON_ALERTS=test-<name>`: that alert, once, [`TEST_AFTER_MS`] after the first poll.
fn test(now: u64) {
    static FIRST: AtomicU64 = AtomicU64::new(0);
    static DONE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    const TEST_AFTER_MS: u64 = 30_000;
    let first = match FIRST.compare_exchange(0, now.max(1), Ordering::Relaxed, Ordering::Relaxed) {
        Ok(_) => now.max(1),
        Err(first) => first,
    };
    if DONE.load(Ordering::Relaxed) || now.saturating_sub(first) < TEST_AFTER_MS {
        return;
    }
    DONE.store(true, Ordering::Relaxed);
    let asked = std::env::var("SIXMOON_ALERTS").unwrap_or_default();
    if let Some(kind) = [Kind::Commit, Kind::Ram, Kind::Card].into_iter().find(|k| asked.strip_prefix("test-") == Some(k.name())) {
        if kind == Kind::Card {
            CARD_TAKEN_MB.store(3 << 10, Ordering::Relaxed);
        }
        raise(kind);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GB: u64 = 1 << 30;

    #[test]
    fn the_ram_is_short_under_768_mb_or_4_percent() {
        assert!(ram_short(700 << 20, 16 * GB));
        assert!(!ram_short(2 * GB, 16 * GB));
        // 4% of 64 GB is 2.56 GB.
        assert!(ram_short(2 * GB, 64 * GB));
        assert!(!ram_short(3 * GB, 64 * GB));
        assert!(!ram_short(0, 0));
    }

    #[test]
    fn other_programs_holding_a_fifth_of_the_card_are_said() {
        // 12 GB card, Windows lets the game have 10.6 GB: only its own tenth, nothing to say.
        assert_eq!(card_taken(12 * GB, 10 * GB + 600 * (1 << 20)), None);
        // OBS and a browser hold 3 GB more: said.
        let taken = card_taken(12 * GB, 7 * GB + 800 * (1 << 20)).expect("much taken");
        assert!(taken >= 3 * GB);
        // A 4 GB card is too small to say a fifth of it apart from Windows' own.
        assert_eq!(card_taken(2 * GB, GB), None);
        assert_eq!(card_taken(16 * GB, 0), None);
    }

    #[test]
    fn an_alert_shows_again_only_after_ten_minutes() {
        assert!(due(0, 5));
        assert!(!due(1_000, 1_000 + AGAIN_MS - 1));
        assert!(due(1_000, 1_000 + AGAIN_MS));
    }

    #[test]
    fn a_shortage_is_said_after_three_looks_in_a_row() {
        // (Kind::Commit is not polled: its counter is the test's own.)
        assert!(!lasted(Kind::Commit, true));
        assert!(!lasted(Kind::Commit, true));
        assert!(!lasted(Kind::Commit, false));
        assert!(!lasted(Kind::Commit, true));
        assert!(!lasted(Kind::Commit, true));
        assert!(lasted(Kind::Commit, true));
    }
}
