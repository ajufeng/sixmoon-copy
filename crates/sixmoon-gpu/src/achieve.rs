//! The title's achievements kept on this PC (the player's, 3 December 2026): offline there is
//! no service to take them, but the title still sends each one, as an update for
//! `achievements.xboxlive.com` whose token it asks for (`sixmoon-hle`'s `XUserGetTokenAndSignature`
//! hands us the request's body, [`noted_update`]). Each one reached (100 %) is kept, a card says
//! so on the picture with a chime (`host::menu`), and the one for all of them (the list's
//! `platinum`) has a chime of its own. The F1 menu and the launcher list them.
//!
//! Kept twice, so that they are never lost: `achievements.txt` beside the settings
//! (`SIXMOON_HOME` or `%LOCALAPPDATA%\sixmoon`, which uninstalling keeps) and in
//! `Documents\sixmoon saves` (kept even with the rest gone, and in the player's backups). Read,
//! the two are joined: an achievement is only ever added. A line is `<id>\t<unix seconds>`.
//!
//! Names, what each asks and the points are not in the title (the service has them): they come
//! from `achievements-list.txt` in the same folder when there is one, a line each,
//! `<id>\t<points>\t<flags>\t<name>\t<about pt>\t<about en>\t<about es>` (`flags`: `p` the one
//! for all the others, `h` hidden; `#` starts a note). Without it an achievement is its number.

use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

/// One achievement of the list.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Entry {
    pub(crate) id: u32,
    pub(crate) points: u32,
    pub(crate) name: String,
    /// What it asks: Portuguese, English, Spanish.
    pub(crate) about: [String; 3],
    /// The one for all the others.
    pub(crate) platinum: bool,
    pub(crate) hidden: bool,
}

/// An achievement just reached, for the card on the picture.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Toast {
    pub(crate) entry: Entry,
}

struct State {
    list: Vec<Entry>,
    /// Reached: id → unix seconds.
    earned: BTreeMap<u32, u64>,
    toasts: VecDeque<Toast>,
}

fn state() -> &'static Mutex<State> {
    static STATE: OnceLock<Mutex<State>> = OnceLock::new();
    STATE.get_or_init(|| {
        let list = home().map(|h| h.join(LIST_FILE)).and_then(|f| std::fs::read_to_string(f).ok()).map_or_else(Vec::new, |t| parse_list(&t));
        let mut earned = BTreeMap::new();
        for file in files() {
            if let Ok(text) = std::fs::read_to_string(&file) {
                join(&mut earned, parse_earned(&text));
            }
        }
        tracing::info!(listed = list.len(), earned = earned.len(), "achievements kept on this PC");
        Mutex::new(State { list, earned, toasts: VecDeque::new() })
    })
}

fn lock() -> std::sync::MutexGuard<'static, State> {
    state().lock().unwrap_or_else(|e| e.into_inner())
}

const LIST_FILE: &str = "achievements-list.txt";
const EARNED_FILE: &str = "achievements.txt";

/// `SIXMOON_HOME` or `%LOCALAPPDATA%\sixmoon`.
fn home() -> Option<PathBuf> {
    match std::env::var_os("SIXMOON_HOME") {
        Some(h) => Some(PathBuf::from(h)),
        None => Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("sixmoon")),
    }
}

/// Where the achievements reached are kept: beside the settings and in Documents.
fn files() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = home().map(|h| h.join(EARNED_FILE)).into_iter().collect();
    // (Not in tests: Documents is the player's own.)
    if std::env::var_os("SIXMOON_HOME").is_none()
        && let Some(docs) = crate::host::saves::folder()
    {
        out.push(docs.join(EARNED_FILE));
    }
    out
}

/// The list file's lines.
pub(crate) fn parse_list(text: &str) -> Vec<Entry> {
    let mut out: Vec<Entry> = text
        .lines()
        .filter(|l| !l.trim_start().starts_with('#') && !l.trim().is_empty())
        .filter_map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            let id = f.first()?.trim().parse().ok()?;
            let points = f.get(1).and_then(|p| p.trim().parse().ok()).unwrap_or(0);
            let flags = f.get(2).copied().unwrap_or("");
            let text = |n: usize| f.get(n).map_or_else(String::new, |s| s.trim().to_owned());
            let name = text(3);
            let en = text(5);
            let pick = |n: usize| {
                let t = text(n);
                if t.is_empty() { en.clone() } else { t }
            };
            Some(Entry { id, points, name, about: [pick(4), en.clone(), pick(6)], platinum: flags.contains('p'), hidden: flags.contains('h') })
        })
        .collect();
    out.sort_by_key(|e| e.id);
    out.dedup_by_key(|e| e.id);
    out
}

