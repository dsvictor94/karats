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

pub struct AnyMoney<'a, M: Mode> {
    value: M::Container,
    currency: &'a Currency<'a>,
}
