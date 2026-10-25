//! Arithmetic on [`Money`](crate::Money).
//!
//! Each operation is its own module and is implemented only for the
//! [`Mode`](crate::Mode)s that support it. [`Rounded`](crate::Rounded) adds and
//! subtracts with the container's own operators. The impls are generic over
//! every container for which `Rounded<T>` implements [`Mode`](crate::Mode).
//!
//! # Adding an operation
//!
//! Add a module here and implement the `std::ops` trait for `Money<C, M>` on
//! each mode that supports it. Build the result with `Money`'s crate-private
//! `from_container`.
//!
//! # Supporting an operation on a new mode
//!
//! Add an impl in the operation's module. Do not change [`Money`](crate::Money).

mod add;
mod sub;
