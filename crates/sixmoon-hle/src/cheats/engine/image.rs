//! The title's image as the engine reads it: its size, build stamp and sections from the headers, its
//! functions from the unwind table, and the places of its code the data file names.
//!
//! Two kinds of place, as GHST Trainer finds them (yrndeen/ghst-trainer, GPL-3.0-or-later):
//! - **places** (`sites/src/sites.rs`, from Mandy's `game_actions.rs`): a short
//!   pattern that must be in the code exactly once, and what is read there (an address in it, the
//!   start of its function, what a displacement in it points to, a number in it);
//! - **sites** (`sites/src/engine.rs`, VIper's layout, viper-community/viper): a function at
//!   the offset VIper gives when VIper's bytes are there (a short read only in VIper's own build),
//!   else, for a pattern with [`STRONG`] fixed bytes or more, wherever it is in the code once; a
//!   global is what the displacement of its read site points to. Anything else is not taken, and
//!   the log says why.
//!
//! [`function_start`] is GHST's check that a fixed offset of the money functions starts a function
//! (`game_actions/risky.rs`, `place` and `verdict`).

use super::data::Pattern;
use super::mem;

/// Fixed bytes a site's pattern needs before it is looked for anywhere but its own offset.
pub(super) const STRONG: usize = 20;
/// Fewer fixed bytes than this, and a site at its own offset is trusted only in its own build.
pub(super) const SHORT: usize = 12;

const SCN_MEM_EXECUTE: u32 = 0x2000_0000;
const SCN_MEM_READ: u32 = 0x4000_0000;
const PE32_PLUS: u16 = 0x20B;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Section {
    pub(super) name: String,
    pub(super) rva: u32,
    pub(super) size: u32,
    pub(super) flags: u32,
}

impl Section {
    pub(super) fn holds(&self, rva: u32) -> bool {
        (self.rva..self.rva.saturating_add(self.size)).contains(&rva)
    }
    pub(super) fn code(&self) -> bool {
        self.flags & SCN_MEM_EXECUTE != 0
    }
    pub(super) fn readable(&self) -> bool {
        self.flags & SCN_MEM_READ != 0
    }
}

/// What the headers of a 64-bit image say.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Headers {
    pub(super) size: u32,
    /// The file header's `TimeDateStamp`: which build of the title this is.
    pub(super) timestamp: u32,
    pub(super) sections: Vec<Section>,
}

impl Headers {
    /// The headers `bytes` begins with; `None` if they do not read as a 64-bit image's.
    pub(super) fn parse(bytes: &[u8]) -> Option<Headers> {
        let u16_at = |at: usize| Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?));
        let u32_at = |at: usize| Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?));
        if bytes.get(..2)? != b"MZ" {
            return None;
        }
        let nt = u32_at(0x3C)? as usize;
        if bytes.get(nt..nt + 4)? != b"PE\0\0" {
            return None;
        }
        let file = nt + 4;
        let count = usize::from(u16_at(file + 2)?);
        let timestamp = u32_at(file + 4)?;
        let optional_size = usize::from(u16_at(file + 16)?);
        let optional = file + 20;
        if u16_at(optional)? != PE32_PLUS {
            return None;
        }
        let size = u32_at(optional + 56)?;
        let table = optional + optional_size;
        let sections = (0..count)
            .map(|i| {
                let s = table + i * 40;
                let raw = bytes.get(s..s + 8)?;
                let name = String::from_utf8_lossy(raw.split(|&c| c == 0).next().unwrap_or(raw)).into_owned();
                Some(Section { name, size: u32_at(s + 8)?, rva: u32_at(s + 12)?, flags: u32_at(s + 36)? })
            })
            .collect::<Option<Vec<_>>>()?;
        Some(Headers { size, timestamp, sections })
    }
}

/// The image mapped at `base`.
pub(super) struct Image {
    pub(super) base: usize,
    pub(super) headers: Headers,
    /// Its functions (unwind table entries), (begin, end) sorted by begin.
    pub(super) functions: Vec<(u32, u32)>,
}

