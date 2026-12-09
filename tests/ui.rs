#![cfg(all(feature = "std", feature = "iso"))]

use std::fs;
use std::process::Command;

fn rustc_is_msrv() -> bool {
    let version = Command::new("rustc")
        .arg("--version")
        .output()
        .expect("rustc --version");
    let version = String::from_utf8_lossy(&version.stdout);
    version.contains("1.85.")
}

fn sync_ui_stderr() {
    let dir = "tests/ui/stderr-1.85";
    for entry in fs::read_dir(dir).expect("ui stderr dir") {
        let entry = entry.expect("ui stderr entry");
        let name = entry.file_name();
        if name.to_string_lossy().ends_with(".stderr") {
            let dest = format!("tests/ui/{name}", name = name.to_string_lossy());
            fs::copy(entry.path(), dest).expect("copy ui stderr");
        }
    }
}

#[test]
fn compile_fail() {
    if !rustc_is_msrv() {
        eprintln!("compile-fail UI tests run on rustc 1.85 only; skipping");
        return;
    }
    sync_ui_stderr();
    let tests = trybuild::TestCases::new();
    tests.compile_fail("tests/ui/*.rs");
}
