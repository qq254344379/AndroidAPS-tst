//! Rounding helpers, ported from `DetermineBasalSMB` and `Constants`.
//!
//! Two different tie-breaking rules live side by side in the Kotlin source and the difference is
//! load bearing, so both are reproduced here rather than being normalised into one:
//!
//! * [`round`] / [`round_to_int`] use `roundToLong()` / `roundToInt()`, whose **ties go towards
//!   positive infinity** (`floor(x + 0.5)`), matching `java.lang.Math.round`.
//! * [`is_above_normal_target`] / [`is_below_normal_target`] use `kotlin.math.round()`, which is
//!   `rint`, i.e. **ties to even**.

/// `kotlin.math.roundToLong`: ties towards positive infinity, saturating on overflow.
///
/// Mirrors `Math.round` exactly, including the asymmetric handling of negative halves
/// (`-2.5 -> -2`).
#[inline]
pub fn round_to_long(value: f64) -> i64 {
    if value.is_nan() {
        return 0;
    }
    // `as i64` saturates in Rust, which matches the Kotlin behaviour of returning
    // Long.MIN_VALUE / Long.MAX_VALUE for infinite inputs.
    (value + 0.5).floor() as i64
}

/// `kotlin.math.roundToInt`: ties towards positive infinity; NaN becomes 0.
///
/// This is the overload Kotlin resolves for `DetermineBasalSMB.round(value, label: String)`, which
/// is the one used for `zeroTempMinutes()` and every `round(x, "someLabel")` call site.
#[inline]
pub fn round_to_int(value: f64) -> i32 {
    if value.is_nan() {
        return 0;
    }
    (value + 0.5).floor() as i32
}

/// `DetermineBasalSMB.round(value, digits)`.
///
/// Non-finite values are passed through untouched. The Kotlin comment spells out why this matters:
/// `Math.round` saturates at `Long.MAX_VALUE`, so without the early return an infinity would come
/// back as an ordinary-looking ~9.2e18 and every downstream `isFinite()` guard would be blind to
/// it. Preserving that guard is the whole point of this function, so the early return is not
/// removable.
#[inline]
pub fn round(value: f64, digits: i32) -> f64 {
    if !value.is_finite() {
        return value;
    }
    let scale = 10f64.powi(digits);
    round_to_long(value * scale) as f64 / scale
}

/// `DetermineBasalSMB.round_basal()`.
///
/// Upstream AAPS deliberately stopped rounding basals to pump steps here (the pump layer rounds),
/// so this is the identity function. It is kept as a named function so the call sites read the same
/// as the Kotlin and so the behaviour change is a one-line edit if that ever moves back.
#[inline]
pub fn round_basal(value: f64) -> f64 {
    value
}

/// `Constants.isAboveNormalTarget()`: `round(targetMgdl) > NORMAL_TARGET_MGDL`, ties to even.
#[inline]
pub fn is_above_normal_target(target_mgdl: f64) -> bool {
    target_mgdl.round_ties_even() > crate::NORMAL_TARGET_MGDL
}

/// `Constants.isBelowNormalTarget()`: `round(targetMgdl) < NORMAL_TARGET_MGDL`, ties to even.
#[inline]
pub fn is_below_normal_target(target_mgdl: f64) -> bool {
    target_mgdl.round_ties_even() < crate::NORMAL_TARGET_MGDL
}

/// Kotlin's `min(a, b)` returns NaN if either argument is NaN; Rust's `f64::min` does the opposite
/// and silently drops the NaN. The algorithms rely on the Kotlin behaviour (`getMaxSafeBasal`
/// propagates a broken profile instead of hiding it), so this wrapper restores it.
#[inline]
pub fn kmin(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a < b {
        a
    } else {
        b
    }
}

/// Kotlin's `max(a, b)`, NaN-propagating counterpart of [`kmin`].
#[inline]
pub fn kmax(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a > b {
        a
    } else {
        b
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_matches_kotlin_half_up() {
        assert_eq!(round(1.2345, 2), 1.23);
        assert_eq!(round(-1.2345, 2), -1.23);
        assert_eq!(round(2.5, 0), 3.0);
        assert_eq!(round(-2.5, 0), -2.0);
        assert_eq!(round(0.0, 3), 0.0);
    }

    #[test]
    fn round_passes_non_finite_through() {
        assert!(round(f64::NAN, 2).is_nan());
        assert_eq!(round(f64::INFINITY, 2), f64::INFINITY);
        assert_eq!(round(f64::NEG_INFINITY, 2), f64::NEG_INFINITY);
    }

    #[test]
    fn round_to_int_saturates_and_zeroes_nan() {
        assert_eq!(round_to_int(30.0), 30);
        assert_eq!(round_to_int(2.5), 3);
        assert_eq!(round_to_int(-2.5), -2);
        assert_eq!(round_to_int(f64::NAN), 0);
    }

    #[test]
    fn target_comparison_uses_ties_to_even() {
        // 99.5 rounds to 100 (even) so it counts as above; 98.5 rounds to 98 so it is not above.
        assert!(!is_above_normal_target(98.5));
        assert!(is_above_normal_target(99.5));
        assert!(is_below_normal_target(98.5));
        assert!(!is_below_normal_target(99.0));
        assert!(!is_above_normal_target(99.0));
    }

    #[test]
    fn kmin_propagates_nan() {
        assert!(kmin(f64::NAN, 1.0).is_nan());
        assert!(kmin(1.0, f64::NAN).is_nan());
        assert_eq!(kmin(1.0, 2.0), 1.0);
    }
}
