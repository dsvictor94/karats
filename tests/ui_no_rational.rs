#![cfg(not(feature = "rational"))]

#[test]
fn compile_fail_without_rational() {
    let tests = trybuild::TestCases::new();
    tests.compile_fail("tests/ui/no_rational/*.rs");
}
