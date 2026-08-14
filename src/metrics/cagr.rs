//! Compound Annual Growth Rate (CAGR) calculation.
//!
//! CAGR = (end_equity / start_equity)^(365.25 / years) - 1
//!
//! `years` is derived from the nanosecond timestamp span of the equity curve.

use crate::math::fixed_point::to_f64;
use crate::models::types::Price;

const NS_PER_YEAR: f64 = 365.25 * 24.0 * 60.0 * 60.0 * 1_000_000_000.0;

/// Compute CAGR as a fraction (e.g. 0.12 = +12% per year).
///
/// Returns `0.0` if:
///  - curve has fewer than 2 points
///  - start equity ≤ 0 (can't compute growth from zero/negative base)
///  - timespan is < 1 day (less than 1/365 of a year — ratio undefined)
#[inline]
pub fn cagr(equity_curve: &[(u64, Price)]) -> f64 {
    if equity_curve.len() < 2 {
        return 0.0;
    }

    let start_ts = equity_curve.first().map(|(t, _)| *t).unwrap_or(0);
    let end_ts   = equity_curve.last().map(|(t, _)| *t).unwrap_or(0);
    let start_eq = to_f64(equity_curve.first().map(|(_, e)| *e).unwrap_or(0));
    let end_eq   = to_f64(equity_curve.last().map(|(_, e)| *e).unwrap_or(0));

    if start_eq <= 0.0 {
        return 0.0;
    }

    let span_ns = end_ts.saturating_sub(start_ts) as f64;
    let years = span_ns / NS_PER_YEAR;

    // Require at least 1/365 of a year (~1 day) for a meaningful CAGR.
    if years < 1.0 / 365.25 {
        return 0.0;
    }

    let ratio = end_eq / start_eq;
    if ratio <= 0.0 || !ratio.is_finite() {
        return 0.0;
    }

    let result = ratio.powf(1.0 / years) - 1.0;
    if result.is_finite() { result } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::types::SCALE_FACTOR;

    fn s(v: f64) -> i64 {
        (v * SCALE_FACTOR as f64).round() as i64
    }

    // 365.25 days × 86400 s × 1_000_000_000 ns = 31_557_600_000_000_000 ns
    const NS_PER_YEAR_INT: u64 = 31_557_600_000_000_000_u64;

    #[test]
    fn test_empty_returns_zero() {
        assert_eq!(cagr(&[]), 0.0);
    }

    #[test]
    fn test_exactly_one_year_doubling() {
        // Equity doubles in exactly one year → CAGR = 100%
        let curve = vec![
            (0_u64, s(100_000.0)),
            (NS_PER_YEAR_INT, s(200_000.0)),
        ];
        let c = cagr(&curve);
        assert!((c - 1.0).abs() < 0.01, "expected ~1.0 got {c}");
    }

    #[test]
    fn test_flat_equity_cagr_zero() {
        let curve = vec![
            (0_u64, s(100_000.0)),
            (NS_PER_YEAR_INT, s(100_000.0)),
        ];
        let c = cagr(&curve);
        assert!(c.abs() < 1e-9, "expected 0.0 got {c}");
    }

    #[test]
    fn test_sub_day_returns_zero() {
        let curve = vec![
            (0_u64, s(100_000.0)),
            (3_600_000_000_000_u64, s(110_000.0)), // 1 hour
        ];
        assert_eq!(cagr(&curve), 0.0);
    }
}
