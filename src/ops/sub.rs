use std::ops::Sub;

use crate::currency::CurrencyKind;
use crate::mode::{Mode, Rounded};
use crate::money::Money;

impl<C, T> Sub for Money<C, Rounded<T>>
where
    C: CurrencyKind,
    Rounded<T>: Mode<Container = T>,
    T: Copy + Sub<Output = T>,
{
    type Output = Self;

    fn sub(self, rhs: Self) -> Self::Output {
        Self::from_container(self.into_container() - rhs.into_container())
    }
}

#[cfg(test)]
mod tests {
    use crate::{CurrencyKind, Money, Rounded};

    #[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    struct Usd;
    impl CurrencyKind for Usd {}

    #[test]
    fn subtracts_minor_units() {
        let left = Money::<Usd, Rounded<i32>>::from_minor_units(100);
        let right = Money::<Usd, Rounded<i32>>::from_minor_units(40);
        assert_eq!((left - right).minor_units(), 60);
    }
}
