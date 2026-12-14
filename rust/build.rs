//! Embed the PerMonitorV2 manifest into the Windows executable.
//! The GNU cross check has no resource compiler; the process still calls
//! `SetProcessDpiAwarenessContext` before the first window.

use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    let target = std::env::var("TARGET").unwrap_or_default();
    println!("cargo:rerun-if-changed=app.manifest");
    println!("cargo:rerun-if-changed=build.rs");
    if !target.contains("windows") {
        return;
    }
    let manifest = PathBuf::from("app.manifest");
    if !manifest.exists() {
        panic!("app.manifest is missing");
    }
    let manifest = manifest.canonicalize().unwrap_or(manifest);
    if target.contains("windows-msvc") {
        embed_msvc(&manifest);
    } else if let Some(windres) = find_on_path(&["windres", "x86_64-w64-mingw32-windres", "llvm-windres"]) {
        embed_gnu(&windres, &manifest);
    } else {
        println!("cargo:warning=no windres; the gnu build has no embedded DPI manifest");
    }
}

fn embed_msvc(manifest: &Path) {
    let rc = find_rc().unwrap_or_else(|| {
        panic!("rc.exe not found; the Windows build must embed the PerMonitorV2 manifest");
    });
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let rc_path = out_dir.join("halcyon.rc");
    let res_path = out_dir.join("halcyon.res");
    let manifest_rc = manifest.display().to_string().replace('\\', "/");
    std::fs::write(&rc_path, format!("1 24 \"{manifest_rc}\"\n")).expect("write rc");
    let status = Command::new(&rc)
        .arg("/nologo")
        .arg("/fo")
        .arg(&res_path)
        .arg(&rc_path)
        .status()
        .unwrap_or_else(|e| panic!("failed to run {}: {e}", rc.display()));
    if !status.success() {
        panic!("rc.exe failed to compile the DPI manifest");
    }
    println!("cargo:rustc-link-arg-bins={}", res_path.display());
    println!("cargo:rustc-link-arg-bins=/MANIFEST:NO");
}

fn embed_gnu(windres: &Path, manifest: &Path) {
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let rc_path = out_dir.join("halcyon.rc");
    let obj_path = out_dir.join("halcyon-manifest.o");
    let manifest_rc = manifest.display().to_string().replace('\\', "/");
    std::fs::write(&rc_path, format!("1 24 \"{manifest_rc}\"\n")).expect("write rc");
    let status = Command::new(windres)
        .arg("-O")
        .arg("coff")
        .arg(&rc_path)
        .arg(&obj_path)
        .status()
        .unwrap_or_else(|e| panic!("failed to run {}: {e}", windres.display()));
    if !status.success() {
        panic!("windres failed to compile the DPI manifest");
    }
    println!("cargo:rustc-link-arg-bins={}", obj_path.display());
}

fn find_on_path(names: &[&str]) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        for name in names {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
            let exe = dir.join(format!("{name}.exe"));
            if exe.is_file() {
                return Some(exe);
            }
        }
    }
    None
}

fn find_rc() -> Option<PathBuf> {
    if let Some(found) = find_on_path(&["rc"]) {
        return Some(found);
    }
    let mut found = Vec::new();
    for kits in [r"C:\Program Files (x86)\Windows Kits\10\bin", r"C:\Program Files\Windows Kits\10\bin"] {
        let Ok(versions) = std::fs::read_dir(kits) else { continue };
        for version in versions.flatten() {
            let rc = version.path().join("x64").join("rc.exe");
            if rc.is_file() {
                found.push(rc);
            }
        }
    }
    found.sort();
    found.pop()
}
