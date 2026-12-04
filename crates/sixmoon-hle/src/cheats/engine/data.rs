//! The trainer's data file, `trainer-sites.txt`: everything of the title the engine needs, kept out
//! of this repository.
//!
//! The repository is public and text-only, and no byte, address or offset of the title may be in it
//! (`docs/asset-policy.md`). So the patterns that name the title's functions, the addresses and
//! bytes GHST Trainer checks them against, the field offsets of its objects, the mission scripts'
//! bytes and the money functions' signatures are read at run time from a private file in
//! `%SIXMOON_HOME%` (else `%LOCALAPPDATA%\sixmoon`), which `sixmoon get-cheat-data` makes on the
//! player's PC from GHST's own source (`apps/sixmoon/src/cheat_data.rs`). The code here holds names and logic only; without the file every
//! engine row says so and nothing of the title is looked at.
//!
//! The format, a line each (`#` starts a comment, blank lines are skipped):
//!
//! ```text
//! name = value
//! ```
//!
//! - a name is letters, digits, `_` and `.`, and is given once;
//! - a number is decimal, or hexadecimal after `0x` (`_` may group digits); a float has a point;
//! - bytes are two hexadecimal digits each, spaced; a pattern is bytes where `??` is any byte;
//! - a value of several fields separates them with `|`:
//!   - `place.<site> = <pattern> | rel <at> <next>` (or `at <n>`, `back <n>`, `number <at>`): a place
//!     in the code that must be there exactly once, and what it gives;
//!   - `site.<Name> = <offset> | <bytes> | <pattern> [| global <at> <next>]`: a function (or, with
//!     `global`, what the 32-bit displacement at `at` points to) at that offset when those bytes are
//!     there, else wherever the pattern is once;
//!   - `skip_checkpoint.<n> = <script> | <offset> | <at> | <bytes around> | <new bytes>`;
//!   - `wallet_fn.<name> = <offset> | <first bytes>`;
//! - a list is words separated by spaces.
//!
//! The pattern search is after GHST Trainer's (`sites/src/pattern.rs`, itself from
//! Mandy's `vipatch.rs`, GPL-3.0-or-later).

use std::collections::BTreeMap;
use std::path::PathBuf;

/// The file's name.
pub(super) const FILE: &str = "trainer-sites.txt";

/// Where the file is looked for: `%SIXMOON_HOME%`, else `%LOCALAPPDATA%\sixmoon`.
pub(super) fn path() -> Option<PathBuf> {
    if let Some(home) = std::env::var_os("SIXMOON_HOME").filter(|v| !v.is_empty()) {
        return Some(PathBuf::from(home).join(FILE));
    }
    std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty()).map(|l| PathBuf::from(l).join("sixmoon").join(FILE))
}

/// The file's names and values.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Data {
    values: BTreeMap<String, String>,
}

impl Data {
    /// The lines of `text`; a line that is not `name = value`, or a name given twice, is an error
    /// that says which line.
    pub(super) fn parse(text: &str) -> Result<Data, String> {
        let mut values = BTreeMap::new();
        for (i, line) in text.lines().enumerate() {
            let line = line.split('#').next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                return Err(format!("line {}: no '='", i + 1));
            };
            let key = key.trim();
            if key.is_empty() || !key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'.') {
                return Err(format!("line {}: {key:?} is not a name", i + 1));
            }
            if values.insert(key.to_owned(), value.trim().to_owned()).is_some() {
                return Err(format!("line {}: {key} is given twice", i + 1));
            }
        }
        Ok(Data { values })
    }

    pub(super) fn len(&self) -> usize {
        self.values.len()
    }

    pub(super) fn text(&self, key: &str) -> Result<&str, String> {
        self.values.get(key).map(String::as_str).ok_or_else(|| format!("the trainer's data file has no {key}"))
    }

    /// A number (or float) of the type asked for.
    pub(super) fn get<T: Value>(&self, key: &str) -> Result<T, String> {
        T::read(self.text(key)?).ok_or_else(|| format!("{key} in the trainer's data file does not read"))
    }

    /// Fixed bytes.
    pub(super) fn bytes(&self, key: &str) -> Result<Vec<u8>, String> {
        bytes(self.text(key)?).ok_or_else(|| format!("{key} in the trainer's data file is not bytes"))
    }

    /// A value's `|`-separated fields, trimmed.
    pub(super) fn fields(&self, key: &str) -> Result<Vec<&str>, String> {
        Ok(self.text(key)?.split('|').map(str::trim).collect())
    }

    /// The lower-cased words of a list; none when it is not there.
    pub(super) fn words(&self, key: &str) -> Vec<String> {
        self.values.get(key).map_or_else(Vec::new, |v| v.split_ascii_whitespace().map(str::to_ascii_lowercase).collect())
    }

    /// The names that begin with `prefix` and their values, in order.
    pub(super) fn with_prefix<'a>(&'a self, prefix: &'a str) -> impl Iterator<Item = (&'a str, &'a str)> + 'a {
        self.values
            .range(prefix.to_owned()..)
            .take_while(move |(k, _)| k.starts_with(prefix))
            .map(|(k, v)| (k.as_str(), v.as_str()))
    }
}