/// An earned file's lines.
pub(crate) fn parse_earned(text: &str) -> BTreeMap<u32, u64> {
    text.lines()
        .filter_map(|l| {
            let mut f = l.split('\t');
            let id = f.next()?.trim().parse().ok()?;
            let at = f.next().and_then(|t| t.trim().parse().ok()).unwrap_or(0);
            Some((id, at))
        })
        .collect()
}

/// Joins `more` into `into`: every id of either, at its earlier time.
pub(crate) fn join(into: &mut BTreeMap<u32, u64>, more: BTreeMap<u32, u64>) {
    for (id, at) in more {
        let t = into.entry(id).or_insert(at);
        // The earlier time; 0 (not known) only when neither knows.
        if *t == 0 || (at != 0 && at < *t) {
            *t = at;
        }
    }
}

/// The earned file's text.
pub(crate) fn earned_text(earned: &BTreeMap<u32, u64>) -> String {
    earned.iter().map(|(id, at)| format!("{id}\t{at}\n")).collect()
}

/// The achievements of an update's body: `(id, percent)` of each in its `achievements` list
/// (`{"id":"3","percentComplete":100}`; the id and the percent as text or as numbers).
pub(crate) fn parse_update(body: &str) -> Vec<(u32, u32)> {
    let Some(at) = body.find("\"achievements\"") else { return Vec::new() };
    let rest = &body[at..];
    let mut out = Vec::new();
    for object in rest.split('{').skip(1) {
        let object = object.split('}').next().unwrap_or("");
        let (Some(id), Some(percent)) = (field(object, "id"), field(object, "percentComplete")) else { continue };
        out.push((id, percent.min(100)));
    }
    out
}

/// A field's number in a flat JSON object, written as a number or as text.
fn field(object: &str, name: &str) -> Option<u32> {
    let key = format!("\"{name}\"");
    let after = &object[object.find(&key)? + key.len()..];
    let after = after.trim_start().strip_prefix(':')?.trim_start().trim_start_matches('"');
    let digits: String = after.chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}

/// The title asked for a token for `url` with `body`: an update of its achievements is kept.
pub fn noted_update(url: &str, body: &[u8]) {
    if !url.contains("achievements.xboxlive.com") || !url.ends_with("/update") {
        return;
    }
    let body = String::from_utf8_lossy(body);
    let reached: Vec<u32> = parse_update(&body).into_iter().filter(|&(_, p)| p >= 100).map(|(id, _)| id).collect();
    {
        static SEEN: Mutex<Option<String>> = Mutex::new(None);
        let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
        if seen.as_deref() != Some(&*body) {
            tracing::info!(body = %body, "achievements: the title's update");
            *seen = Some(body.to_string());
        }
    }
    if !reached.is_empty()
        && let Some(why) = crate::cheats::locked()
    {
        tracing::info!(?reached, why = ?why, "achievements reached but not kept: cheats, a mod or a save not the player's own");
        return;
    }
    for id in reached {
        reach(id);
    }
}

/// Unix seconds now.
fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Achievement `id` was reached: kept, said on the picture and heard, unless it was before.
fn reach(id: u32) {
    let (toast, text, all) = {
        let mut s = lock();
        if s.earned.contains_key(&id) {
            return;
        }
        s.earned.insert(id, now());
        let entry = s.list.iter().find(|e| e.id == id).cloned().unwrap_or(Entry { id, name: format!("#{id}"), ..Entry::default() });
        let others = s.list.iter().filter(|e| !e.platinum).all(|e| s.earned.contains_key(&e.id));
        let all = entry.platinum || (!s.list.is_empty() && others && s.list.iter().all(|e| s.earned.contains_key(&e.id)));
        let toast = Toast { entry: Entry { platinum: all, ..entry } };
        s.toasts.push_back(toast.clone());
        (toast, earned_text(&s.earned), all)
    };
    tracing::info!(id, name = %toast.entry.name, points = toast.entry.points, all, "achievement reached");
    for file in files() {
        // Joined with what the file has (another copy of the game may have added one).
        let mut earned = parse_earned(&text);
        if let Ok(old) = std::fs::read_to_string(&file) {
            join(&mut earned, parse_earned(&old));
        }
        if let Some(dir) = file.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let new = file.with_extension("txt.new");
        if std::fs::write(&new, earned_text(&earned)).and_then(|()| std::fs::rename(&new, &file)).is_err() {
            tracing::warn!(file = %file.display(), "achievements: not written");
        }
    }
    chime(all);
}

