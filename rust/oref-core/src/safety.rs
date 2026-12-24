//! Port of the pure decision helpers in `DetermineBasalSMB`: `zeroTempMinutes()`,
//! `getMaxSafeBasal()`, `calculate_expected_delta()` and the rate-clamping part of `setTempBasal()`.
//!
//! `setTempBasal()` in Kotlin also appends human-readable text to `rT.reason`; that side effect is
//! the caller's job here. What this module owns is the **decision**, which is the part that can
//! actually hurt a patient if it is wrong.

use crate::rounding::{kmin, round, round_basal, round_to_int};
use crate::types::{CurrentTemp, ProfileParams};

/// `DetermineBasalSMB.zeroTempMinutes()`.
///
/// A profile may legitimately have `current_basal == 0` for some hours. The Kotlin had to special
/// case it because dividing by zero returned Infinity and triggered a false "non-finite" report;
/// the result was 0 before, so 0 is kept. That guard is behavioural, not cosmetic.
///
/// Note the overload: the Kotlin calls `round(value, label)`, which resolves to `roundToInt()`, so
/// the result is an `i32` and ties go towards positive infinity — not the `roundFixed` variant.
pub fn zero_temp_minutes(worst_case_insulin_req: f64, current_basal: f64) -> i32 {
    if current_basal <= 0.0 {
        return 0;
    }
    round_to_int(60.0 * worst_case_insulin_req / current_basal)
}

/// `DetermineBasalSMB.getMaxSafeBasal()`.
///
/// Kotlin's `min()` propagates NaN, so a profile containing NaN yields NaN here rather than a
/// silently clamped value; see [`kmin`].
pub fn max_safe_basal(profile: &ProfileParams) -> f64 {
    kmin(
        profile.max_basal,
        kmin(
            profile.max_daily_safety_multiplier * profile.max_daily_basal,
            profile.current_basal_safety_multiplier * profile.current_basal,
        ),
    )
}

/// `DetermineBasalSMB.calculate_expected_delta()`.
///
/// We expect BG to rise or fall at the rate of BGI, adjusted by the rate at which BG would need to
/// rise or fall to get eventualBG to target over 2 hours.
pub fn calculate_expected_delta(target_bg: f64, eventual_bg: f64, bgi: f64) -> f64 {
    // (hours * mins_per_hour) / 5 = how many 5 minute periods in 2h = 24
    const FIVE_MIN_BLOCKS: f64 = (2.0 * 60.0) / 5.0;
    let target_delta = target_bg - eventual_bg;
    round(bgi + (target_delta / FIVE_MIN_BLOCKS), 1)
}

/// Result of clamping a requested temp basal rate.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClampedRate {
    /// The rate that may actually be requested, after clamping and `round_basal()`.
    pub rate: f64,
    /// True when the requested rate was non-finite and the profile basal was substituted.
    pub substituted_profile_basal: bool,
}

/// The clamping half of `DetermineBasalSMB.setTempBasal()`.
///
/// A non-finite rate passes both clamps untouched in the naive implementation, because every
/// comparison with NaN is false, and then lands in `rT.rate`, which becomes a real pump command.
/// The Kotlin therefore substitutes the profile basal — the branch below then turns that into a
/// neutral temp or cancels the running temp. Zero would be worse: it actively withholds basal for
/// 30 minutes. That is reproduced exactly, including the substitution flag so the caller can log
/// the same token the `reportNonFiniteRtFields` tripwire scans for.
pub fn clamp_temp_rate(requested_rate: f64, profile: &ProfileParams) -> ClampedRate {
    let max_safe = max_safe_basal(profile);
    let mut rate = requested_rate;
    let mut substituted = false;
    if !rate.is_finite() {
        rate = profile.current_basal;
        substituted = true;
    }
    if rate < 0.0 {
        rate = 0.0;
    } else if rate > max_safe {
        rate = max_safe;
    }
    ClampedRate { rate: round_basal(rate), substituted_profile_basal: substituted }
}

/// The temp basal request shape, matching the arguments of `setTempBasal(rate, duration, ...)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TempRequest {
    pub rate: f64,
    /// Target duration in minutes, normally 30.
    pub duration: i32,
}

/// What `setTempBasal()` decides, with the reason strings stripped out.
///
/// The variants are deliberately 1:1 with the Kotlin's return paths so a differential test can
/// compare variant-for-variant instead of comparing rate doubles and hoping.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TempAction {
    /// The running temp is close enough in rate and long enough in duration: leave `rT` untouched.
    NoTempRequired,
    /// Suggested rate equals the profile basal, `skip_neutral_temps` is set and a temp is running.
    CancelTemp,
    /// Suggested rate equals the profile basal, `skip_neutral_temps` is set and nothing is running.
    DoNothing,
    /// Suggested rate equals the profile basal and `skip_neutral_temps` is off: set a neutral temp.
    NeutralTemp { rate: f64, duration: i32 },
    /// Set this temp.
    Temp { rate: f64, duration: i32 },
}

