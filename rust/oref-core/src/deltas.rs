//! Port of `plugins/aps/src/commonMain/kotlin/app/aaps/plugins/aps/openAPS/DeltaCalculator.kt`.
//!
//! Pure by construction: the only external dependency the Kotlin class has is a logger, which is
//! dropped here because nothing it writes is consumed by any caller.
//!
//! The bucketing windows are part of the contract, so they are reproduced with the same names and
//! the same `in a..b` (inclusive on both ends) semantics as Kotlin:

use crate::rounding::round;

/// `minBgValue`: readings at or below this are CGM error codes / non-data and are skipped.
pub const MIN_BG_VALUE: f64 = 39.0;
/// `minLastDeltaMinutes` / `maxLastDeltaMinutes`: the "delta" window.
pub const MIN_LAST_DELTA_MINUTES: f64 = 2.5;
pub const MAX_LAST_DELTA_MINUTES: f64 = 7.5;
/// `minShortDeltaMinutes` / `maxShortDeltaMinutes`.
pub const MIN_SHORT_DELTA_MINUTES: f64 = 2.5;
pub const MAX_SHORT_DELTA_MINUTES: f64 = 17.5;
/// `minLongDeltaMinutes` / `maxLongDeltaMinutes`.
pub const MIN_LONG_DELTA_MINUTES: f64 = 17.5;
pub const MAX_LONG_DELTA_MINUTES: f64 = 42.5;

/// The subset of `InMemoryGlucoseValue` this calculation reads.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlucosePoint {
    /// `InMemoryGlucoseValue.recalculated`
    pub recalculated: f64,
    /// `InMemoryGlucoseValue.timestamp`, epoch milliseconds.
    pub timestamp: i64,
}

impl GlucosePoint {
    pub fn new(recalculated: f64, timestamp: i64) -> Self {
        Self { recalculated, timestamp }
    }
}

/// `DeltaCalculator.DeltaResult`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeltaResult {
    pub delta: f64,
    pub short_avg_delta: f64,
    pub long_avg_delta: f64,
}

impl DeltaResult {
    /// The value Kotlin returns for fewer than two readings.
    pub const EMPTY: DeltaResult = DeltaResult { delta: 0.0, short_avg_delta: 0.0, long_avg_delta: 0.0 };
}

/// `DeltaCalculator.calculateDeltas()`.
///
/// `data` must be sorted newest to oldest, index 0 being "now" — same precondition as the Kotlin.
///
/// A zero time gap is not filtered out: two readings with the same timestamp produce ±infinity
/// exactly as the Kotlin division does, and the infinity then fails every window test, so it is
/// dropped from all three buckets. That behaviour is reproduced rather than "fixed" so the two
/// implementations stay comparable.
pub fn calculate_deltas(data: &[GlucosePoint]) -> DeltaResult {
    if data.len() < 2 {
        return DeltaResult::EMPTY;
    }

    let now = data[0];
    let now_date = now.timestamp;

    let mut last_deltas: Vec<f64> = Vec::new();
    let mut short_deltas: Vec<f64> = Vec::new();
    let mut long_deltas: Vec<f64> = Vec::new();

    // Start at 1: index 0 is used as "now".
    for point in data.iter().skip(1) {
        if point.recalculated > MIN_BG_VALUE {
            let minutes_ago = (now_date - point.timestamp) as f64 / 60_000.0;
            let change = now.recalculated - point.recalculated;
            // * 5 to express the average as mg/dL per 5 minutes, like `delta`.
            let avg_del = change / minutes_ago * 5.0;

            let in_range = |lo: f64, hi: f64| (lo..=hi).contains(&minutes_ago);

            if in_range(MIN_LAST_DELTA_MINUTES, MAX_LAST_DELTA_MINUTES) {
                last_deltas.push(avg_del);
            }
            if in_range(MIN_SHORT_DELTA_MINUTES, MAX_SHORT_DELTA_MINUTES) {
                short_deltas.push(avg_del);
            }
            if in_range(MIN_LONG_DELTA_MINUTES, MAX_LONG_DELTA_MINUTES) {
                long_deltas.push(avg_del);
            } else if minutes_ago > MAX_LONG_DELTA_MINUTES {
                // Nothing older than the long window can contribute to any bucket.
                break;
            }
        }
    }

    let short_avg_delta = average(&short_deltas);
    let delta = if last_deltas.is_empty() { short_avg_delta } else { average(&last_deltas) };

    DeltaResult { delta, short_avg_delta, long_avg_delta: average(&long_deltas) }
}

