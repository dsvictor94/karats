#![allow(private_bounds)]

use core::iter::Sum;
use core::ops::{Add, AddAssign, Mul, MulAssign, Neg, Sub, SubAssign};

use crate::currency::{CurrencyKind, StaticCurrency};
use crate::error;
use crate::money::{AnyMoney, Money};
use crate::round::Round;
use crate::scalar::ScalarFor;
use crate::store::Store;

use super::core::CoreArithmetic;
use super::zero::ZeroRaw;

impl<C: CurrencyKind, S> Add for Money<C, S>
where
    S: Store + CoreArithmetic,
{
    type Output = Self;
    /// # Panics
    ///
    /// Panics on overflow (same as `checked_add`).
    fn add(self, rhs: Self) -> Self {
        self.checked_add(rhs).expect("money addition overflowed")
    }
}

impl<C: CurrencyKind, S> Sub for Money<C, S>
where
    S: Store + CoreArithmetic,
{
    type Output = Self;
    /// # Panics
    ///
    /// Panics on overflow (same as `checked_sub`).
    fn sub(self, rhs: Self) -> Self {
        self.checked_sub(rhs).expect("money subtraction overflowed")
    }
}

impl<C: CurrencyKind, S> Neg for Money<C, S>
where
    S: Store + CoreArithmetic,
{
    type Output = Self;
    /// # Panics
    ///
    /// Panics on overflow (same as `checked_neg`).
    fn neg(self) -> Self {
        self.checked_neg().expect("money negation overflowed")
    }
}

impl<C: CurrencyKind, S> Mul<i64> for Money<C, S>
where
    S: Store + CoreArithmetic,
    i64: ScalarFor<S>,
{
    type Output = Self;
    /// # Panics
    ///
    /// Panics when the product is not exact or does not fit.
    fn mul(self, rhs: i64) -> Self {
        error::expect_mul_exact(self.checked_mul(rhs, Round::Unnecessary))
    }
}

impl<C: CurrencyKind, S> Mul<Money<C, S>> for i64
where
    S: Store + CoreArithmetic,
    i64: ScalarFor<S>,
{
    type Output = Money<C, S>;
    /// # Panics
    ///
    /// Panics when the product is not exact or does not fit.
    fn mul(self, rhs: Money<C, S>) -> Money<C, S> {
        error::expect_mul_exact(rhs.checked_mul(self, Round::Unnecessary))
    }
}

impl<C: CurrencyKind, S> AddAssign for Money<C, S>
where
    S: Store + CoreArithmetic,
{
    fn add_assign(&mut self, rhs: Self) {
        *self = self.checked_add(rhs).expect("money addition overflowed");
    }
}

impl<C: CurrencyKind, S> SubAssign for Money<C, S>
where
    S: Store + CoreArithmetic,
{
    fn sub_assign(&mut self, rhs: Self) {
        *self = self.checked_sub(rhs).expect("money subtraction overflowed");
    }
}

impl<C: CurrencyKind, S> MulAssign<i64> for Money<C, S>
where
    S: Store + CoreArithmetic,
    i64: ScalarFor<S>,
{
    fn mul_assign(&mut self, rhs: i64) {
        *self = error::expect_mul_exact(self.checked_mul(rhs, Round::Unnecessary));
    }
}

impl<C: StaticCurrency, S> Sum for Money<C, S>
where
    S: Store + CoreArithmetic + ZeroRaw,
{
    /// # Panics
    ///
    /// Panics when any addition in the fold overflows (same as the `+` operator).
    fn sum<I: Iterator<Item = Self>>(iter: I) -> Self {
        iter.fold(Self::new_raw(S::zero_raw()), |acc, item| acc + item)
    }
}

impl<'a, S> Neg for AnyMoney<'a, S>
where
    S: Store + CoreArithmetic,
{
    type Output = Self;
    /// # Panics
    ///
    /// Panics on overflow (same as `checked_neg`).
    fn neg(self) -> Self {
        self.checked_neg().expect("money negation overflowed")
    }
}