/// `DetermineBasalSMB.setTempBasal()`, decision only.
pub fn temp_decision(request: TempRequest, profile: &ProfileParams, current_temp: CurrentTemp) -> TempAction {
    let clamped = clamp_temp_rate(request.rate, profile);
    let suggested_rate = clamped.rate;
    let duration = request.duration;

    // Keep the running temp when it is within ±20 % of what we would request and nearly expired.
    if current_temp.duration > (duration - 10)
        && current_temp.duration <= 120
        && suggested_rate <= current_temp.rate * 1.2
        && suggested_rate >= current_temp.rate * 0.8
        && duration > 0
    {
        return TempAction::NoTempRequired;
    }

    if suggested_rate == profile.current_basal {
        if profile.skip_neutral_temps {
            if current_temp.duration > 0 {
                return TempAction::CancelTemp;
            }
            return TempAction::DoNothing;
        }
        return TempAction::NeutralTemp { rate: suggested_rate, duration };
    }

    TempAction::Temp { rate: suggested_rate, duration }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile() -> ProfileParams {
        ProfileParams::NEUTRAL
    }

    #[test]
    fn zero_temp_minutes_matches_round_to_int() {
        assert_eq!(zero_temp_minutes(1.0, 2.0), 30);
        // 60 * 1.0 / 2.4 = 25.0 -> 25
        assert_eq!(zero_temp_minutes(1.0, 2.4), 25);
        // ties go up: 60 * 0.05 / 0.06 = 50.0
        assert_eq!(zero_temp_minutes(0.05, 0.06), 50);
    }

    #[test]
    fn zero_basal_yields_no_zero_temp() {
        assert_eq!(zero_temp_minutes(5.0, 0.0), 0);
        assert_eq!(zero_temp_minutes(5.0, -1.0), 0);
    }

    #[test]
    fn max_safe_basal_takes_the_smallest_limit() {
        let p = ProfileParams { max_basal: 10.0, max_daily_basal: 1.0, current_basal: 1.0, ..profile() };
        // min(10, 3*1, 4*1) = 3
        assert_eq!(max_safe_basal(&p), 3.0);

        let p = ProfileParams { max_basal: 2.0, ..p };
        assert_eq!(max_safe_basal(&p), 2.0);

        let p = ProfileParams { max_basal: 10.0, max_daily_basal: 0.5, current_basal: 0.5, ..profile() };
        // min(10, 1.5, 2.0) = 1.5
        assert_eq!(max_safe_basal(&p), 1.5);
    }

    #[test]
    fn max_safe_basal_propagates_nan_like_kotlin_min() {
        let p = ProfileParams { max_basal: f64::NAN, ..profile() };
        assert!(max_safe_basal(&p).is_nan());
    }

    #[test]
    fn expected_delta_uses_two_hour_target_correction() {
        // bgi -2.0, target 100, eventual 150 -> -2.0 + (-50/24) = -4.0833 -> -4.1
        assert_eq!(calculate_expected_delta(100.0, 150.0, -2.0), -4.1);
        // On target: only BGI remains.
        assert_eq!(calculate_expected_delta(100.0, 100.0, 1.25), 1.3);
        assert_eq!(calculate_expected_delta(100.0, 100.0, -1.25), -1.2);
    }

    #[test]
    fn requested_rate_is_clamped_to_zero_and_max_safe() {
        let p = ProfileParams { max_basal: 10.0, max_daily_basal: 1.0, current_basal: 1.0, ..profile() };
        assert_eq!(clamp_temp_rate(-1.0, &p).rate, 0.0);
        assert_eq!(clamp_temp_rate(99.0, &p).rate, 3.0);
        assert_eq!(clamp_temp_rate(2.0, &p).rate, 2.0);
    }

    #[test]
    fn non_finite_rate_falls_back_to_profile_basal() {
        let p = profile();
        let clamped = clamp_temp_rate(f64::NAN, &p);
        assert!(clamped.substituted_profile_basal);
        assert_eq!(clamped.rate, p.current_basal);

        let clamped = clamp_temp_rate(f64::INFINITY, &p);
        assert!(clamped.substituted_profile_basal);
        assert_eq!(clamped.rate, p.current_basal);
    }

    #[test]
    fn running_temp_close_to_request_is_left_alone() {
        let p = profile();
        let current = CurrentTemp { duration: 25, rate: 1.0, minutes_running: 5 };
        let action = temp_decision(TempRequest { rate: 1.05, duration: 30 }, &p, current);
        assert_eq!(action, TempAction::NoTempRequired);
    }

    #[test]
    fn running_temp_outside_tolerance_is_replaced() {
        let p = profile();
        let current = CurrentTemp { duration: 25, rate: 1.0, minutes_running: 5 };
        let action = temp_decision(TempRequest { rate: 1.5, duration: 30 }, &p, current);
        assert_eq!(action, TempAction::Temp { rate: 1.5, duration: 30 });
    }

    #[test]
    fn neutral_temp_handling_follows_skip_neutral_temps() {
        let p = ProfileParams { skip_neutral_temps: true, ..profile() };
        let running = CurrentTemp { duration: 20, rate: 1.0, minutes_running: 10 };
        // At the profile basal, far enough from the running rate to fail the "no temp required" test.
        let action = temp_decision(TempRequest { rate: p.current_basal, duration: 30 }, &p, CurrentTemp { rate: 5.0, ..running });
        assert_eq!(action, TempAction::CancelTemp);

        let action = temp_decision(TempRequest { rate: p.current_basal, duration: 30 }, &p, CurrentTemp::NONE);
        assert_eq!(action, TempAction::DoNothing);

        let p = ProfileParams { skip_neutral_temps: false, ..profile() };
        let action = temp_decision(TempRequest { rate: p.current_basal, duration: 30 }, &p, CurrentTemp::NONE);
        assert_eq!(action, TempAction::NeutralTemp { rate: p.current_basal, duration: 30 });
    }

    #[test]
    fn zero_duration_never_reports_no_temp_required() {
        let p = profile();
        let current = CurrentTemp { duration: 5, rate: 1.0, minutes_running: 25 };
        let action = temp_decision(TempRequest { rate: 1.0, duration: 0 }, &p, current);
        // duration == 0 disables the "no temp required" branch; rate equals basal -> cancel or no-op.
        assert!(matches!(action, TempAction::CancelTemp | TempAction::DoNothing));
    }
}
