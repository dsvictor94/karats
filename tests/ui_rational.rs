#![cfg(feature = "rational")]

#[test]
fn compile_fail_ratio_mul_on_lattice() {
    let tests = trybuild::TestCases::new();
    tests.compile_fail("tests/ui/rational/*.rs");
}

#[test]
fn money_money_div_compiles() {
    let tests = trybuild::TestCases::new();
    tests.pass("tests/ui/rational_pass/*.rs");
}
