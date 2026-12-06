//! Amount-only formatting wrapper ([`AmountDisplay`]).
//!
//! The currency code is omitted; see [`Money::display_amount`](crate::Money::display_amount)
//! and [`AnyMoney::display_amount`](crate::AnyMoney::display_amount).

/// Formats a borrowed amount without its currency code.
///
/// Build this only through [`Money::display_amount`](crate::Money::display_amount) or
/// [`AnyMoney::display_amount`](crate::AnyMoney::display_amount). The type parameter
/// selects the store; this wrapper carries no separate scale.
///
/// Output is an optional minus, digits, and a fractional part when the scale is
/// nonzero (no thousands separator). At scale 2, `-199` minor units becomes
/// `-1.99`. [`Display`](core::fmt::Display) writes into the formatter; building a
/// `String` needs the `alloc` feature.
pub struct AmountDisplay<T>(pub(crate) T);

impl<T> Copy for AmountDisplay<T> where T: Copy {}

impl<T> Clone for AmountDisplay<T>
where
    T: Clone,
{
    fn clone(&self) -> Self {
        AmountDisplay(self.0.clone())
    }
}

impl<T: core::fmt::Debug> core::fmt::Debug for AmountDisplay<T> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        self.0.fmt(f)
    }
}
