//! Annualised Sharpe Ratio from a slice of daily returns.
//!
//! Formula:
//!   Sharpe = (mean_return / std_return) × √252
//!
//! Falls back to 0.0 when:
//!  - fewer than 2 returns (no variance computable)
//!  - standard deviation is zero (flat equity / no vol)
//!  - any NaN produced by degenerate inputs

/// Annualised Sharpe Ratio (risk-free rate = 0, √252 annualisation).
///
/// Returns `0.0` for degenerate inputs (< 2 data points, zero variance).
#[inline]
pub fn sharpe_ratio(daily_returns: &[f64]) -> f64 {
    let n = daily_returns.len();
    if n < 2 {
        return 0.0;
    }

    let n_f = n as f64;
    let mean = daily_returns.iter().sum::<f64>() / n_f;

    // Bessel-corrected sample variance.
    let variance = daily_returns
        .iter()
        .map(|&r| {
            let d = r - mean;
            d * d
        })
        .sum::<f64>()
        / (n_f - 1.0);

    if variance <= 1e-30_f64 || !variance.is_finite() {
        return 0.0;
    }

    let std_dev = variance.sqrt();
    let ratio = (mean / std_dev) * 252_f64.sqrt();

    if ratio.is_finite() { ratio } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_empty_returns_zero() {
        assert_eq!(sharpe_ratio(&[]), 0.0);
    }

    #[test]
    fn test_single_return_zero() {
        assert_eq!(sharpe_ratio(&[0.01]), 0.0);
    }

    #[test]
    fn test_zero_vol_returns_zero() {
        // All returns identical → variance = 0 → Sharpe = 0
        let flat = vec![0.001_f64; 100];
        assert_eq!(sharpe_ratio(&flat), 0.0);
    }

    #[test]
    fn test_positive_sharpe() {
        // Consistent positive returns should yield a positive Sharpe.
        let returns: Vec<f64> = (0..252)
            .map(|i| 0.001 + (i as f64 * 0.0001).sin() * 0.002)
            .collect();
        let s = sharpe_ratio(&returns);
        assert!(s > 0.0, "expected positive Sharpe, got {s}");
    }

    #[test]
    fn test_known_sharpe() {
        // Returns oscillate around a positive mean — should yield a positive, non-zero Sharpe.
        // Manually: mean = (0.01 + 0.0 + 0.02)/3 = 0.01, variance is non-zero.
        let returns = vec![0.01_f64, 0.00_f64, 0.02_f64];
        let s = sharpe_ratio(&returns);
        assert!(s.is_finite() && s > 0.0, "expected positive finite Sharpe, got {s}");
    }
}
