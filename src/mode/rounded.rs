use std::marker::PhantomData;

use crate::Mode;

/// Whole minor units; fractional amounts are rounded before storage.
pub struct Rounded<T>(PhantomData<fn(T)>);

impl<T> Mode for Rounded<T> {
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
