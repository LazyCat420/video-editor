//! Pure, deterministic timeline primitives (`TimeCode`, `VolumeEnvelope`) and
//! boundary verification contracts (`verify`) for `video-editor`.
#![deny(clippy::disallowed_types)]

pub mod envelope;
pub mod time;
pub mod verify;

pub use envelope::{CurveType, VolumeEnvelope, VolumeNode};
pub use time::TimeCode;
pub use verify::{FiniteF32, FiniteF64, UnitF32};
