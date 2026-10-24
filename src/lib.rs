use std::marker::PhantomData;

mod mode;
mod money;

pub use mode::Rounded;

pub trait Mode {
    type Container: Copy + PartialEq + Eq + std::fmt::Debug;
}

pub trait CurrencyKind: std::fmt::Debug {}

pub struct Currency<'a> {
    code: &'a str,
    minor_units: u8,
}

#[repr(transparent)]
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct Money<C: CurrencyKind, M: Mode> {
    value: M::Container,
    currency: PhantomData<C>,
}

pub struct AnyMoney<'a, M: Mode> {
    value: M::Container,
    currency: &'a Currency<'a>,
}
