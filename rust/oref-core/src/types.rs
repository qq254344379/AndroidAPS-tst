//! Field subsets of the Kotlin types the ported functions consume.
//!
//! These are deliberately **projections, not full mirrors**. Every field below is one the ported
//! code actually reads, named exactly as in the Kotlin so a differential test can be written by
//! field name. A full serialised mirror of `OapsProfile` (45 fields) belongs in stage 2, together
//! with the JSON harness that needs it — inventing it now would be a structure nobody reads.

/// The `OapsProfile` fields read by the ported helpers.
///
/// Units follow the Kotlin: mg/dL for glucose values, U/hr for basals, hours for `dia`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProfileParams {
    pub min_bg: f64,
    pub max_bg: f64,
    pub target_bg: f64,
    pub current_basal: f64,
    pub max_basal: f64,
    pub max_daily_basal: f64,
    pub max_daily_safety_multiplier: f64,
    pub current_basal_safety_multiplier: f64,
    pub skip_neutral_temps: bool,
    /// `lgsThreshold`, only meaningful when `lgs_threshold_enabled` is set.
    pub lgs_threshold: f64,
    pub lgs_threshold_enabled: bool,
    pub temptarget_set: bool,
    pub allow_smb_with_high_temptarget: bool,
    pub enable_smb_always: bool,
    pub enable_smb_with_cob: bool,
    pub enable_smb_after_carbs: bool,
    pub enable_smb_with_temptarget: bool,
}

impl ProfileParams {
    /// A neutral, all-features-off profile. Only useful as a base for struct update syntax in
    /// tests; every field a test depends on should be set explicitly.
    pub const NEUTRAL: ProfileParams = ProfileParams {
        min_bg: 90.0,
        max_bg: 140.0,
        target_bg: 100.0,
        current_basal: 1.0,
        max_basal: 3.0,
        max_daily_basal: 1.0,
        max_daily_safety_multiplier: 3.0,
        current_basal_safety_multiplier: 4.0,
        skip_neutral_temps: true,
        lgs_threshold: 65.0,
        lgs_threshold_enabled: false,
        temptarget_set: false,
        allow_smb_with_high_temptarget: false,
        enable_smb_always: false,
        enable_smb_with_cob: false,
        enable_smb_after_carbs: false,
        enable_smb_with_temptarget: false,
    };
}

/// `GlucoseStatus` / `GlucoseStatusSMB`, as produced by [`crate::deltas`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlucoseStatus {
    pub glucose: f64,
    pub noise: f64,
    pub delta: f64,
    pub short_avg_delta: f64,
    pub long_avg_delta: f64,
    /// Epoch milliseconds.
    pub date: i64,
}

/// `CurrentTemp`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CurrentTemp {
    /// Minutes the running temp still has to go; 0 when no temp is active.
    pub duration: i32,
    pub rate: f64,
    pub minutes_running: i32,
}

impl CurrentTemp {
    pub const NONE: CurrentTemp = CurrentTemp { duration: 0, rate: 0.0, minutes_running: 0 };
}

/// The `MealData` fields `enable_smb()` reads.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct MealData {
    pub carbs: f64,
    pub meal_cob: f64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neutral_profile_is_internally_consistent() {
        // getMaxSafeBasal must not clamp the neutral profile below its own basal.
        assert!(ProfileParams::NEUTRAL.max_daily_safety_multiplier * ProfileParams::NEUTRAL.max_daily_basal >= ProfileParams::NEUTRAL.current_basal);
        assert!(ProfileParams::NEUTRAL.current_basal_safety_multiplier * ProfileParams::NEUTRAL.current_basal >= ProfileParams::NEUTRAL.current_basal);
        assert_eq!(CurrentTemp::NONE.duration, 0);
        assert_eq!(MealData::default().meal_cob, 0.0);
    }
}
