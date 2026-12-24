//! Android-facing adapter around the pure `oref-core` helpers.
//!
//! Scope is deliberately narrow: only the pieces of `DetermineBasalSMB` that are deterministic and
//! safety relevant are exposed here.
//!
//! * `clampRate`         -> the clamping part of `setTempBasal()` plus `getMaxSafeBasal()`
//! * `tempCode`          -> the branch selection of `setTempBasal()`
//! * `enableSmbFlag`     -> `enable_smb()`
//! * `zeroTempMinutes`   -> `zeroTempMinutes()`
//! * `expectedDelta`     -> `calculate_expected_delta()`
//!
//! Everything heuristic inside `determine_basal()` (eventualBG, ISF shaping, dynamic ISF, SMB
//! sizing, A52 risk, reason text) stays in Kotlin. Rewriting that in Rust would change loop
//! behaviour without a measurable win, so it is out of scope on purpose.
//!
//! The exported entry points take and return scalars only. That keeps the JNI edge free of object
//! marshalling, free of the `jni` crate, and free of `unsafe` code.

#![deny(unsafe_code)]
#![allow(non_snake_case)]
#![allow(clippy::too_many_arguments)]

pub mod jni;

use oref_core::{clamp_temp_rate, enable_smb, MealData, ProfileParams, TempAction, TempRequest};
use oref_core::{CurrentTemp, SmbDecision};

/// Bumped whenever the exported signatures or their meaning change. The Kotlin side refuses to
/// use a library whose version it does not know.
pub const ABI_VERSION: i32 = 1;

/// `TempAction` as a stable integer for JNI.
pub const TEMP_NO_TEMP_REQUIRED: i32 = 0;
pub const TEMP_CANCEL_TEMP: i32 = 1;
pub const TEMP_DO_NOTHING: i32 = 2;
pub const TEMP_NEUTRAL_TEMP: i32 = 3;
pub const TEMP_SET_TEMP: i32 = 4;

fn profile(
    max_basal: f64,
    max_daily_basal: f64,
    max_daily_safety_multiplier: f64,
    current_basal_safety_multiplier: f64,
    current_basal: f64,
) -> ProfileParams {
    ProfileParams {
        max_basal,
        max_daily_basal,
        max_daily_safety_multiplier,
        current_basal_safety_multiplier,
        current_basal,
        ..ProfileParams::NEUTRAL
    }
}

/// Rate that may actually be requested: non-finite input falls back to the profile basal, negative
/// clamps to 0, anything above `getMaxSafeBasal()` clamps down. Same order as `setTempBasal()`.
pub fn clamp_rate(
    requested_rate: f64,
    max_basal: f64,
    max_daily_basal: f64,
    max_daily_safety_multiplier: f64,
    current_basal_safety_multiplier: f64,
    current_basal: f64,
) -> f64 {
    let p = profile(
        max_basal,
        max_daily_basal,
        max_daily_safety_multiplier,
        current_basal_safety_multiplier,
        current_basal,
    );
    clamp_temp_rate(requested_rate, &p).rate
}

/// Which `setTempBasal()` branch applies, as [TEMP_NO_TEMP_REQUIRED] .. [TEMP_SET_TEMP].
pub fn temp_code(
    requested_rate: f64,
    duration: i32,
    max_basal: f64,
    max_daily_basal: f64,
    max_daily_safety_multiplier: f64,
    current_basal_safety_multiplier: f64,
    current_basal: f64,
    skip_neutral_temps: bool,
    current_temp_rate: f64,
    current_temp_duration: i32,
) -> i32 {
    let p = ProfileParams {
        skip_neutral_temps,
        ..profile(
            max_basal,
            max_daily_basal,
            max_daily_safety_multiplier,
            current_basal_safety_multiplier,
            current_basal,
        )
    };
    let current_temp = CurrentTemp {
        duration: current_temp_duration,
        rate: current_temp_rate,
        ..CurrentTemp::NONE
    };
    match oref_core::temp_decision(TempRequest { rate: requested_rate, duration }, &p, current_temp) {
        TempAction::NoTempRequired => TEMP_NO_TEMP_REQUIRED,
        TempAction::CancelTemp => TEMP_CANCEL_TEMP,
        TempAction::DoNothing => TEMP_DO_NOTHING,
        TempAction::NeutralTemp { .. } => TEMP_NEUTRAL_TEMP,
        TempAction::Temp { .. } => TEMP_SET_TEMP,
    }
}

