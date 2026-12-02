//! sixmoon.exe exports `D3D12SDKVersion` and `D3D12SDKPath` (main.rs): Windows'
//! Direct3D 12 reads them from the process's executable to load Microsoft's
//! newer runtime from `D3D12\` beside it. An executable exports nothing by
//! itself, so the linker is told to.
//!
//! Direct3D 12 reads `D3D12SDKVersion` when `d3d12.dll` is loaded. Imported the
//! usual way, it is loaded before `main` runs, so the version `main` sets from
//! the `D3D12` folder (or Windows' own, without one) came too late and every
//! start asked for 614. Loaded on its first use instead, it reads that version.
//!
//! `/EXPORT:` and `/DELAYLOAD:` are MSVC's. A GNU linker takes the same two
//! names from a module definition file, and exporting them there also keeps
//! them from `--gc-sections`; without it the executable's export directory is
//! empty, Windows never sees a version, and every start asks its own Direct3D
//! 12 for shader model 6.6 — which Windows 10's stops at 6.5, so the game is
//! refused before a frame is drawn. `d3d12.dll` is imported the usual way
//! there: loaded before `main`, it reads the 614 the static starts with, which
//! is the version the `D3D12` folder holds.
fn main() {
    log_hook();
    match std::env::var("CARGO_CFG_TARGET_ENV").as_deref() {
        Ok("msvc") => {
            icon_and_version();
            println!("cargo:rustc-link-arg-bins=/EXPORT:D3D12SDKVersion,DATA");
            println!("cargo:rustc-link-arg-bins=/EXPORT:D3D12SDKPath,DATA");
            println!("cargo:rustc-link-arg-bins=/DELAYLOAD:d3d12.dll");
            println!("cargo:rustc-link-arg-bins=delayimp.lib");
        }
        _ => {
            let out = std::env::var("OUT_DIR").expect("cargo sets OUT_DIR");
            let def = std::path::Path::new(&out).join("sixmoon-exports.def");
            std::fs::write(&def, "EXPORTS\nD3D12SDKVersion DATA\nD3D12SDKPath DATA\n")
                .expect("the .def is written into OUT_DIR");
            println!("cargo:rustc-link-arg-bins={}", def.display());
        }
    }
}
/// The icon and version information (`sixmoon.rc`), compiled by the Windows SDK's `rc.exe`
/// (`RC` if set, else the newest one under Windows Kits) and linked into the program. Without
/// an SDK the program is built as before, with Windows' plain icon.
fn icon_and_version() {
    println!("cargo:rerun-if-changed=sixmoon.rc");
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
        println!("cargo:warning=no rc.exe (Windows SDK): sixmoon.exe is built without its icon");
        return;
    };
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").expect("cargo sets OUT_DIR"));
    let res = out.join("sixmoon.res");
    let version = std::env::var("CARGO_PKG_VERSION").unwrap_or_default();
    let mut parts = version.split(['.', '-']).map(|p| p.parse::<u32>().unwrap_or(0));
    let (a, b, c) = (parts.next().unwrap_or(0), parts.next().unwrap_or(0), parts.next().unwrap_or(0));
    let status = std::process::Command::new(&rc)
        .args(["/nologo", &format!("/dSIXMOON_V1={a}"), &format!("/dSIXMOON_V2={b}"), &format!("/dSIXMOON_V3={c}")])
        .arg(format!("/dSIXMOON_VERSION=\"{version}\""))
        .arg("/fo")
        .arg(&res)
        .arg("sixmoon.rc")
        .status();
    match status {
        Ok(s) if s.success() => println!("cargo:rustc-link-arg-bins={}", res.display()),
        other => println!("cargo:warning=rc.exe did not compile sixmoon.rc ({other:?}): no icon"),
    }
}

/// Where the launcher's "Send the log" posts (`SIXMOON_LOG_HOOK`, `launcher.rs`): the variable
/// if set, else the first line of `sixmoon-private\log-hook.txt` beside the repository, a file
/// never in it. Neither: the launcher saves the log on the desktop instead.
fn log_hook() {
    println!("cargo:rerun-if-env-changed=SIXMOON_LOG_HOOK");
    let Ok(dir) = std::env::var("CARGO_MANIFEST_DIR") else { return };
    let file = std::path::Path::new(&dir).join("..").join("..").join("..").join("sixmoon-private").join("log-hook.txt");
    println!("cargo:rerun-if-changed={}", file.display());
    if std::env::var_os("SIXMOON_LOG_HOOK").is_some() {
        return;
    }
    let hook = std::fs::read_to_string(&file).ok().and_then(|t| t.lines().next().map(|l| l.trim().to_owned())).unwrap_or_default();
    if hook.starts_with("https://") {
        println!("cargo:rustc-env=SIXMOON_LOG_HOOK={hook}");
    }
}
