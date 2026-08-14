//! Group a nanosecond-timestamped equity curve into daily buckets and return
//! a vector of day-over-day log returns.
//!
//! Performance notes:
//!  - Single-pass scan with no intermediate allocations beyond the output Vec.
//!  - `capacity` pre-allocated from estimated bar count / 1440 (minutes per day).

use crate::models::types::{Price, Timestamp};
use crate::math::fixed_point::to_f64;

const NS_PER_DAY: u64 = 24 * 60 * 60 * 1_000_000_000;

/// Consume an equity curve `[(timestamp_ns, equity_scaled)]` and return
/// a `Vec<f64>` of day-over-day **simple** percentage returns.
///
/// Only complete days where both a previous and a current close-of-day equity
/// exist generate a return. Single-day (or sub-day) backtests return an empty vec.
#[inline]
pub fn daily_returns(equity_curve: &[(Timestamp, Price)]) -> Vec<f64> {
    if equity_curve.len() < 2 {
        return Vec::new();
    }

    // Estimate number of days for pre-allocation.
    let first_ts = equity_curve.first().map(|(t, _)| *t).unwrap_or(0);
    let last_ts  = equity_curve.last().map(|(t, _)| *t).unwrap_or(0);
    let approx_days = ((last_ts.saturating_sub(first_ts)) / NS_PER_DAY + 1) as usize;
    let mut daily_closes: Vec<f64> = Vec::with_capacity(approx_days);

    // Walk equity curve once, keeping the last equity value per calendar day.
    let mut prev_day = u64::MAX;
    let mut prev_equity = 0.0f64;

    for &(ts, eq) in equity_curve {
        let day = ts / NS_PER_DAY;
        let eq_f64 = to_f64(eq);

        if day != prev_day {
            // New calendar day boundary — record the previous day's close.
            if prev_day != u64::MAX {
                daily_closes.push(prev_equity);
            }
            prev_day = day;
        }
        // Always update to the latest equity within the day.
        prev_equity = eq_f64;
    }
    // Flush the final day.
    if prev_day != u64::MAX {
        daily_closes.push(prev_equity);
    }

    // Convert daily equity levels to simple returns: r_t = (eq_t / eq_{t-1}) - 1
    if daily_closes.len() < 2 {
        return Vec::new();
    }
    let mut returns = Vec::with_capacity(daily_closes.len() - 1);
    for window in daily_closes.windows(2) {
        let prev = window[0];
        let curr = window[1];
        if prev != 0.0 {
            returns.push(curr / prev - 1.0);
        }
    }
    returns
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::types::SCALE_FACTOR;

    fn scaled(v: f64) -> i64 {
        (v * SCALE_FACTOR as f64).round() as i64
    }

    #[test]
    fn test_empty_returns_no_data() {
        assert!(daily_returns(&[]).is_empty());
    }

    #[test]
    fn test_sub_day_returns_empty() {
        // All bars within the same day → only one daily close → no returns.
        let curve: Vec<(u64, i64)> = (0..60)
            .map(|i| (i * 60_000_000_000_u64, scaled(100_000.0 + i as f64)))
            .collect();
        assert!(daily_returns(&curve).is_empty());
    }

    #[test]
    fn test_two_day_returns_one_value() {
        let day0: u64 = 0;
        let day1: u64 = NS_PER_DAY;
        // Day 0 close: 100_000, Day 1 close: 101_000 → return = 1%
        let curve = vec![
            (day0, scaled(100_000.0)),
            (day1, scaled(101_000.0)),
        ];
        let returns = daily_returns(&curve);
        assert_eq!(returns.len(), 1);
        let r = returns[0];
        assert!((r - 0.01).abs() < 1e-9, "expected 0.01 got {r}");
    }

    #[test]
    fn test_flat_equity_returns_zero() {
        let curve: Vec<(u64, i64)> = (0..5)
            .map(|i| (i * NS_PER_DAY, scaled(100_000.0)))
            .collect();
        let returns = daily_returns(&curve);
        assert_eq!(returns.len(), 4);
        for r in returns {
            assert!(r.abs() < 1e-12, "expected 0.0 got {r}");
        }
    }
}
