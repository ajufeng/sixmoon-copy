//! The installer's icon and version (`setup.rc`, compiled by the Windows SDK's `rc.exe` as
//! sixmoon.exe's are), and a manifest that asks for no administrator: Windows takes a program
//! called "setup" without one for an old installer and asks to run it as administrator, and
//! sixmoon installs for the player alone (`%LOCALAPPDATA%\Programs\sixmoon`), as the player.
fn main() {
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        return;
    }
    println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
    println!("cargo:rustc-link-arg-bins=/MANIFESTUAC:level='asInvoker'");
    println!("cargo:rerun-if-changed=setup.rc");
    println!("cargo:rerun-if-changed=../../assets/sixmoon.ico");
    let rc = std::env::var_os("RC").map(std::path::PathBuf::from).or_else(|| {
        let kits = std::path::Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
        let mut found: Vec<std::path::PathBuf> = std::fs::read_dir(kits)
            .ok()?
            .flatten()
            .map(|e| e.path().join("x64").join("rc.exe"))
            .filter(|p| p.is_file())
            .collect();
        found.sort();
        found.pop()
    });
    let Some(rc) = rc else {
        println!("cargo:warning=no rc.exe (Windows SDK): sixmoon-setup.exe is built without its icon");
        return;
    };
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").expect("cargo sets OUT_DIR"));
    let res = out.join("setup.res");
    let version = std::env::var("CARGO_PKG_VERSION").unwrap_or_default();
    let mut parts = version.split(['.', '-']).map(|p| p.parse::<u32>().unwrap_or(0));
    let (a, b, c) = (parts.next().unwrap_or(0), parts.next().unwrap_or(0), parts.next().unwrap_or(0));
    let status = std::process::Command::new(&rc)
        .args(["/nologo", &format!("/dSIXMOON_V1={a}"), &format!("/dSIXMOON_V2={b}"), &format!("/dSIXMOON_V3={c}")])
        .arg(format!("/dSIXMOON_VERSION=\"{version}\""))
        .arg("/fo")
        .arg(&res)
        .arg("setup.rc")
        .status();
    match status {
        Ok(s) if s.success() => println!("cargo:rustc-link-arg-bins={}", res.display()),
        other => println!("cargo:warning=rc.exe did not compile setup.rc ({other:?}): no icon"),
    }
}
