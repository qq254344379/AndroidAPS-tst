//! Port of `DetermineBasalSMB.enable_smb()`.
//!
//! The Kotlin writes a human-readable line to `consoleError` on every path. The lines are the
//! contract used by the existing log-based regression checks, so each variant here carries the
//! same prefix and the caller can append the numbers.

use crate::rounding::is_above_normal_target;
use crate::types::{MealData, ProfileParams};

/// Low temp target that enables SMB. Hard-coded as `100` in the Kotlin as well — it is separate
/// from `Constants.NORMAL_TARGET_MGDL` (99) on purpose, do not merge them.
pub const LOW_TEMPTARGET_MGDL: f64 = 100.0;

/// Which branch of `enable_smb()` produced the answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmbDecision {
    /// `!microBolusAllowed`
    MicroBolusNotAllowed,
    /// A high temp target is set and `allowSMB_with_high_temptarget` is off.
    HighTempTarget,
    /// `enableSMB_always`
    Always,
    /// `enableSMB_with_COB` and COB is non-zero.
    WithCob,
    /// `enableSMB_after_carbs` and carbs are non-zero.
    AfterCarbs,
    /// `enableSMB_with_temptarget` and a low temp target is set.
    WithTempTarget,
    /// Nothing applied.
    NoCondition,
}

impl SmbDecision {
    pub fn enabled(self) -> bool {
        matches!(self, SmbDecision::Always | SmbDecision::WithCob | SmbDecision::AfterCarbs | SmbDecision::WithTempTarget)
    }

    /// The `consoleError` prefix the Kotlin emits for this branch, so log-parity assertions can be
    /// reused verbatim.
    pub fn kotlin_reason_prefix(self) -> &'static str {
        match self {
            SmbDecision::MicroBolusNotAllowed => "SMB disabled (!microBolusAllowed)",
            SmbDecision::HighTempTarget => "SMB disabled due to high temptarget of ",
            SmbDecision::Always => "SMB enabled due to enableSMB_always",
            SmbDecision::WithCob => "SMB enabled for COB of ",
            SmbDecision::AfterCarbs => "SMB enabled for 6h after carb entry",
            SmbDecision::WithTempTarget => "SMB enabled for temptarget of ",
            SmbDecision::NoCondition => "SMB disabled (no enableSMB preferences active or no condition satisfied)",
        }
    }
}

/// `DetermineBasalSMB.enable_smb()`.
///
/// Order matters: the two `false` guards run before any `true` branch, which is why a high temp
/// target wins over `enableSMB_always`.
pub fn enable_smb(profile: &ProfileParams, micro_bolus_allowed: bool, meal: &MealData, target_bg: f64) -> SmbDecision {
    if !micro_bolus_allowed {
        return SmbDecision::MicroBolusNotAllowed;
    }
    if !profile.allow_smb_with_high_temptarget && profile.temptarget_set && is_above_normal_target(target_bg) {
        return SmbDecision::HighTempTarget;
    }
    if profile.enable_smb_always {
        return SmbDecision::Always;
    }
    // Enable SMB/UAM while we have COB.
    if profile.enable_smb_with_cob && meal.meal_cob != 0.0 {
        return SmbDecision::WithCob;
    }
    // Enable SMB/UAM for a full 6 hours after any carb entry (carbWindow in lib/meal/total.js).
    if profile.enable_smb_after_carbs && meal.carbs != 0.0 {
        return SmbDecision::AfterCarbs;
    }
    if profile.enable_smb_with_temptarget && profile.temptarget_set && target_bg < LOW_TEMPTARGET_MGDL {
        return SmbDecision::WithTempTarget;
    }
    SmbDecision::NoCondition
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> ProfileParams {
        ProfileParams::NEUTRAL
    }

    #[test]
    fn micro_bolus_veto_wins_over_everything() {
        let p = ProfileParams { enable_smb_always: true, ..base() };
        assert_eq!(enable_smb(&p, false, &MealData::default(), 100.0), SmbDecision::MicroBolusNotAllowed);
    }

    #[test]
    fn high_temptarget_vetoes_enable_smb_always() {
        let p = ProfileParams { enable_smb_always: true, temptarget_set: true, ..base() };
        assert_eq!(enable_smb(&p, true, &MealData::default(), 150.0), SmbDecision::HighTempTarget);

        // Unless the profile explicitly allows it.
        let p = ProfileParams { allow_smb_with_high_temptarget: true, ..p };
        assert_eq!(enable_smb(&p, true, &MealData::default(), 150.0), SmbDecision::Always);
    }

    #[test]
    fn temp_target_boundary_is_normal_target_not_one_hundred() {
        let p = ProfileParams { temptarget_set: true, enable_smb_with_temptarget: true, ..base() };
        // 99.4 rounds to 99 -> not above normal target, so the veto does not fire …
        assert_ne!(enable_smb(&p, true, &MealData::default(), 99.4), SmbDecision::HighTempTarget);
        // 100 is above the normal target (99), so the high-temp-target veto fires before the
        // low-temp-target branch can look at it.
        assert_eq!(enable_smb(&p, true, &MealData::default(), 100.0), SmbDecision::HighTempTarget);
        assert_eq!(enable_smb(&p, true, &MealData::default(), 99.0), SmbDecision::WithTempTarget);
    }

    #[test]
    fn cob_and_carb_branches_require_non_zero() {
        let p = ProfileParams { enable_smb_with_cob: true, enable_smb_after_carbs: true, ..base() };
        assert_eq!(enable_smb(&p, true, &MealData { carbs: 0.0, meal_cob: 0.0 }, 100.0), SmbDecision::NoCondition);
        assert_eq!(enable_smb(&p, true, &MealData { carbs: 0.0, meal_cob: 12.0 }, 100.0), SmbDecision::WithCob);
        assert_eq!(enable_smb(&p, true, &MealData { carbs: 20.0, meal_cob: 0.0 }, 100.0), SmbDecision::AfterCarbs);
    }

    #[test]
    fn cob_takes_precedence_over_carbs() {
        let p = ProfileParams { enable_smb_with_cob: true, enable_smb_after_carbs: true, ..base() };
        assert_eq!(enable_smb(&p, true, &MealData { carbs: 20.0, meal_cob: 12.0 }, 100.0), SmbDecision::WithCob);
    }
}