/// `DeltaCalculator.average()`: empty input is 0.0, not NaN.
pub fn average(values: &[f64]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    values.iter().sum::<f64>() / values.len() as f64
}

/// Kept for parity with the Kotlin, which rounds the reported delta for display only. The
/// calculation itself is unrounded.
pub fn delta_for_display(delta: f64) -> f64 {
    round(delta, 2)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn series(readings: &[(f64, i64)]) -> Vec<GlucosePoint> {
        readings.iter().map(|(bg, ts)| GlucosePoint::new(*bg, *ts)).collect()
    }

    #[test]
    fn too_few_readings_is_zero() {
        assert_eq!(calculate_deltas(&[]), DeltaResult::EMPTY);
        assert_eq!(calculate_deltas(&series(&[(120.0, 0)])), DeltaResult::EMPTY);
    }

    #[test]
    fn flat_line_has_zero_delta() {
        let data = series(&[
            (120.0, 1_000_000),
            (120.0, 1_000_000 - 300_000),
            (120.0, 1_000_000 - 600_000),
            (120.0, 1_000_000 - 900_000),
        ]);
        let r = calculate_deltas(&data);
        assert_eq!(r.delta, 0.0);
        assert_eq!(r.short_avg_delta, 0.0);
        assert_eq!(r.long_avg_delta, 0.0);
    }

    #[test]
    fn rising_line_reports_five_minute_rate() {
        // 3 mg/dL per 5 min, readings every 5 min.
        let now = 1_000_000;
        let data = series(&[
            (120.0, now),
            (117.0, now - 300_000),
            (114.0, now - 600_000),
            (111.0, now - 900_000),
            (108.0, now - 1_200_000),
            (105.0, now - 1_500_000),
            (102.0, now - 1_800_000),
        ]);
        let r = calculate_deltas(&data);
        assert!((r.delta - 3.0).abs() < 1e-9, "delta was {}", r.delta);
        assert!((r.short_avg_delta - 3.0).abs() < 1e-9);
        assert!((r.long_avg_delta - 3.0).abs() < 1e-9);
    }

    #[test]
    fn readings_below_min_bg_value_are_skipped() {
        let now = 1_000_000;
        let data = series(&[
            (120.0, now),
            (39.0, now - 300_000),
            (117.0, now - 600_000),
        ]);
        let r = calculate_deltas(&data);
        // Only the 10-minute-old point contributes, at 1.5 mg/dL/5min.
        assert!((r.delta - 1.5).abs() < 1e-9, "delta was {}", r.delta);
    }

    #[test]
    fn old_points_terminate_the_scan() {
        let now = 1_000_000;
        // 50 minutes ago: past every window, so the loop must stop there and ignore the older
        // (already-absorbed) values entirely.
        let data = series(&[
            (120.0, now),
            (117.0, now - 300_000),
            (60.0, now - 3_000_000),
            (200.0, now - 3_600_000),
        ]);
        let r = calculate_deltas(&data);
        assert!((r.short_avg_delta - 3.0).abs() < 1e-9);
        assert_eq!(r.long_avg_delta, 0.0);
    }

    #[test]
    fn duplicate_timestamps_do_not_poison_the_average() {
        let now = 1_000_000;
        let data = series(&[
            (120.0, now),
            (120.0, now),      // zero gap -> avgDel is NaN, must not enter any bucket
            (117.0, now - 300_000),
        ]);
        let r = calculate_deltas(&data);
        assert!((r.delta - 3.0).abs() < 1e-9, "delta was {}", r.delta);
    }
}