impl Image {
    /// Reads the image mapped at `base`.
    ///
    /// # Safety
    /// `base` is a mapped image whose sections are readable and whose code nothing writes now.
    pub(super) unsafe fn read(base: usize) -> Result<Image, String> {
        let head = mem::read_vec(base, 0x1000).ok_or("the title's image does not read")?;
        let headers = Headers::parse(&head).ok_or("the title's image has no 64-bit headers")?;
        let functions = headers
            .sections
            .iter()
            .find(|s| s.name == ".pdata" && u64::from(s.rva) + u64::from(s.size) <= u64::from(headers.size))
            // SAFETY: a section of the mapped image, inside its size (the caller's contract).
            .map(|s| functions_of(unsafe { std::slice::from_raw_parts((base + s.rva as usize) as *const u8, s.size as usize) }))
            .unwrap_or_default();
        Ok(Image { base, headers, functions })
    }

    /// Its executable sections as (offset in the image, bytes).
    ///
    /// # Safety
    /// As [`Image::read`].
    pub(super) unsafe fn code(&self) -> Vec<(usize, &[u8])> {
        self.headers
            .sections
            .iter()
            .filter(|s| s.code() && u64::from(s.rva) + u64::from(s.size) <= u64::from(self.headers.size))
            // SAFETY: a section of the mapped image, inside its size, readable (the caller's).
            .map(|s| (s.rva as usize, unsafe { std::slice::from_raw_parts((self.base + s.rva as usize) as *const u8, s.size as usize) }))
            .collect()
    }
}

/// The functions of an unwind table (`.pdata`: begin, end and unwind data, 12 bytes each) as
/// (begin, end) offsets, sorted by begin.
pub(super) fn functions_of(pdata: &[u8]) -> Vec<(u32, u32)> {
    let mut functions: Vec<(u32, u32)> = pdata
        .chunks_exact(12)
        .map(|e| (u32::from_le_bytes([e[0], e[1], e[2], e[3]]), u32::from_le_bytes([e[4], e[5], e[6], e[7]])))
        .filter(|&(begin, end)| begin < end)
        .collect();
    functions.sort_unstable();
    functions
}

/// The bytes of `code` from `rva` on, if a section has them.
fn bytes_at<'a>(code: &[(usize, &'a [u8])], rva: usize) -> Option<&'a [u8]> {
    code.iter().find(|(start, b)| (*start..*start + b.len()).contains(&rva)).map(|(start, b)| &b[rva - start..])
}

/// Where a pattern is in `code`, when it is there exactly once.
fn once(pattern: &Pattern, code: &[(usize, &[u8])]) -> Result<usize, &'static str> {
    let mut found = None;
    for &(start, bytes) in code {
        for offset in pattern.find(bytes, 2) {
            if found.is_some() {
                return Err("is there more than once");
            }
            found = Some(start + offset);
        }
    }
    found.ok_or("is not there")
}

/// What a place gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Take {
    /// The address this many bytes into the pattern.
    At(usize),
    /// The start of the function the pattern lies in, this many bytes before it (16-aligned).
    Back(usize),
    /// What a 32-bit displacement at `at` points to, counted from `next` (offsets in the pattern).
    Rel { at: usize, next: usize },
    /// The 32-bit number at this offset in the pattern.
    Number(usize),
}

/// A place's value: `<pattern> | rel <at> <next>` (or `at <n>`, `back <n>`, `number <at>`).
pub(super) fn parse_place(value: &str) -> Option<(Pattern, Take)> {
    let (pattern, take) = value.split_once('|')?;
    let pattern = Pattern::parse(pattern)?;
    let words: Vec<&str> = take.split_ascii_whitespace().collect();
    let n = |i: usize| words.get(i).and_then(|w| super::data::int(w)).and_then(|v| usize::try_from(v).ok());
    let take = match *words.first()? {
        "at" => Take::At(n(1)?),
        "back" => Take::Back(n(1)?),
        "rel" => Take::Rel { at: n(1)?, next: n(2)? },
        "number" => Take::Number(n(1)?),
        _ => return None,
    };
    let inside = match take {
        Take::At(at) | Take::Number(at) => at < pattern.len(),
        Take::Back(_) => true,
        Take::Rel { at, next } => at + 4 <= next && next <= pattern.len(),
    };
    inside.then_some((pattern, take))
}

