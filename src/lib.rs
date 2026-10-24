use std::marker::PhantomData;

mod mode;
mod money;

pub use mode::Rounded;

pub trait Mode {
    type Container;
}

pub trait CurrencyKind {}

pub struct Currency<'a> {
    code: &'a str,
    minor_units: u8,
}

#[repr(transparent)]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Money<C: CurrencyKind, M: Mode>
where
    M::Container: Copy + PartialEq + Eq,
{
    value: M::Container,
    currency: PhantomData<C>,
}

impl<C, M> std::fmt::Debug for Money<C, M>
where
    C: CurrencyKind + std::fmt::Debug,
    M: Mode,
    <M as Mode>::Container: Copy + PartialEq + Eq + std::fmt::Debug,
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Money")
            .field("value", &self.value)
            .field("currency", &self.currency)
            .finish()
    }
}

pub struct AnyMoney<'a, M: Mode> {
    value: M::Container,
    currency: &'a Currency<'a>,
}