/// The next card to show, if one waits.
pub(crate) fn take_toast() -> Option<Toast> {
    lock().toasts.pop_front()
}

/// The list with when each was reached (`None`: not yet); without a list, those reached.
pub(crate) fn all() -> Vec<(Entry, Option<u64>)> {
    let s = lock();
    if s.list.is_empty() {
        return s.earned.iter().map(|(&id, &at)| (Entry { id, name: format!("#{id}"), ..Entry::default() }, Some(at))).collect();
    }
    s.list.iter().map(|e| (e.clone(), s.earned.get(&e.id).copied())).collect()
}

/// Reached of all, and their points of all.
pub(crate) fn totals() -> (usize, usize, u32, u32) {
    let list = all();
    let got = list.iter().filter(|(_, at)| at.is_some()).count();
    let points = list.iter().filter(|(_, at)| at.is_some()).map(|(e, _)| e.points).sum();
    (got, list.len(), points, list.iter().map(|(e, _)| e.points).sum())
}

/// `SIXMOON_ACHIEVEMENT_TEST=<id>`: that one reached half a minute into the run (to see and hear
/// the card), not kept.
pub(crate) fn test_poll() {
    static DONE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    let Some(id) = std::env::var("SIXMOON_ACHIEVEMENT_TEST").ok().and_then(|v| v.trim().parse::<u32>().ok()) else { return };
    static FIRST: OnceLock<std::time::Instant> = OnceLock::new();
    if FIRST.get_or_init(std::time::Instant::now).elapsed().as_secs() < 30 || DONE.swap(true, std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    let mut s = lock();
    let entry = s.list.iter().find(|e| e.id == id).cloned().unwrap_or(Entry { id, name: format!("#{id}"), ..Entry::default() });
    let platinum = entry.platinum;
    s.toasts.push_back(Toast { entry });
    drop(s);
    chime(platinum);
}

/// A chime made here (no sound of the title's): two bright notes, or for all of them a rising
/// chord that rings longer. 16-bit mono WAV at 44.1 kHz, played by Windows beside the game's
/// sound.
pub(crate) fn chime_wav(platinum: bool) -> Vec<u8> {
    const RATE: u32 = 44_100;
    // (start s, frequency Hz, length s, loudness)
    let notes: &[(f32, f32, f32, f32)] = if platinum {
        &[(0.0, 523.25, 1.6, 0.30), (0.12, 659.25, 1.5, 0.28), (0.24, 783.99, 1.4, 0.26), (0.36, 1046.5, 1.3, 0.30), (0.36, 1318.5, 1.3, 0.14)]
    } else {
        &[(0.0, 1318.5, 0.5, 0.30), (0.13, 1975.5, 0.7, 0.26)]
    };
    let end = notes.iter().map(|n| n.0 + n.2).fold(0.0, f32::max);
    let count = (end * RATE as f32) as usize;
    let mut samples = vec![0f32; count];
    for &(start, freq, len, loud) in notes {
        let first = (start * RATE as f32) as usize;
        for k in 0..((len * RATE as f32) as usize).min(count.saturating_sub(first)) {
            let t = k as f32 / RATE as f32;
            let attack = (t / 0.004).min(1.0);
            let decay = (-t * 4.5 / len).exp();
            let tone = (std::f32::consts::TAU * freq * t).sin() + 0.25 * (std::f32::consts::TAU * freq * 2.0 * t).sin();
            samples[first + k] += loud * attack * decay * tone;
        }
    }
    let data: Vec<u8> = samples.iter().flat_map(|s| ((s.clamp(-1.0, 1.0) * 32_000.0) as i16).to_le_bytes()).collect();
    let mut wav = Vec::with_capacity(44 + data.len());
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&RATE.to_le_bytes());
    wav.extend_from_slice(&(RATE * 2).to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&(data.len() as u32).to_le_bytes());
    wav.extend_from_slice(&data);
    wav
}