/// The place's value (an offset in the image, or a number) in `code`, of an image `size` bytes.
pub(super) fn resolve_place(pattern: &Pattern, take: Take, code: &[(usize, &[u8])], size: usize) -> Result<usize, String> {
    let at = once(pattern, code).map_err(|why| format!("its code {why} in this executable"))?;
    let here = bytes_at(code, at).ok_or("its code does not read")?;
    let u32_at = |o: usize| here.get(o..o + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let value = match take {
        Take::At(offset) => Some(at + offset),
        Take::Back(offset) => at.checked_sub(offset).filter(|start| start.is_multiple_of(16)),
        Take::Rel { at: disp, next } => {
            u32_at(disp).and_then(|d| usize::try_from((at + next) as i64 + i64::from(d as i32)).ok()).filter(|t| *t > 0 && *t < size)
        }
        Take::Number(offset) => u32_at(offset).map(|v| v as usize),
    };
    value.ok_or_else(|| "it does not lead where it should".into())
}

/// One site of VIper's layout, as the data file gives it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct SiteDef {
    pub(super) rva: u32,
    /// VIper's bytes at `rva`, and the same with what another build changes as `??`.
    pub(super) exact: Pattern,
    pub(super) pattern: Pattern,
    /// For a global: where its displacement is and where the instruction ends.
    pub(super) global: Option<(usize, usize)>,
}

/// A site's value: `<offset> | <bytes> | <pattern> [| global <at> <next>]`.
pub(super) fn parse_site(value: &str) -> Option<SiteDef> {
    let f: Vec<&str> = value.split('|').map(str::trim).collect();
    let rva = u32::try_from(super::data::int(f.first()?)?).ok()?;
    let exact = Pattern::parse(f.get(1)?)?;
    let pattern = Pattern::parse(f.get(2)?)?;
    if exact.len() != pattern.len() || exact.fixed() != exact.len() {
        return None;
    }
    let global = match f.get(3) {
        None => None,
        Some(g) => {
            let w: Vec<&str> = g.split_ascii_whitespace().collect();
            let n = |i: usize| w.get(i).and_then(|s| super::data::int(s)).and_then(|v| usize::try_from(v).ok());
            if w.first() != Some(&"global") {
                return None;
            }
            let (at, next) = (n(1)?, n(2)?);
            if at + 4 > next || next > exact.len() {
                return None;
            }
            Some((at, next))
        }
    };
    Some(SiteDef { rva, exact, pattern, global })
}

/// How a site was taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum How {
    /// At its own offset, with its own bytes.
    AtItsOffset,
    /// Its pattern, once, elsewhere.
    Moved,
}

/// Where `site` is in `code` (a global's own offset for a global), in an image of `size` bytes;
/// `their_build` is whether this is the build the offsets are for.
pub(super) fn locate(site: &SiteDef, code: &[(usize, &[u8])], size: usize, their_build: bool) -> Result<(usize, How), String> {
    let short = site.exact.fixed() < SHORT;
    let here = bytes_at(code, site.rva as usize).is_some_and(|b| site.exact.matches(b));
    let (at, how) = if here && (their_build || !short) {
        (site.rva as usize, How::AtItsOffset)
    } else if site.pattern.fixed() >= STRONG {
        let mut hits = code.iter().flat_map(|(start, b)| site.pattern.find(b, 2).into_iter().map(move |o| start + o));
        match (hits.next(), hits.next()) {
            (Some(at), None) => (at, How::Moved),
            (None, _) => return Err("its bytes are not at its offset and nowhere else in the code".into()),
            (Some(_), Some(_)) => return Err("its bytes are not at its offset, and its pattern is there more than once".into()),
        }
    } else if here {
        return Err("its bytes are at its offset, but too short to trust outside its own build".into());
    } else {
        return Err(format!("its bytes are not at its offset, and its pattern is too short ({} fixed bytes) to look for elsewhere", site.pattern.fixed()));
    };
    let Some((disp, next)) = site.global else { return Ok((at, how)) };
    let d = bytes_at(code, at).and_then(|b| b.get(disp..disp + 4)).ok_or("its displacement does not read")?;
    let target = (at + next) as i64 + i64::from(i32::from_le_bytes([d[0], d[1], d[2], d[3]]));
    usize::try_from(target).ok().filter(|t| *t > 0 && *t < size).map(|t| (t, how)).ok_or_else(|| "its global is outside the image".into())
}

