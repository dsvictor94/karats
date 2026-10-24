use std::marker::PhantomData;

use crate::Mode;

/// Rounding toward zero; amounts are stored as whole minor units in `T` ([`Mode::Container`]).
///
/// [`Mode`] is implemented only for a fixed set of storage types (`i32`, `i64`).
///
/// When converting from fractional values, rounding is **toward zero** (truncation):
/// `1.9` becomes `1`, and `-1.9` becomes `-1`.
#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Rounded<T>(PhantomData<T>);

impl Mode for Rounded<i32> {
    type Container = i32;
}

impl Mode for Rounded<i64> {
    type Container = i64;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Mode;

    #[test]
    fn i32_and_i64_containers() {
        fn assert_i32<M: Mode<Container = i32>>() {}
        fn assert_i64<M: Mode<Container = i64>>() {}

        assert_i32::<Rounded<i32>>();
        assert_i64::<Rounded<i64>>();
    }
}