/// Plays the chime (`SIXMOON_ACHIEVEMENT_SOUND=0`: none).
fn chime(platinum: bool) {
    if std::env::var_os("SIXMOON_ACHIEVEMENT_SOUND").is_some_and(|v| v == "0") {
        return;
    }
    static NOTE: OnceLock<Vec<u8>> = OnceLock::new();
    static ALL: OnceLock<Vec<u8>> = OnceLock::new();
    let wav = if platinum { ALL.get_or_init(|| chime_wav(true)) } else { NOTE.get_or_init(|| chime_wav(false)) };
    #[link(name = "winmm")]
    unsafe extern "system" {
        fn PlaySoundW(sound: *const u8, module: *mut core::ffi::c_void, flags: u32) -> i32;
    }
    const SND_ASYNC: u32 = 0x1;
    const SND_NODEFAULT: u32 = 0x2;
    const SND_MEMORY: u32 = 0x4;
    // SAFETY: a whole WAV in memory that lives as long as the process (the static above).
    unsafe { PlaySoundW(wav.as_ptr(), std::ptr::null_mut(), SND_ASYNC | SND_NODEFAULT | SND_MEMORY) };
}

/// An achievement's picture: `w` by `h` pixels, RGBA8, alpha not premultiplied.
#[derive(Debug, PartialEq)]
pub(crate) struct Icon {
    pub(crate) w: u32,
    pub(crate) h: u32,
    pub(crate) rgba: Vec<u8>,
}

const ICONS_DIR: &str = "achievement-icons";

/// The picture of achievement `id` (`achievement-icons\<id>.png` beside the list), read once.
/// Like the names, the pictures are on this PC only, never in this program.
pub(crate) fn icon(id: u32) -> Option<std::sync::Arc<Icon>> {
    static ICONS: OnceLock<Mutex<BTreeMap<u32, Option<std::sync::Arc<Icon>>>>> = OnceLock::new();
    let mut icons = ICONS.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
    icons
        .entry(id)
        .or_insert_with(|| {
            let path = home()?.join(ICONS_DIR).join(format!("{id}.png"));
            let bytes = std::fs::read(&path).ok()?;
            let icon = decode_png(&bytes);
            if icon.is_none() {
                tracing::warn!(path = %path.display(), "an achievement's picture does not read (an 8-bit RGB or RGBA PNG is wanted)");
            }
            icon.map(std::sync::Arc::new)
        })
        .clone()
}