/// `enable_smb()`, true when SMB/UAM is allowed for this run.
pub fn enable_smb_flag(
    micro_bolus_allowed: bool,
    allow_smb_with_high_temptarget: bool,
    temptarget_set: bool,
    target_bg: f64,
    enable_smb_always: bool,
    enable_smb_with_cob: bool,
    meal_cob: f64,
    enable_smb_after_carbs: bool,
    carbs: f64,
    enable_smb_with_temptarget: bool,
) -> bool {
    let p = ProfileParams {
        allow_smb_with_high_temptarget,
        temptarget_set,
        enable_smb_always,
        enable_smb_with_cob,
        enable_smb_after_carbs,
        enable_smb_with_temptarget,
        ..ProfileParams::NEUTRAL
    };
    let meal = MealData { carbs, meal_cob };
    let decision: SmbDecision = enable_smb(&p, micro_bolus_allowed, &meal, target_bg);
    decision.enabled()
}

pub fn zero_temp_minutes(worst_case_insulin_req: f64, current_basal: f64) -> i32 {
    oref_core::zero_temp_minutes(worst_case_insulin_req, current_basal)
}

pub fn expected_delta(target_bg: f64, eventual_bg: f64, bgi: f64) -> f64 {
    oref_core::calculate_expected_delta(target_bg, eventual_bg, bgi)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAX_BASAL: f64 = 3.0;
    const MAX_DAILY_BASAL: f64 = 1.0;
    const MAX_DAILY_MULT: f64 = 3.0;
    const CURRENT_MULT: f64 = 4.0;
    const CURRENT_BASAL: f64 = 0.5;

    fn clamped(requested: f64) -> f64 {
        clamp_rate(requested, MAX_BASAL, MAX_DAILY_BASAL, MAX_DAILY_MULT, CURRENT_MULT, CURRENT_BASAL)
    }

    #[test]
    fn abi_version_is_pinned() {
        // The Kotlin side compares against this value; bump both together.
        assert_eq!(ABI_VERSION, 1);
    }

    #[test]
    fn clamp_bounds_the_rate() {
        assert_eq!(clamped(10.0), 2.0); // min(3.0, 3*1.0, 4*0.5) == 2.0
        assert_eq!(clamped(-1.0), 0.0);
        assert_eq!(clamped(0.25), 0.25);
    }

    #[test]
    fn clamp_replaces_a_broken_rate_with_profile_basal() {
        assert_eq!(clamped(f64::NAN), CURRENT_BASAL);
        assert_eq!(clamped(f64::INFINITY), CURRENT_BASAL);
        assert_eq!(clamped(f64::NEG_INFINITY), CURRENT_BASAL);
    }

    #[test]
    fn temp_code_follows_set_temp_basal_branches() {
        let code = |rate: f64, skip: bool, ct_rate: f64, ct_dur: i32| {
            temp_code(rate, 30, MAX_BASAL, MAX_DAILY_BASAL, MAX_DAILY_MULT, CURRENT_MULT, CURRENT_BASAL, skip, ct_rate, ct_dur)
        };
        // A running temp close in rate and nearly expired is kept as it is.
        assert_eq!(code(1.0, true, 1.0, 25), TEMP_NO_TEMP_REQUIRED);
        // Suggested rate equals profile basal.
        assert_eq!(code(CURRENT_BASAL, true, 0.0, 0), TEMP_DO_NOTHING);
        assert_eq!(code(CURRENT_BASAL, true, 0.0, 30), TEMP_CANCEL_TEMP);
        assert_eq!(code(CURRENT_BASAL, false, 0.0, 0), TEMP_NEUTRAL_TEMP);
        // Anything else sets a temp.
        assert_eq!(code(1.0, true, 0.0, 0), TEMP_SET_TEMP);
    }

    #[test]
    fn smb_is_refused_without_permission() {
        assert!(!enable_smb_flag(false, false, false, 100.0, true, false, 0.0, false, 0.0, false));
    }

    #[test]
    fn high_temptarget_beats_enable_smb_always() {
        // allowSMB_with_high_temptarget = false, temptargetSet = true, target above 99
        assert!(!enable_smb_flag(true, false, true, 120.0, true, false, 0.0, false, 0.0, false));
    }

    #[test]
    fn smb_follows_the_profile_switches() {
        assert!(enable_smb_flag(true, false, false, 100.0, true, false, 0.0, false, 0.0, false));
        assert!(enable_smb_flag(true, false, false, 100.0, false, true, 20.0, false, 0.0, false));
        assert!(!enable_smb_flag(true, false, false, 100.0, false, false, 0.0, false, 0.0, false));
    }

    #[test]
    fn zero_temp_minutes_uses_sixty_over_basal() {
        assert_eq!(zero_temp_minutes(0.5, 1.0), 30);
        assert_eq!(zero_temp_minutes(0.5, 0.0), 0); // no basal to make up, no zero temp
    }

    #[test]
    fn expected_delta_matches_the_kotlin_helper() {
        // target 100, eventual 160, bgi 0: (target - eventual) / 24 = -60 / 24 = -2.5
        assert_eq!(expected_delta(100.0, 160.0, 0.0), -2.5);
        // a flat curve keeps bgi, and round(_, 1) is HALF_UP like the Kotlin helper
        assert_eq!(expected_delta(100.0, 100.0, 1.25), 1.3);
    }
}
