//! Sealed capability traits over store raw values. Implementations live on each
//! store module; blanket inherent methods live on [`Money`](crate::Money),
//! [`AnyMoney`](crate::AnyMoney), and [`CurrencyGuard`](crate::CurrencyGuard).

mod core;
mod split;
mod zero;

pub(crate) use core::CoreArithmetic;
pub(crate) use split::SplitAllocate;
pub(crate) use zero::ZeroRaw;