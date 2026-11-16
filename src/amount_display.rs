//! Amount-only formatting wrapper ([`AmountDisplay`]).
//!
//! The currency code is omitted; see [`Money::display_amount`](crate::Money::display_amount)
//! and [`AnyMoney::display_amount`](crate::AnyMoney::display_amount).

/// Borrows `T` and writes that store's canonical amount text.
///
/// The reference is the type argument, so this wrapper has no coefficient
/// and no scale of its own. Construct it only via
/// [`Money::display_amount`](crate::Money::display_amount) or
/// [`AnyMoney::display_amount`](crate::AnyMoney::display_amount).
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