/// A number: decimal, or hexadecimal after `0x`; `_` may group digits.
pub(super) fn int(text: &str) -> Option<u64> {
    let t: String = text.trim().chars().filter(|&c| c != '_').collect();
    match t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        Some(hex) => u64::from_str_radix(hex, 16).ok(),
        None => t.parse().ok(),
    }
}

/// Bytes as two hexadecimal digits each, spaced; `None` for anything else (or nothing).
pub(super) fn bytes(text: &str) -> Option<Vec<u8>> {
    let out = text
        .split_ascii_whitespace()
        .map(|t| if t.len() == 2 { u8::from_str_radix(t, 16).ok() } else { None })
        .collect::<Option<Vec<u8>>>()?;
    (!out.is_empty()).then_some(out)
}

/// What a value can be read as.
pub(super) trait Value: Sized {
    fn read(text: &str) -> Option<Self>;
}

macro_rules! int_value {
    ($($t:ty),*) => {$(
        impl Value for $t {
            fn read(text: &str) -> Option<Self> {
                int(text).and_then(|v| <$t>::try_from(v).ok())
            }
        }
    )*};
}
int_value!(u8, u16, u32, u64, usize);

impl Value for f32 {
    fn read(text: &str) -> Option<Self> {
        text.trim().parse::<f32>().ok().filter(|v| v.is_finite())
    }
}