/// Bytes that pad between functions, which no function starts with.
const PADDING: [u8; 3] = [0xCC, 0x90, 0x00];
/// `ret`.
const RET: u8 = 0xC3;

/// Whether `rva` starts a function: in a code section, and either where an unwind entry starts, or a
/// leaf function's start (inside no entry, 16-aligned, after padding, a `ret` or an entry's end, and
/// not padding itself). `read(rva, len)` reads the image. GHST's gate for fixed offsets.
pub(super) fn function_start(rva: u32, functions: &[(u32, u32)], sections: &[Section], read: &dyn Fn(u32, usize) -> Option<Vec<u8>>) -> Result<&'static str, String> {
    match sections.iter().find(|s| s.holds(rva)) {
        Some(s) if s.code() => {}
        Some(s) => return Err(format!("it is in {}, which is not code", s.name)),
        None => return Err("it is in no section of the image".into()),
    }
    let at = functions.partition_point(|f| f.0 < rva);
    if functions.get(at).is_some_and(|f| f.0 == rva) {
        return Ok("an unwind entry starts there");
    }
    let below = at.checked_sub(1).map(|i| functions[i]);
    if let Some((begin, end)) = below.filter(|f| rva < f.1) {
        return Err(format!("it is inside the function at +{begin:#x}..+{end:#x}, not at its start"));
    }
    if !rva.is_multiple_of(16) {
        return Err("no unwind entry starts there and it is not 16-byte aligned".into());
    }
    let bytes = rva.checked_sub(1).and_then(|from| read(from, 17));
    let Some([before, first, ..]) = bytes.as_deref() else {
        return Err("its bytes do not read".into());
    };
    if PADDING.contains(first) || *first == RET {
        return Err(format!("no unwind entry starts there and it begins with {first:02X}, padding or a bare ret"));
    }
    let after_entry = below.is_some_and(|f| f.1 == rva);
    if !after_entry && !PADDING.contains(before) && *before != RET {
        return Err(format!("no unwind entry starts there and the byte before it ({before:02X}) is neither padding, a ret nor the end of an entry"));
    }
    Ok("a leaf function (inside no unwind entry, 16-byte aligned, after padding or an entry's end)")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Made-up code: filler, then `11 22 33 44` and a displacement, twice apart.
    fn code_with(at: usize, disp: i32) -> Vec<u8> {
        let mut code = vec![0xEEu8; 0x200];
        code[at..at + 4].copy_from_slice(&[0x11, 0x22, 0x33, 0x44]);
        code[at + 4..at + 8].copy_from_slice(&disp.to_le_bytes());
        code
    }

    #[test]
    fn headers_give_the_size_the_stamp_and_the_sections() {
        let mut b = vec![0u8; 0x400];
        b[..2].copy_from_slice(b"MZ");
        b[0x3C..0x40].copy_from_slice(&0x80u32.to_le_bytes());
        b[0x80..0x84].copy_from_slice(b"PE\0\0");
        b[0x86..0x88].copy_from_slice(&2u16.to_le_bytes());
        b[0x88..0x8C].copy_from_slice(&0x1234_5678u32.to_le_bytes());
        b[0x94..0x96].copy_from_slice(&0xF0u16.to_le_bytes());
        b[0x98..0x9A].copy_from_slice(&PE32_PLUS.to_le_bytes());
        b[0x98 + 56..0x98 + 60].copy_from_slice(&0x5000u32.to_le_bytes());
        for (i, (name, rva, flags)) in [(".text", 0x1000u32, SCN_MEM_EXECUTE), (".pdata", 0x4000, SCN_MEM_READ)].iter().enumerate() {
            let s = 0x98 + 0xF0 + i * 40;
            b[s..s + name.len()].copy_from_slice(name.as_bytes());
            b[s + 8..s + 12].copy_from_slice(&0x100u32.to_le_bytes());
            b[s + 12..s + 16].copy_from_slice(&rva.to_le_bytes());
            b[s + 36..s + 40].copy_from_slice(&flags.to_le_bytes());
        }
        let h = Headers::parse(&b).unwrap();
        assert_eq!((h.size, h.timestamp, h.sections.len()), (0x5000, 0x1234_5678, 2));
        assert!(h.sections[0].code() && !h.sections[1].code() && h.sections[1].readable());
        assert_eq!(h.sections[1].name, ".pdata");
        assert!(Headers::parse(&b[..0x40]).is_none(), "cut short");
        b[0x98] = 0x0B;
        b[0x99] = 0x01;
        assert!(Headers::parse(&b).is_none(), "32-bit");
    }

    #[test]
    fn a_place_is_found_once_and_gives_what_it_says() {
        let (pattern, take) = parse_place("11 22 33 44 ?? ?? ?? ?? | rel 4 8").unwrap();
        assert_eq!(take, Take::Rel { at: 4, next: 8 });
        let code = code_with(0x40, 0x100);
        assert_eq!(resolve_place(&pattern, take, &[(0x1000, &code[..])], 0x10_0000), Ok(0x1000 + 0x40 + 8 + 0x100));
        assert_eq!(resolve_place(&pattern, Take::At(2), &[(0x1000, &code[..])], 0x10_0000), Ok(0x1042));
        assert_eq!(resolve_place(&pattern, Take::Back(0x40), &[(0x1000, &code[..])], 0x10_0000), Ok(0x1000));
        assert_eq!(resolve_place(&pattern, Take::Back(0x3F), &[(0x1000, &code[..])], 0x10_0000), Err("it does not lead where it should".into()), "not 16-aligned");
        assert_eq!(resolve_place(&pattern, Take::Number(4), &[(0x1000, &code[..])], 0x10_0000), Ok(0x100));
        // Pointing outside the image, missing, or there twice.
        assert!(resolve_place(&pattern, take, &[(0x1000, &code[..])], 0x1100).is_err());
        assert!(resolve_place(&pattern, take, &[(0x1000, &[0u8; 16][..])], 0x10_0000).unwrap_err().contains("is not there"));
        let mut twice = code.clone();
        twice[0x100..0x108].copy_from_slice(&code[0x40..0x48]);
        assert!(resolve_place(&pattern, take, &[(0x1000, &twice[..])], 0x10_0000).unwrap_err().contains("more than once"));
        // A take outside its pattern, or a word that is not one.
        assert!(parse_place("11 22 | rel 0 4").is_none());
        assert!(parse_place("11 22 | jump 1").is_none());
        assert!(parse_place("11 22").is_none());
    }

    #[test]
    fn a_site_is_taken_at_its_offset_moved_or_not_at_all() {
        let long = "01 02 03 04 05 06 07 08 09 0A 0B 0C 0D 0E 0F 10 11 12 13 14 15 16";
        let site = parse_site(&format!("0x40 | {long} | {long}")).unwrap();
        let mut code = vec![0u8; 0x200];
        let bytes = super::super::data::bytes(long).unwrap();
        code[0x40..0x40 + bytes.len()].copy_from_slice(&bytes);
        assert_eq!(locate(&site, &[(0, &code[..])], 0x1000, false), Ok((0x40, How::AtItsOffset)));
        // Moved in another build: a strong pattern is found where it went.
        let mut moved = vec![0u8; 0x200];
        moved[0x80..0x80 + bytes.len()].copy_from_slice(&bytes);
        assert_eq!(locate(&site, &[(0, &moved[..])], 0x1000, false), Ok((0x80, How::Moved)));
        // A short one is trusted at its offset in its own build only, and not looked for elsewhere.
        let short = parse_site("0x40 | 01 02 03 04 ?? ?? ?? ?? | 01 02 03 04 ?? ?? ?? ??");
        assert!(short.is_none(), "its bytes must be fixed");
        let short = parse_site("0x40 | 01 02 03 04 10 00 00 00 | 01 02 03 04 ?? ?? ?? ?? | global 4 8").unwrap();
        let mut c = vec![0u8; 0x200];
        c[0x40..0x48].copy_from_slice(&[1, 2, 3, 4, 0x10, 0, 0, 0]);
        assert_eq!(locate(&short, &[(0, &c[..])], 0x1000, true), Ok((0x40 + 8 + 0x10, How::AtItsOffset)));
        assert!(locate(&short, &[(0, &c[..])], 0x1000, false).unwrap_err().contains("too short to trust"));
        assert!(locate(&short, &[(0, &moved[..])], 0x1000, true).unwrap_err().contains("too short"));
        assert!(locate(&short, &[(0, &c[..])], 0x50, true).unwrap_err().contains("outside the image"));
        assert!(parse_site("0x40 | 01 02 | 01 02 03").is_none(), "lengths differ");
        assert!(parse_site("0x40 | 01 02 03 04 05 | 01 02 03 04 05 | global 2 7").is_none(), "past its end");
    }

    #[test]
    fn a_function_start_is_an_entry_or_a_leaf_after_padding() {
        let sections = [
            Section { name: ".text".into(), rva: 0x1000, size: 0x1000, flags: SCN_MEM_EXECUTE | SCN_MEM_READ },
            Section { name: ".rdata".into(), rva: 0x2000, size: 0x1000, flags: SCN_MEM_READ },
        ];
        let functions = [(0x1100, 0x1180), (0x1200, 0x1240)];
        let bytes = |before: u8, first: u8| move |_: u32, len: usize| Some([vec![before, first], vec![0x48; len - 2]].concat());
        assert_eq!(function_start(0x1100, &functions, &sections, &bytes(0xCC, 0x48)), Ok("an unwind entry starts there"));
        assert!(function_start(0x1110, &functions, &sections, &bytes(0xCC, 0x48)).unwrap_err().contains("inside the function"));
        assert!(function_start(0x1300, &functions, &sections, &bytes(0xCC, 0x48)).unwrap().contains("leaf"));
        assert!(function_start(0x1240, &functions, &sections, &bytes(0xE9, 0x48)).unwrap().contains("leaf"), "right after an entry");
        assert!(function_start(0x1300, &functions, &sections, &bytes(0xCC, 0xCC)).unwrap_err().contains("padding"));
        assert!(function_start(0x1300, &functions, &sections, &bytes(0xCC, RET)).unwrap_err().contains("bare ret"));
        assert!(function_start(0x1300, &functions, &sections, &bytes(0x8B, 0x48)).unwrap_err().contains("byte before it (8B)"));
        assert!(function_start(0x1308, &functions, &sections, &bytes(0xCC, 0x48)).unwrap_err().contains("16-byte"));
        assert!(function_start(0x2000, &functions, &sections, &bytes(0xCC, 0x48)).unwrap_err().contains("not code"));
        assert!(function_start(0x9000, &functions, &sections, &bytes(0xCC, 0x48)).unwrap_err().contains("no section"));
        assert!(function_start(0x1300, &functions, &sections, &|_, _| None).unwrap_err().contains("do not read"));
        assert_eq!(functions_of(&[0x10, 0, 0, 0, 0x20, 0, 0, 0, 0, 0, 0, 0, 5, 0, 0, 0, 5, 0, 0, 0, 0, 0, 0, 0]), vec![(0x10, 0x20)]);
    }
}