/// A PNG of 8-bit RGB or RGBA, not interlaced (what the pictures are): its pixels as RGBA.
fn decode_png(bytes: &[u8]) -> Option<Icon> {
    const MAGIC: &[u8] = b"\x89PNG\r\n\x1a\n";
    let mut at = MAGIC.len();
    if bytes.get(..at)? != MAGIC {
        return None;
    }
    let (mut w, mut h, mut channels) = (0u32, 0u32, 0usize);
    let mut packed = Vec::new();
    while at + 8 <= bytes.len() {
        let len = u32::from_be_bytes(bytes[at..at + 4].try_into().ok()?) as usize;
        let kind = &bytes[at + 4..at + 8];
        let data = bytes.get(at + 8..at + 8 + len)?;
        match kind {
            b"IHDR" => {
                w = u32::from_be_bytes(data.get(0..4)?.try_into().ok()?);
                h = u32::from_be_bytes(data.get(4..8)?.try_into().ok()?);
                let (depth, colour, interlace) = (*data.get(8)?, *data.get(9)?, *data.get(12)?);
                channels = match colour {
                    2 => 3,
                    6 => 4,
                    _ => return None,
                };
                if depth != 8 || interlace != 0 || w == 0 || h == 0 || w > 4096 || h > 4096 {
                    return None;
                }
            }
            b"IDAT" => packed.extend_from_slice(data),
            b"IEND" => break,
            _ => {}
        }
        at += 12 + len;
    }
    if channels == 0 {
        return None;
    }
    let stride = w as usize * channels;
    let mut raw = vec![0u8; (stride + 1) * h as usize];
    let (got, rc) = zlib_rs::decompress_slice(&mut raw, &packed, zlib_rs::InflateConfig { window_bits: 15 });
    if rc != zlib_rs::ReturnCode::Ok || got.len() != raw.len() {
        return None;
    }
    // Undo each row's filter (PNG's five: none, sub, up, average, Paeth).
    let mut px = vec![0u8; stride * h as usize];
    for y in 0..h as usize {
        let filter = raw[y * (stride + 1)];
        let line = &raw[y * (stride + 1) + 1..(y + 1) * (stride + 1)];
        for x in 0..stride {
            let a = if x >= channels { px[y * stride + x - channels] } else { 0 };
            let b = if y > 0 { px[(y - 1) * stride + x] } else { 0 };
            let c = if x >= channels && y > 0 { px[(y - 1) * stride + x - channels] } else { 0 };
            let add = match filter {
                0 => 0,
                1 => a,
                2 => b,
                3 => ((u16::from(a) + u16::from(b)) / 2) as u8,
                4 => {
                    let p = i16::from(a) + i16::from(b) - i16::from(c);
                    let (pa, pb, pc) = ((p - i16::from(a)).abs(), (p - i16::from(b)).abs(), (p - i16::from(c)).abs());
                    if pa <= pb && pa <= pc { a } else if pb <= pc { b } else { c }
                }
                _ => return None,
            };
            px[y * stride + x] = line[x].wrapping_add(add);
        }
    }
    let rgba = if channels == 4 { px } else { px.chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect() };
    Some(Icon { w, h, rgba })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 2 by 2 PNG made here (RGB, each row with another filter) reads back as its pixels.
    #[test]
    fn a_png_reads_back_as_its_pixels() {
        fn chunk(out: &mut Vec<u8>, kind: &[u8], data: &[u8]) {
            out.extend_from_slice(&(data.len() as u32).to_be_bytes());
            out.extend_from_slice(kind);
            out.extend_from_slice(data);
            out.extend_from_slice(&[0; 4]); // (the CRC is not checked)
        }
        // Row 0, filter none: (10,20,30) (40,50,60). Row 1, filter up: +1 on each byte.
        let raw = [0u8, 10, 20, 30, 40, 50, 60, 2, 1, 1, 1, 1, 1, 1];
        let mut packed = vec![0u8; zlib_rs::compress_bound(raw.len())];
        let (z, rc) = zlib_rs::compress_slice(&mut packed, &raw, zlib_rs::DeflateConfig::new(6));
        assert_eq!(rc, zlib_rs::ReturnCode::Ok);
        let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
        chunk(&mut png, b"IHDR", &[0, 0, 0, 2, 0, 0, 0, 2, 8, 2, 0, 0, 0]);
        chunk(&mut png, b"IDAT", z);
        chunk(&mut png, b"IEND", &[]);
        let icon = decode_png(&png).expect("the PNG does not read");
        assert_eq!((icon.w, icon.h), (2, 2));
        assert_eq!(icon.rgba, [10, 20, 30, 255, 40, 50, 60, 255, 11, 21, 31, 255, 41, 51, 61, 255]);
        assert!(decode_png(b"not a png").is_none());
    }

    #[test]
    fn an_update_names_its_achievements_as_text_or_numbers() {
        let body = r#"{"action":"progressUpdate","serviceConfigId":"00000000-0000-0000-0000-00007952987a","titleId":"2035455610","userId":"2533274790395905","achievements":[{"id":"3","percentComplete":"100"},{"id":12,"percentComplete":40}]}"#;
        assert_eq!(parse_update(body), vec![(3, 100), (12, 40)]);
        assert!(parse_update(r#"{"action":"x"}"#).is_empty());
    }

    #[test]
    fn the_list_reads_its_lines_and_falls_back_to_english() {
        let list = parse_list("# notes\n2\t20\t\tSecond\tSegunda\tSecond one\t\n1\t5\th\tFirst\t\tFirst one\tPrimera\n55\t0\tp\tAll\tTodas\tAll of them\tTodas\n");
        assert_eq!(list.iter().map(|e| e.id).collect::<Vec<_>>(), vec![1, 2, 55]);
        assert_eq!(list[0].about, ["First one".to_owned(), "First one".to_owned(), "Primera".to_owned()]);
        assert!(list[0].hidden && !list[0].platinum && list[2].platinum);
        assert_eq!(list[1].points, 20);
    }

    #[test]
    fn two_copies_join_and_nothing_is_lost() {
        let mut a = parse_earned("1\t100\n3\t300\n");
        join(&mut a, parse_earned("3\t250\n7\t700\nnot a line\n"));
        assert_eq!(a, BTreeMap::from([(1, 100), (3, 250), (7, 700)]));
        assert_eq!(parse_earned(&earned_text(&a)), a);
    }

    #[test]
    fn the_chimes_are_whole_wavs() {
        for platinum in [false, true] {
            let wav = chime_wav(platinum);
            assert_eq!(&wav[0..4], b"RIFF");
            assert_eq!(u32::from_le_bytes(wav[4..8].try_into().unwrap()) as usize, wav.len() - 8);
            assert!(wav.len() > 44 + 44_100);
        }
        assert!(chime_wav(true).len() > chime_wav(false).len(), "the one for all rings longer");
    }
}
