//! The reading of GHST's source, on made-up snippets of its shape (no value of the title here).

use super::*;

fn source(files: &[(&'static str, &str)]) -> Source {
    Source { files: files.iter().map(|(k, v)| (*k, (*v).to_owned())).collect() }
}

#[test]
fn numbers_read_as_rust_writes_them() {
    assert_eq!(num("0x1A_2B").unwrap(), Num::Int(0x1A2B));
    assert_eq!(num(" 12u32 ").unwrap(), Num::Int(12));
    assert_eq!(num("-3").unwrap(), Num::Int(-3));
    assert_eq!(num("32.0f32").unwrap(), Num::Float(32.0));
    assert_eq!(num("0b101").unwrap(), Num::Int(5));
    assert!(num("FOO").is_err());
    let mut o = Out::default();
    o.int("a", 9);
    o.int("b", 10);
    o.num("c", Num::Float(32.0));
    assert_eq!(o.lines, ["a = 9", "b = 0xa", "c = 32.0"]);
}

#[test]
fn constants_modules_and_bytes_are_found() {
    let text = "pub mod pool {\n    pub const STRIDE: usize = 0x10;\n}\nconst OTHER: u32 = 7;\nconst B: [u8; 3] = [0x0A, 0xff, 0x10];\n";
    assert_eq!(constant_in("STRIDE", module("pool", text).unwrap(), "pool").unwrap(), Num::Int(16));
    assert_eq!(constant("OTHER", text).unwrap(), Num::Int(7));
    assert!(constant("MISSING", text).unwrap_err().to_string().contains("MISSING was not found"));
    assert_eq!(bytes("[0x0A, 0xff, 0x10]").unwrap(), [0x0A, 0xFF, 0x10]);
    assert_eq!(hexbytes(&[0x0A, 0xFF]), "0A FF");
    assert_eq!(rust_str("AA BB \\\n        CC"), "AA BB CC");
    assert_eq!(unescape(r#"a \"b\" \\ c"#), r#"a "b" \ c"#);
}

#[test]
fn a_repr_c_struct_is_laid_out_as_rust_does() {
    let text = "#[repr(C, align(16))]\nstruct Thing {\n    a: u8,\n    b: u32,\n    c: *const u8,\n    d: [u16; 3],\n}\n";
    let (at, size) = repr_c("Thing", text).unwrap();
    assert_eq!((at["a"], at["b"], at["c"], at["d"]), (0, 4, 8, 16));
    assert_eq!(size, 32);
}

#[test]
fn the_two_crates_are_found_by_their_ending() {
    let ws = "[workspace.dependencies]\nfoo-menu = { path = \"crates/foo-menu\" }\nfoo-sites = { path = \"crates/foo-sites\" }\nwindows-sys = \"0.61.2\"\n";
    assert_eq!(crate_dir(ws, "menu").unwrap(), "crates/foo-menu");
    assert_eq!(crate_dir(ws, "sites").unwrap(), "crates/foo-sites");
    assert!(crate_dir(ws, "other").is_err());
}

#[test]
fn a_file_of_another_version_is_refused_and_nothing_is_read_past_it() {
    let ws = "foo-menu = { path = \"m\" }\nfoo-sites = { path = \"s\" }\n";
    let mut asked = Vec::new();
    let r = Source::read(
        |p| {
            asked.push(p.to_owned());
            Ok(if p == "Cargo.toml" { ws.to_owned() } else { "changed".to_owned() })
        },
        |_| unreachable!("the NativeDB is read last"),
    );
    let e = r.err().expect("refused").to_string();
    assert!(e.contains("is not the copy of GHST Trainer"), "{e}");
    assert_eq!(asked, ["Cargo.toml"], "its own Cargo.toml is checked first");
}

#[test]
fn the_lists_take_classes_pins_and_the_story_first() {
    let catalog = r#"
pub const VEHICLES: [(&str, &str); 4] = [
    ("Some \"Car\"", "carone"),
    ("A Boat", "boatone"),
    ("A Plane", "planeone"),
    ("Some \"Car\"", "carone"),
];
pub const WEAPONS: [Weapon; 1] = [
    Weapon {
        group: "Pistols",
        name: "A Pistol",
        hash: 0x0012_ABCD,
    },
];
"#;
    let classes = r#"
pub const BOATS: [&str; 1] = ["boatone"];
pub const AIRCRAFT: [&str; 1] = [
    "planeone",
];
pub const FLOATS: [&str; 0] = [];
"#;
    let peds = r#"
pub const FIRST: u64 = 0x0000_0000_0000_00B2; // player_two_00
#[rustfmt::skip]
pub static PEDS: [PedModel; 4] = [
    PedModel { name: "X", model: "zz_walker_m_01", hash: 0xA1 },
    PedModel { name: "X", model: "cs_some_body", hash: 0xA2 },
    PedModel { name: "X", model: "a_c_cat_01", hash: 0xA3 },
    PedModel { name: "X", model: "player_two_00", hash: 0xB2 },
];
pub const PINNED: [(&str, u64); 1] = [("Hero", FIRST)];
"#;
    let loadouts = "loadout\tjoaat\tdisplay\tseen_in\tname_from\nLO_ONE_SUPPRESSED\t0x0000ABCD\t\tscript\trpf\nLO_TWO\t0x00001234\t\tscript\trpf\n";
    let s = source(&[("catalog", catalog), ("classes", classes), ("peds", peds), ("loadouts", loadouts)]);
    let l = make_lists(&s).unwrap();
    let lines: Vec<&str> = l.text.lines().filter(|l| !l.starts_with('#')).collect();
    assert_eq!(
        lines,
        [
            "car\tcarone\tSome \"Car\"",
            "boat\tboatone\tA Boat",
            "air\tplaneone\tA Plane",
            "weapon\t0012ABCD\tPistols\tA Pistol",
            "loadout\t0000ABCD\tLO_ONE_SUPPRESSED",
            "ped\t00000000000000B2\tHero",
            "ped\t00000000000000A2\tSome Body (cs_some_body)",
            "ped\t00000000000000A3\ta_c_cat_01",
            "ped\t00000000000000A1\tzz_walker_m_01",
        ]
    );
    assert_eq!((l.vehicles, l.weapons, l.loadouts, l.characters), (3, 1, 1, 4));
    assert!(l.text.ends_with("\r\n"));
}

#[test]
fn a_story_name_is_its_model_words() {
    assert_eq!(shown("cs_mandy"), "Mandy (cs_mandy)");
    assert_eq!(shown("ig_big_boss_02"), "Big Boss (ig_big_boss_02)");
    assert_eq!(shown("player_00"), "player_00 (player_00)");
    assert_eq!(shown("a_m_y_beach_01"), "a_m_y_beach_01");
}

#[test]
fn nothing_of_the_title_is_written_here() {
    // The repository's rule (docs/asset-policy.md): this file reads the shapes of GHST's source and
    // the names of its constants. No byte pattern of the title: four hexadecimal bytes in a row.
    let me = include_str!("../cheat_data.rs");
    let row = every(r"\b[0-9A-F]{2} [0-9A-F]{2} [0-9A-F]{2} [0-9A-F]{2}\b", me);
    assert!(row.is_empty(), "{row:?}");
}

/// For a new GHST version: `SIXMOON_GHST_DIR=<its workspace> cargo test -p sixmoon --locked
/// print_the_pins -- --ignored --nocapture` prints the BLAKE3 of each file, for [`FILES`].
#[test]
#[ignore]
fn print_the_pins() {
    let dir = std::path::PathBuf::from(std::env::var_os("SIXMOON_GHST_DIR").expect("SIXMOON_GHST_DIR"));
    let workspace = std::fs::read_to_string(dir.join("Cargo.toml")).unwrap();
    let (menu, sites) = (crate_dir(&workspace, "menu").unwrap(), crate_dir(&workspace, "sites").unwrap());
    for (what, path, _) in FILES {
        let path = path.replace("{menu}", &menu).replace("{sites}", &sites);
        let text = std::fs::read_to_string(dir.join(&path)).unwrap();
        println!("PIN {what} {}", blake3::hash(text.as_bytes()).to_hex());
    }
}
