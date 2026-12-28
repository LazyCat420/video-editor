//! Standardized verification primitives: zero-overhead contract macros, finite boundary
//! newtypes, and compile-time layout assertions.

/// Checks a function precondition in debug and test builds; compiles out in release.
#[macro_export]
macro_rules! debug_requires {
    ($cond:expr $(,)?) => {{
        #[cfg(any(debug_assertions, test))]
        assert!($cond, "requires violated: {}", stringify!($cond));
    }};
    ($cond:expr, $($arg:tt)+) => {{
        #[cfg(any(debug_assertions, test))]
        assert!($cond, "requires violated: {}", format_args!($($arg)+));
    }};
}

/// Checks a function postcondition in debug and test builds; compiles out in release.
#[macro_export]
macro_rules! debug_ensures {
    ($cond:expr $(,)?) => {{
        #[cfg(any(debug_assertions, test))]
        assert!($cond, "ensures violated: {}", stringify!($cond));
    }};
    ($cond:expr, $($arg:tt)+) => {{
        #[cfg(any(debug_assertions, test))]
        assert!($cond, "ensures violated: {}", format_args!($($arg)+));
    }};
}

/// Checks a loop or state invariant in debug and test builds; compiles out in release.
#[macro_export]
macro_rules! debug_invariant {
    ($cond:expr $(,)?) => {{
        #[cfg(any(debug_assertions, test))]
        assert!($cond, "invariant violated: {}", stringify!($cond));
    }};
    ($cond:expr, $($arg:tt)+) => {{
        #[cfg(any(debug_assertions, test))]
        assert!($cond, "invariant violated: {}", format_args!($($arg)+));
    }};
}

/// Asserts every float sample in a slice is finite (`!is_nan() && !is_infinite()`).
#[macro_export]
macro_rules! assert_all_finite {
    ($slice:expr) => {{
        for (idx, val) in ($slice).iter().enumerate() {
            assert!(val.is_finite(), "non-finite float at index {idx}: {val:?}");
        }
    }};
}

/// Compile-time assertion that `size_of::<T>() == bytes`.
#[macro_export]
macro_rules! assert_size_eq {
    ($ty:ty, $bytes:expr) => {
        const _: () = assert!(::core::mem::size_of::<$ty>() == $bytes);
    };
}

/// Compile-time assertion that `size_of::<T>() <= max_bytes`.
#[macro_export]
macro_rules! assert_size_le {
    ($ty:ty, $max_bytes:expr) => {
        const _: () = assert!(::core::mem::size_of::<$ty>() <= $max_bytes);
    };
}

/// Compile-time assertion that `T: Send + Sync`.
#[macro_export]
macro_rules! assert_send_sync {
    ($ty:ty) => {
        const _: () = {
            const fn _assert_send_sync<T: Send + Sync>() {}
            _assert_send_sync::<$ty>();
        };
    };
}

/// A validated finite `f32` (`!NaN && !Inf`) for external, parsed, or audio boundaries.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct FiniteF32(f32);

impl FiniteF32 {
    /// Returns `Some(FiniteF32)` if `v.is_finite()`, otherwise `None`.
    #[inline]
    pub fn new(v: f32) -> Option<Self> {
        v.is_finite().then_some(Self(v))
    }

    /// Returns the underlying finite `f32`.
    #[inline]
    pub const fn get(self) -> f32 {
        self.0
    }

    /// Returns `v` if finite, else `fallback` (or `0.0` if `fallback` is also non-finite).
    #[inline]
    pub fn finite_or(v: f32, fallback: f32) -> f32 {
        if v.is_finite() {
            v
        } else if fallback.is_finite() {
            fallback
        } else {
            0.0
        }
    }

    /// Sanitizes `v` with `fallback` and clamps it into `lo..=hi` (safe even when `v` is `NaN`).
    #[inline]
    pub fn clamped(v: f32, lo: f32, hi: f32, fallback: f32) -> f32 {
        debug_requires!(lo.is_finite() && hi.is_finite() && lo <= hi);
        let out = Self::finite_or(v, fallback).clamp(lo, hi);
        debug_ensures!(out.is_finite() && out >= lo && out <= hi);
        out
    }
}

impl TryFrom<f32> for FiniteF32 {
    type Error = &'static str;

    #[inline]
    fn try_from(v: f32) -> Result<Self, Self::Error> {
        Self::new(v).ok_or("non-finite f32 rejected at boundary")
    }
}

/// A validated finite `f64` (`!NaN && !Inf`) for timeline and parsed boundaries.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct FiniteF64(f64);

impl FiniteF64 {
    /// Returns `Some(FiniteF64)` if `v.is_finite()`, otherwise `None`.
    #[inline]
    pub fn new(v: f64) -> Option<Self> {
        v.is_finite().then_some(Self(v))
    }

