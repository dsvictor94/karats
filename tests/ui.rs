use std::fs;
use std::process::Command;

fn rust_src_installed() -> bool {
    Command::new("rustup")
        .args(["component", "list", "--installed"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).contains("rust-src"))
        .unwrap_or(false)
}

fn blessed_dir() -> &'static str {
    let version = Command::new("rustc")
        .arg("--version")
        .output()
        .expect("rustc --version");
    let version = String::from_utf8_lossy(&version.stdout);
    if version.contains("1.85.") {
        "tests/ui/stderr-1.85"
    } else {
        "tests/ui/stderr-stable"
    }
}

fn sync_ui_stderr() {
    let dir = blessed_dir();
    for entry in fs::read_dir(dir).expect("ui stderr dir") {
        let entry = entry.expect("ui stderr entry");
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if !name_str.ends_with(".stderr") || name_str.contains("rust_src_suffix") {
            continue;
        }
        let dest = format!("tests/ui/{name_str}");
        fs::copy(entry.path(), dest).expect("copy ui stderr");
    }
    prepare_branded_sum_stderr();
}

/// Canonical `branded_sum` stderr ends at the `$RUST/.../iterator.rs` line. When `rust-src`
/// is installed, rustc appends standard library source lines; append the saved suffix so
/// trybuild's comparison still matches.
fn prepare_branded_sum_stderr() {
    let dir = blessed_dir();
    let base = fs::read_to_string(format!("{dir}/branded_sum.stderr")).expect("branded_sum.stderr");
    let mut expected = base;
    if rust_src_installed() {
        let suffix = fs::read_to_string(format!("{dir}/branded_sum.rust_src_suffix.stderr"))
            .expect("branded_sum.rust_src_suffix.stderr");
        if !expected.ends_with('\n') {
            expected.push('\n');
        }
        expected.push_str(&suffix);
        if !expected.ends_with('\n') {
            expected.push('\n');
        }
    }
    fs::write("tests/ui/branded_sum.stderr", expected).expect("write branded_sum.stderr");
}

#[test]
fn compile_fail() {
    sync_ui_stderr();

    let tests = trybuild::TestCases::new();
    tests.compile_fail("tests/ui/bad_*.rs");
    tests.compile_fail("tests/ui/branded_from_*.rs");
    tests.compile_fail("tests/ui/branded_sum.rs");
    tests.compile_fail("tests/ui/cross_*.rs");
    tests.compile_fail("tests/ui/registry_*.rs");
    tests.compile_fail("tests/ui/removed_*.rs");
    tests.compile_fail("tests/ui/scalar_*.rs");
    tests.compile_fail("tests/ui/two_brands.rs");

    if std::env::var("TRYBUILD")
        .map(|v| v.eq_ignore_ascii_case("overwrite"))
        .unwrap_or(false)
    {
        refresh_branded_sum_blessed();
    }
}

fn refresh_branded_sum_blessed() {
    let generated = fs::read_to_string("tests/ui/branded_sum.stderr").expect("branded_sum.stderr");
    const MARKER: &str = "note: required by a bound in `std::iter::Iterator::sum`\n --> $RUST/core/src/iter/traits/iterator.rs\n";
    let Some((base, suffix)) = generated.split_once(MARKER) else {
        return;
    };
    let base = format!("{base}{MARKER}");
    for dir in ["tests/ui/stderr-1.85", "tests/ui/stderr-stable"] {
        fs::write(format!("{dir}/branded_sum.stderr"), &base).expect("write base");
        fs::write(format!("{dir}/branded_sum.rust_src_suffix.stderr"), suffix)
            .expect("write suffix");
    }
}
