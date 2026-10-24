use std::marker::PhantomData;

use crate::Mode;

/// Rounding toward zero; amounts are stored as whole minor units in `T` ([`Mode::Container`]).
///
/// [`Mode`] is implemented only for `i32` storage today.
///
/// When converting from fractional values, rounding is **toward zero** (truncation):
/// `1.9` becomes `1`, and `-1.9` becomes `-1`.
#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Rounded<T>(PhantomData<T>);

impl Mode for Rounded<i32> {
    type Container = i32;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Mode;

    fn assert_container<M: Mode<Container = i32>>() {}

    #[test]
    fn rounded_i32_stores_minor_units() {
        assert_container::<Rounded<i32>>();
    }
}
