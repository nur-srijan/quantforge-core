//! Maximum Drawdown calculation from a scaled equity curve.
//!
//! Max Drawdown = (peak - trough) / peak — expressed as a negative fraction.
//!
//! Implementation is a single O(n) forward pass maintaining a running peak.
//! No allocations beyond the input slice reference.

use crate::math::fixed_point::to_f64;
use crate::models::types::Price;

/// Compute maximum drawdown as a negative fraction (e.g. -0.25 = -25% DD).
///
/// Returns `0.0` for an empty or single-element curve, or if equity never
/// falls below its running peak.
#[inline]
pub fn max_drawdown(equity_curve: &[(u64, Price)]) -> f64 {
    if equity_curve.len() < 2 {
        return 0.0;
    }

    let mut peak = f64::NEG_INFINITY;
    let mut max_dd = 0.0_f64;

    for &(_, eq) in equity_curve {
        let eq_f = to_f64(eq);
        if eq_f > peak {
            peak = eq_f;
        }
        if peak > 0.0 {
            let dd = (eq_f - peak) / peak;
            if dd < max_dd {
                max_dd = dd;
            }
        }
    }

    max_dd
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::types::SCALE_FACTOR;

    fn s(v: f64) -> i64 {
        (v * SCALE_FACTOR as f64).round() as i64
    }

    #[test]
    fn test_empty_returns_zero() {
        assert_eq!(max_drawdown(&[]), 0.0);
    }

    #[test]
    fn test_monotone_increase_no_dd() {
        let curve: Vec<(u64, i64)> = (0..10)
            .map(|i| (i as u64 * 1000, s(100_000.0 + i as f64 * 1000.0)))
            .collect();
        assert_eq!(max_drawdown(&curve), 0.0);
    }

    #[test]
    fn test_50_percent_drawdown() {
        // Peak = 100_000, trough = 50_000 → DD = -50%
        let curve = vec![
            (0_u64, s(100_000.0)),
            (1000, s(50_000.0)),
            (2000, s(80_000.0)),
        ];
        let dd = max_drawdown(&curve);
        assert!((dd - (-0.5)).abs() < 1e-9, "expected -0.5, got {dd}");
    }

    #[test]
    fn test_drawdown_resets_on_new_peak() {
        // Peak at 100k, falls to 80k (−20%), recovers to 110k,
        // then falls to 99k (−10% from new peak). Max DD = −20%.
        let curve = vec![
            (0_u64, s(100_000.0)),
            (1, s(80_000.0)),
            (2, s(110_000.0)),
            (3, s(99_000.0)),
        ];
        let dd = max_drawdown(&curve);
        assert!((dd - (-0.2)).abs() < 1e-9, "expected -0.20, got {dd}");
    }
}
