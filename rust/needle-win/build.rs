use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=resources/lyricis.rc");
    println!("cargo:rerun-if-changed=resources/Lyricis.ico");
    println!("cargo:rerun-if-changed=resources/app.manifest");
    println!("cargo:rerun-if-changed=src/shaders/live_shaders.hlsl");
    println!("cargo:rerun-if-changed=src/shaders/lyrics_shaders.hlsl");
    println!("cargo:rerun-if-changed=src/shaders/egui_dx11.hlsl");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR set"));
    let res_file = out_dir.join("lyricis.res");
    let manifest_dir =
        PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR set"));

    let mut rc_bins = vec![
        PathBuf::from("/opt/homebrew/opt/llvm/bin/llvm-rc"),
        PathBuf::from("llvm-rc"),
        PathBuf::from("rc.exe"),
    ];
    if let Ok(path_env) = env::var("PATH") {
        for dir in env::split_paths(&path_env) {
            rc_bins.push(dir.join("llvm-rc"));
        }
    }

    let rc_tool = rc_bins
        .into_iter()
        .find(|p| p.components().count() == 1 || p.exists())
        .expect("No resource compiler (llvm-rc / rc.exe) found");

    let mut cmd = Command::new(&rc_tool);
    cmd.current_dir(manifest_dir.join("resources"))
        .arg("/no-preprocess")
        .arg("/C")
        .arg("65001")
        .arg("/FO")
        .arg(&res_file)
        .arg("lyricis.rc");

    let out = cmd.output().expect("Failed to launch llvm-rc");
    if !out.status.success() {
        panic!(
            "llvm-rc failed ({:?}): stdout={} stderr={}",
            out.status,
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
    }

    println!("cargo:rustc-link-arg-bins={}", res_file.display());
}
