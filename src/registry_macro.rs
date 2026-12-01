//! `#[doc(hidden)]` helpers for `set_registry!`.

#[doc(hidden)]
#[macro_export]
macro_rules! __registry_len {
    () => {
        0usize
    };
    (.. $slice:path $(, $($rest:tt)*)?) => {
        $slice.len() $(+ $crate::__registry_len!($($rest)*))?
    };
    ($marker:path $(, $($rest:tt)*)?) => {
        1usize $(+ $crate::__registry_len!($($rest)*))?
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __registry_write {
    (@fill $out:ident, $at:ident) => {};
    (@fill $out:ident, $at:ident, .. $slice:path $(, $($rest:tt)*)?) => {
        let __slice = $slice;
        let mut __j = 0usize;
        while __j < __slice.len() {
            $out[$at] = __slice[__j];
            $at += 1;
            __j += 1;
        }
        $crate::__registry_write!(@fill $out, $at $(, $($rest)*)?);
    };
    (@fill $out:ident, $at:ident, $marker:path $(, $($rest:tt)*)?) => {
        $out[$at] = <$marker as $crate::StaticCurrency>::INFO;
        $at += 1;
        $crate::__registry_write!(@fill $out, $at $(, $($rest)*)?);
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __registry_table {
    ($($rest:tt)*) => {{
        const __N: usize = $crate::__registry_len!($($rest)*);
        const __TABLE: [&'static $crate::Currency<'static>; __N] = {
            let mut __out = [$crate::registry::helpers::PLACEHOLDER; __N];
            let mut __at = 0usize;
            $crate::__registry_write!(@fill __out, __at, $($rest)*);
            $crate::registry::helpers::assert_table_unique(&__out);
            __out
        };
        &__TABLE
    }};
}

/// Builds a static registry table and calls `set_registry`.
///
/// Syntax: `set_registry!(..iso::ALL, Usd, MyCoin)` — `..slice` splices a table;
/// a bare path is a [`StaticCurrency`](crate::StaticCurrency) marker. Duplicate codes
/// (including the same marker twice or a splice that repeats a code) fail at compile time.
///
/// On targets without `target_has_atomic = "ptr"`, use `set_registry_unchecked!`.
#[macro_export]
macro_rules! set_registry {
    ($($rest:tt)*) => {{
        let __table = $crate::__registry_table!($($rest)*);
        #[cfg(target_has_atomic = "ptr")]
        {
            $crate::set_registry(__table)
        }
        #[cfg(not(target_has_atomic = "ptr"))]
        {
            let _ = __table;
            ::core::compile_error!("use set_registry_unchecked! on targets without pointer atomics");
        }
    }};
}

/// Like `set_registry!`, but calls `set_registry_unchecked`.
///
/// # Safety
///
/// Same contract as `set_registry_unchecked`. Call inside `unsafe { … }`.
#[macro_export]
macro_rules! set_registry_unchecked {
    ($($rest:tt)*) => {{
        let __table = $crate::__registry_table!($($rest)*);
        $crate::set_registry_unchecked(__table)
    }};
}