    /// Returns the underlying finite `f64`.
    #[inline]
    pub const fn get(self) -> f64 {
        self.0
    }

    /// Returns `v` if finite, else `fallback` (or `0.0` if `fallback` is also non-finite).
    #[inline]
    pub fn finite_or(v: f64, fallback: f64) -> f64 {
        if v.is_finite() {
            v
        } else if fallback.is_finite() {
            fallback
        } else {
            0.0
        }
    }

    /// Sanitizes `v` with `fallback` and clamps it into `lo..=hi` (safe even when `v` is `NaN`).
    #[inline]
    pub fn clamped(v: f64, lo: f64, hi: f64, fallback: f64) -> f64 {
        debug_requires!(lo.is_finite() && hi.is_finite() && lo <= hi);
        let out = Self::finite_or(v, fallback).clamp(lo, hi);
        debug_ensures!(out.is_finite() && out >= lo && out <= hi);
        out
    }
}

impl TryFrom<f64> for FiniteF64 {
    type Error = &'static str;

    #[inline]
    fn try_from(v: f64) -> Result<Self, Self::Error> {
        Self::new(v).ok_or("non-finite f64 rejected at boundary")
    }
}

/// A validated normalized `f32` strictly in `0.0..=1.0`.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct UnitF32(f32);

impl UnitF32 {
    /// Returns `Some(UnitF32)` when `v` is finite and within `0.0..=1.0`.
    #[inline]
    pub fn new(v: f32) -> Option<Self> {
        (v.is_finite() && (0.0..=1.0).contains(&v)).then_some(Self(v))
    }

    /// Returns the underlying `0.0..=1.0` value.
    #[inline]
    pub const fn get(self) -> f32 {
        self.0
    }

    /// Clamps any `f32` (including `NaN`/`Inf`) into `0.0..=1.0`, mapping `NaN` to `0.0`.
    #[inline]
    pub fn clamped(v: f32) -> Self {
        let out = if v.is_nan() { 0.0 } else { v.clamp(0.0, 1.0) };
        debug_ensures!(out.is_finite() && (0.0..=1.0).contains(&out));
        Self(out)
    }
}

impl TryFrom<f32> for UnitF32 {
    type Error = &'static str;

    #[inline]
    fn try_from(v: f32) -> Result<Self, Self::Error> {
        Self::new(v).ok_or("f32 outside 0.0..=1.0 rejected at boundary")
    }
}

assert_size_eq!(FiniteF32, 4);
assert_size_eq!(FiniteF64, 8);
assert_size_eq!(UnitF32, 4);
assert_send_sync!(FiniteF32);
assert_send_sync!(FiniteF64);
assert_send_sync!(UnitF32);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boundary_types_reject_nan_and_inf() {
        assert!(FiniteF32::try_from(f32::NAN).is_err());
        assert!(FiniteF32::try_from(f32::INFINITY).is_err());
        assert!(FiniteF32::try_from(f32::NEG_INFINITY).is_err());
        assert_eq!(FiniteF32::try_from(2.5).map(FiniteF32::get), Ok(2.5));

        assert!(FiniteF64::try_from(f64::NAN).is_err());
        assert!(FiniteF64::try_from(f64::INFINITY).is_err());
        assert_eq!(FiniteF64::try_from(-1.25).map(FiniteF64::get), Ok(-1.25));

        assert!(UnitF32::try_from(f32::NAN).is_err());
        assert!(UnitF32::try_from(-0.01).is_err());
        assert!(UnitF32::try_from(1.01).is_err());
        assert_eq!(UnitF32::try_from(0.5).map(UnitF32::get), Ok(0.5));
        assert_eq!(UnitF32::clamped(f32::NAN).get().to_bits(), 0.0_f32.to_bits());
        assert_eq!(UnitF32::clamped(f32::INFINITY).get().to_bits(), 1.0_f32.to_bits());
        assert_eq!(FiniteF32::clamped(f32::NAN, 0.0, 4.0, 1.0).to_bits(), 1.0_f32.to_bits());
        assert_eq!(FiniteF64::clamped(f64::NAN, 0.0, 4.0, 1.0).to_bits(), 1.0_f64.to_bits());
    }

    #[test]
    fn contract_macros_bite_when_violated() {
        assert!(std::panic::catch_unwind(|| debug_requires!(false, "bad pre")).is_err());
        assert!(std::panic::catch_unwind(|| debug_ensures!(false, "bad post")).is_err());
        assert!(std::panic::catch_unwind(|| debug_invariant!(false, "bad inv")).is_err());
        assert!(std::panic::catch_unwind(|| assert_all_finite!(&[0.0_f32, f32::NAN])).is_err());
        assert_all_finite!(&[0.0_f32, 1.0, -2.5]);
    }
}
