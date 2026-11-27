use crate::error::MoneyError;
use crate::store::Store;

/// Equal split and weighted allocate on integer stores (`Dec` omits this capability).
pub(crate) trait SplitAllocate: Store {
    type SplitParts: ExactSizeIterator<Item = Self::Raw>;
    type Allocation<'a>: ExactSizeIterator<Item = Self::Raw>;

    fn split_parts(raw: Self::Raw, n: usize) -> Result<Self::SplitParts, MoneyError>;
    fn allocate_parts<'a>(
        raw: Self::Raw,
        weights: &'a [u32],
    ) -> Result<Self::Allocation<'a>, MoneyError>;
}