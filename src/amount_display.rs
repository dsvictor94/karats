//! Amount-only formatting wrapper ([`AmountDisplay`]).
//!
//! The currency code is omitted; see [`Money::display_amount`](crate::Money::display_amount)
//! and [`AnyMoney::display_amount`](crate::AnyMoney::display_amount).

/// Borrows `T` and writes that store's amount text, without the currency code.
///
/// The reference is the type argument, so this wrapper has no coefficient and
/// no scale of its own. Construct it only via
/// [`Money::display_amount`](crate::Money::display_amount) or
/// [`AnyMoney::display_amount`](crate::AnyMoney::display_amount).
///
/// The text is an optional minus, digits, and a dot when the scale is nonzero.
/// No thousands separator. Scale 2 for `-199` minor units is `-1.99`. Scale 0
/// has no decimal point. Turning it into a `String` (requires feature `alloc`)
/// needs the `alloc` feature. [`Display`](core::fmt::Display) itself does not.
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
