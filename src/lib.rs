use std::any::type_name;
use std::cmp::{Eq, Ord, Ordering, PartialEq, PartialOrd};
use std::hash::{Hash, Hasher};
use std::marker::PhantomData;

mod mode;
mod money;

pub use mode::Rounded;

pub trait Mode {
    type Container: Copy + PartialEq + Eq + PartialOrd + Ord + Hash;
}

pub trait CurrencyKind {}

pub struct Currency<'a> {
    code: &'a str,
    minor_units: u8,
}

#[repr(transparent)]
#[derive(Copy, Clone)]
pub struct Money<C: CurrencyKind, M: Mode> {
    value: M::Container,
    currency: PhantomData<C>,
}

impl<C, M> PartialEq for Money<C, M>
where
    C: CurrencyKind,
    M: Mode,
    <M as Mode>::Container: PartialEq,
{
    fn eq(&self, other: &Self) -> bool {
        self.value == other.value
    }
}

impl<C, M> Eq for Money<C, M>
where
    C: CurrencyKind,
    M: Mode,
    <M as Mode>::Container: Eq,
{
}

impl<C, M> PartialOrd for Money<C, M>
where
    C: CurrencyKind,
    M: Mode,
    <M as Mode>::Container: PartialOrd,
{
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        self.value.partial_cmp(&other.value)
    }
}

impl<C, M> Ord for Money<C, M>
where
    C: CurrencyKind,
    M: Mode,
    <M as Mode>::Container: Ord,
{
    fn cmp(&self, other: &Self) -> Ordering {
        self.value.cmp(&other.value)
    }
}

impl<C, M> Hash for Money<C, M>
where
    C: CurrencyKind,
    M: Mode,
    <M as Mode>::Container: Hash,
{
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.value.hash(state);
    }
}

impl<C, M> std::fmt::Debug for Money<C, M>
where
    C: CurrencyKind,
    M: Mode,
    <M as Mode>::Container: std::fmt::Debug,
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Money")
            .field("value", &self.value)
            .field("currency", &CurrencyName::<C>(PhantomData))
            .finish()
    }
}

struct CurrencyName<C: CurrencyKind>(PhantomData<C>);

impl<C: CurrencyKind> std::fmt::Debug for CurrencyName<C> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(type_name::<C>())
    }
}

pub struct AnyMoney<'a, M: Mode> {
    value: M::Container,
    currency: &'a Currency<'a>,
}