impl<'a, S> Mul<i64> for AnyMoney<'a, S>
where
    S: Store + CoreArithmetic,
    i64: ScalarFor<S>,
{
    type Output = Self;
    /// # Panics
    ///
    /// Panics when the product is not exact or does not fit.
    fn mul(self, rhs: i64) -> Self {
        error::expect_mul_exact(self.checked_mul(rhs, Round::Unnecessary))
    }
}

impl<'a, S> Mul<AnyMoney<'a, S>> for i64
where
    S: Store + CoreArithmetic,
    i64: ScalarFor<S>,
{
    type Output = AnyMoney<'a, S>;
    /// # Panics
    ///
    /// Panics when the product is not exact or does not fit.
    fn mul(self, rhs: AnyMoney<'a, S>) -> AnyMoney<'a, S> {
        error::expect_mul_exact(rhs.checked_mul(self, Round::Unnecessary))
    }
}

impl<'a, S> MulAssign<i64> for AnyMoney<'a, S>
where
    S: Store + CoreArithmetic,
    i64: ScalarFor<S>,
{
    fn mul_assign(&mut self, rhs: i64) {
        *self = error::expect_mul_exact(self.checked_mul(rhs, Round::Unnecessary));
    }
}

#[cfg(feature = "decimal")]
mod dec_ops {
    use super::*;
    use crate::store::Dec;
    use rust_decimal::Decimal;

    impl<C: CurrencyKind> Mul<Decimal> for Money<C, Dec>
    where
        Decimal: ScalarFor<Dec>,
    {
        type Output = Money<C, Dec>;
        /// # Panics
        ///
        /// Panics when the product is not exact or does not fit.
        fn mul(self, rhs: Decimal) -> Self {
            error::expect_mul_exact(self.checked_mul(rhs, Round::Unnecessary))
        }
    }

    impl<C: CurrencyKind> Mul<Money<C, Dec>> for Decimal
    where
        Decimal: ScalarFor<Dec>,
    {
        type Output = Money<C, Dec>;
        /// # Panics
        ///
        /// Panics when the product is not exact or does not fit.
        fn mul(self, rhs: Money<C, Dec>) -> Money<C, Dec> {
            error::expect_mul_exact(rhs.checked_mul(self, Round::Unnecessary))
        }
    }

    impl<C: CurrencyKind> MulAssign<Decimal> for Money<C, Dec>
    where
        Decimal: ScalarFor<Dec>,
    {
        fn mul_assign(&mut self, rhs: Decimal) {
            *self = error::expect_mul_exact(self.checked_mul(rhs, Round::Unnecessary));
        }
    }

    impl<'a> Mul<Decimal> for AnyMoney<'a, Dec>
    where
        Decimal: ScalarFor<Dec>,
    {
        type Output = AnyMoney<'a, Dec>;
        /// # Panics
        ///
        /// Panics when the product is not exact or does not fit.
        fn mul(self, rhs: Decimal) -> Self {
            error::expect_mul_exact(self.checked_mul(rhs, Round::Unnecessary))
        }
    }

    impl<'a> Mul<AnyMoney<'a, Dec>> for Decimal
    where
        Decimal: ScalarFor<Dec>,
    {
        type Output = AnyMoney<'a, Dec>;
        /// # Panics
        ///
        /// Panics when the product is not exact or does not fit.
        fn mul(self, rhs: AnyMoney<'a, Dec>) -> AnyMoney<'a, Dec> {
            error::expect_mul_exact(rhs.checked_mul(self, Round::Unnecessary))
        }
    }

    impl<'a> MulAssign<Decimal> for AnyMoney<'a, Dec>
    where
        Decimal: ScalarFor<Dec>,
    {
        fn mul_assign(&mut self, rhs: Decimal) {
            *self = error::expect_mul_exact(self.checked_mul(rhs, Round::Unnecessary));
        }
    }
}