/// A group of numbers read together under one prefix (`<prefix>.<field>`); the first one missing is
/// the group's error.
macro_rules! layout {
    ($(#[$doc:meta])* $name:ident = $prefix:literal { $($field:ident: $ty:ty),* $(,)? }) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq)]
        pub(in $crate::cheats::engine) struct $name {
            $(pub(in $crate::cheats::engine) $field: $ty,)*
        }
        impl $name {
            pub(in $crate::cheats::engine) fn load(d: &$crate::cheats::engine::data::Data) -> Result<Self, String> {
                Ok(Self { $($field: d.get::<$ty>(concat!($prefix, ".", stringify!($field)))?,)* })
            }
        }
    };
}
pub(super) use layout;

/// A run of bytes to look for; `None` is any byte.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Pattern(Vec<Option<u8>>);

impl Pattern {
    /// From text like `8B 86 ?? ?? 00 00`. A pattern with no byte to look for is none.
    pub(super) fn parse(text: &str) -> Option<Pattern> {
        let bytes = text
            .split_ascii_whitespace()
            .map(|t| match t {
                "??" => Some(None),
                t if t.len() == 2 => u8::from_str_radix(t, 16).ok().map(Some),
                _ => None,
            })
            .collect::<Option<Vec<_>>>()?;
        bytes.iter().any(Option::is_some).then_some(Pattern(bytes))
    }

    pub(super) fn len(&self) -> usize {
        self.0.len()
    }

    /// How many of its bytes are fixed.
    pub(super) fn fixed(&self) -> usize {
        self.0.iter().flatten().count()
    }

    /// Whether `bytes` begins with the pattern.
    pub(super) fn matches(&self, bytes: &[u8]) -> bool {
        bytes.len() >= self.0.len() && self.0.iter().zip(bytes).all(|(want, have)| want.is_none_or(|w| w == *have))
    }

    /// The offsets in `code` the pattern is at, in order, `limit` of them at most.
    pub(super) fn find(&self, code: &[u8], limit: usize) -> Vec<usize> {
        let mut found = Vec::new();
        // The first fixed byte leads the search.
        let Some((lead, byte)) = self.0.iter().enumerate().find_map(|(i, b)| b.map(|b| (i, b))) else {
            return found;
        };
        let mut from = lead;
        while found.len() < limit && from < code.len() {
            let Some(step) = code[from..].iter().position(|&b| b == byte) else { break };
            let start = from + step - lead;
            if self.matches(&code[start..]) {
                found.push(start);
            }
            from += step + 1;
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    layout!(
        /// A made-up group for the test.
        Thing = "thing" { at: usize, kind: u8, scale: f32 }
    );

    #[test]
    fn lines_are_names_and_values() {
        let d = Data::parse("# a comment\n\nthing.at = 0x1_0  # sixteen\nthing.kind = 7\nthing.scale = 2.5\nlist = Alpha beta\n").unwrap();
        assert_eq!(d.len(), 4);
        assert_eq!(d.get::<usize>("thing.at"), Ok(16));
        assert_eq!(d.get::<f32>("thing.scale"), Ok(2.5));
        assert_eq!(d.words("list"), ["alpha", "beta"]);
        assert!(d.words("none").is_empty());
        assert_eq!(Thing::load(&d), Ok(Thing { at: 16, kind: 7, scale: 2.5 }));
        assert!(d.get::<u8>("thing.at").is_ok());
        assert!(d.get::<u64>("nothing").unwrap_err().contains("has no nothing"));
        let names: Vec<&str> = d.with_prefix("thing.").map(|(k, _)| k).collect();
        assert_eq!(names, ["thing.at", "thing.kind", "thing.scale"]);
    }

    #[test]
    fn a_bad_line_says_which() {
        assert_eq!(Data::parse("a = 1\nb 2\n").unwrap_err(), "line 2: no '='");
        assert_eq!(Data::parse("a = 1\na = 2\n").unwrap_err(), "line 2: a is given twice");
        assert!(Data::parse("a b = 1\n").unwrap_err().starts_with("line 1"));
        let d = Data::parse("big = 0x100\nneg = -1\nhex = 0xZZ\n").unwrap();
        assert!(d.get::<u8>("big").is_err(), "too big for a byte");
        assert!(d.get::<u32>("neg").is_err() && d.get::<u32>("hex").is_err());
        assert!(Thing::load(&d).unwrap_err().contains("thing.at"));
    }

    #[test]
    fn fields_and_bytes_read() {
        let d = Data::parse("x = 0x10 | 01 02 FF | 01 ?? FF | global 3 7\ny = 1 2 3\n").unwrap();
        assert_eq!(d.fields("x").unwrap(), ["0x10", "01 02 FF", "01 ?? FF", "global 3 7"]);
        assert_eq!(bytes("01 02 FF"), Some(vec![1, 2, 0xFF]));
        assert_eq!(bytes(""), None);
        assert_eq!(bytes("01 2"), None);
        assert!(d.bytes("y").is_err());
        assert_eq!(int("0xAB_CD"), Some(0xABCD));
        assert_eq!(int("1_000"), Some(1000));
    }

    #[test]
    fn a_pattern_reads_and_finds_its_places() {
        assert!(Pattern::parse("").is_none());
        assert!(Pattern::parse("?? ??").is_none(), "nothing to look for");
        assert!(Pattern::parse("8B 1").is_none() && Pattern::parse("GG").is_none());
        let p = Pattern::parse("8B ?? 00").unwrap();
        assert_eq!((p.len(), p.fixed()), (3, 2));
        let code = [0x8B, 0x01, 0x00, 0x8B, 0xFF, 0x00, 0x8B, 0x01, 0x01];
        assert_eq!(p.find(&code, 10), [0, 3]);
        assert_eq!(p.find(&code, 1), [0]);
        assert!(p.matches(&code[3..]) && !p.matches(&code[6..]) && !p.matches(&code[7..]));
        // A leading wildcard: the first fixed byte leads the search.
        assert_eq!(Pattern::parse("?? 00 8B").unwrap().find(&code, 10), [1, 4]);
    }
}
