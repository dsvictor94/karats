use super::CoreArithmetic;
use crate::error::MoneyError;

/// Equal split and weighted allocate on integer stores (`Dec` omits this capability).
pub(crate) trait SplitAllocate: CoreArithmetic {
    /// Computes truncating `(raw * num) / den` (toward zero) and the non-negative
    /// remainder magnitude `(|raw| * num) % den` (strictly less than `den`).
    fn mul_div_rem(raw: Self::Raw, num: u32, den: u128) -> Result<(Self::Raw, u128), MoneyError>;

    /// One raw unit (used to step parts away from zero when distributing leftover units).
    fn one_raw() -> Self::Raw;
}