use std::fs;
use std::process::Command;

fn sync_ui_stderr() {
    let version = Command::new("rustc")
        .arg("--version")
        .output()
        .expect("rustc --version");
    let version = String::from_utf8_lossy(&version.stdout);
    let dir = if version.contains("1.85.") {
        "tests/ui/stderr-1.85"
    } else {
        "tests/ui/stderr-stable"
    };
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
    sync_ui_stderr();
    let tests = trybuild::TestCases::new();
    tests.compile_fail("tests/ui/*.rs");
}
