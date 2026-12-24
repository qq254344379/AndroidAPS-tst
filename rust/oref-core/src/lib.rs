//! oref-core — side-effect free numeric core shared by the openAPS algorithms.
//!
//! This crate is a **line-by-line port of the pure functions** used by the Kotlin
//! implementations in `plugins/aps` and `core/objects`. It contains no I/O, no clock, no
//! logging and no allocation on the hot path, so every function is a total function of its
//! arguments and can be differentially tested against the Kotlin original.
//!
//! Scope (v0.1.0) — only what is provably behaviour-equivalent to the Kotlin source:
//!
//! | module | Kotlin origin |
//! |---|---|
//! | [`rounding`] | `DetermineBasalSMB.round()` / `round(label)` / `round_basal()` |
//! | [`deltas`] | `plugins/aps/openAPS/DeltaCalculator.calculateDeltas()` |
//! | [`safety`] | `DetermineBasalSMB.zeroTempMinutes()` / `getMaxSafeBasal()` / `setTempBasal()` / `calculate_expected_delta()` / LGS threshold |
//! | [`smb`] | `DetermineBasalSMB.enable_smb()` |
//! | [`types`] | field subset of `OapsProfile`, `GlucoseStatus`, `CurrentTemp`, `MealData`, `IobTotal` |
//!
//! Explicitly **not** in scope yet: `determine_basal()` itself (1275 lines of safety-critical
//! branching), the ISF/AutoISF/DynISF extensions and the IOB curve. See `rust/README.md` for why
//! and for the staged plan. Do not build a dosing path on this crate before stage 2 parity tests
//! exist.
//!
//! License: AGPL-3.0-or-later, same as the surrounding AAPS source that this code is derived from.

#![forbid(unsafe_code)]
// Deliberate double equality: the Kotlin compares doubles for equality in places that decide a
// dose (`suggestedRate == profile.current_basal`), so the port must do the same.
#![allow(clippy::float_cmp)]

pub mod deltas;
pub mod rounding;
pub mod safety;
pub mod smb;
pub mod types;

pub use deltas::{average, calculate_deltas, DeltaResult, GlucosePoint};
pub use rounding::{
    is_above_normal_target, is_below_normal_target, kmax, kmin, round, round_basal, round_to_int,
};
pub use safety::{
    calculate_expected_delta, clamp_temp_rate, max_safe_basal, temp_decision, zero_temp_minutes, ClampedRate,
    TempAction, TempRequest,
};
pub use smb::{enable_smb, SmbDecision, LOW_TEMPTARGET_MGDL};
pub use types::{CurrentTemp, GlucoseStatus, MealData, ProfileParams};

/// `Constants.NORMAL_TARGET_MGDL` in `core/data/.../configuration/Constants.kt`.
///
/// 99 mg/dL, not 100: the Kotlin comment explains that 5.5 mmol/L is 99.1 mg/dL and 99 keeps
/// mg/dL and mmol/L profiles behaving identically.
pub const NORMAL_TARGET_MGDL: f64 = 99.0;
