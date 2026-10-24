use std::cmp::{Eq, Ord, PartialEq, PartialOrd};
use std::hash::Hash;
use std::marker::PhantomData;

use crate::Mode;

/// Rounding toward zero; amounts are stored as whole minor units in `T` ([`Mode::Container`]).
///
/// When converting from fractional values, rounding is **toward zero** (truncation):
/// `1.9` becomes `1`, and `-1.9` becomes `-1`.
#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Rounded<T>(PhantomData<T>);

impl<T> Mode for Rounded<T>
where
    T: Copy + PartialEq + Eq + PartialOrd + Ord + Hash,
{
    type Container = T;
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
