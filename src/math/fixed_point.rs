use crate::models::types::{Price, Quantity, SCALE_FACTOR};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum FixedPointError {
    #[error("arithmetic overflow in fixed-point operation")]
    Overflow,
    #[error("division by zero")]
    DivisionByZero,
}

/// Multiply two scaled values together.
///
/// Both `a` and `b` are already scaled by SCALE_FACTOR.
/// After multiplication the result has scale SCALE_FACTOR^2, so we
/// divide once to bring it back to SCALE_FACTOR.
///
/// Uses i128 intermediate to prevent overflow before the division.
#[inline(always)]
pub fn mul(a: Price, b: Price) -> Result<Price, FixedPointError> {
    let result = (a as i128)
        .checked_mul(b as i128)
        .ok_or(FixedPointError::Overflow)?
        / SCALE_FACTOR as i128;
    if result > i64::MAX as i128 || result < i64::MIN as i128 {
        return Err(FixedPointError::Overflow);
    }
    Ok(result as Price)
}

/// Divide two scaled values.
///
/// Multiplies the numerator by SCALE_FACTOR before dividing so that
/// the result remains correctly scaled.
#[inline(always)]
pub fn div(a: Price, b: Price) -> Result<Price, FixedPointError> {
    if b == 0 {
        return Err(FixedPointError::DivisionByZero);
    }
    let result = (a as i128)
        .checked_mul(SCALE_FACTOR as i128)
        .ok_or(FixedPointError::Overflow)?
        / b as i128;
    if result > i64::MAX as i128 || result < i64::MIN as i128 {
        return Err(FixedPointError::Overflow);
    }
    Ok(result as Price)
}

/// Checked addition of two scaled values.
#[inline(always)]
pub fn add(a: Price, b: Price) -> Result<Price, FixedPointError> {
    a.checked_add(b).ok_or(FixedPointError::Overflow)
}

/// Checked subtraction of two scaled values.
#[inline(always)]
pub fn sub(a: Price, b: Price) -> Result<Price, FixedPointError> {
    a.checked_sub(b).ok_or(FixedPointError::Overflow)
}

/// Convert an f64 literal (e.g. from config) to a scaled Price.
/// NOT for use in the hot path — parsing only.
pub fn from_f64(val: f64) -> Price {
    (val * SCALE_FACTOR as f64).round() as Price
}

/// Convert a scaled Price back to f64 for display / output only.
/// NOT for use in calculations.
pub fn to_f64(val: Price) -> f64 {
    val as f64 / SCALE_FACTOR as f64
}

/// Compute PnL for a position: (exit_price - entry_price) * qty.
/// Correctly handles the double scaling.
#[inline(always)]
pub fn pnl(entry: Price, exit: Price, qty: Quantity) -> Result<Price, FixedPointError> {
    let price_diff = sub(exit, entry)?;
    mul(price_diff, qty)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONE: Price = SCALE_FACTOR;    // 1.0 in scaled form
    const HALF: Price = SCALE_FACTOR / 2; // 0.5

    #[test]
    fn test_mul_basic() {
        // 1.0 * 1.0 == 1.0
        assert_eq!(mul(ONE, ONE).unwrap(), ONE);
    }

    #[test]
    fn test_mul_fractional() {
        // 0.5 * 2.0 == 1.0
        let two = 2 * ONE;
        assert_eq!(mul(HALF, two).unwrap(), ONE);
    }

    #[test]
    fn test_div_basic() {
        // 1.0 / 2.0 == 0.5
        let two = 2 * ONE;
        assert_eq!(div(ONE, two).unwrap(), HALF);
    }

    #[test]
    fn test_div_by_zero() {
        assert!(matches!(div(ONE, 0), Err(FixedPointError::DivisionByZero)));
    }

    #[test]
    fn test_add_overflow() {
        assert!(matches!(add(i64::MAX, 1), Err(FixedPointError::Overflow)));
    }

    #[test]
    fn test_pnl() {
        // Entry: 100.0, Exit: 105.0, Qty: 2.0 → PnL = 10.0
        let entry = from_f64(100.0);
        let exit  = from_f64(105.0);
        let qty   = from_f64(2.0);
        let expected = from_f64(10.0);
        assert_eq!(pnl(entry, exit, qty).unwrap(), expected);
    }

    #[test]
    fn test_roundtrip() {
        let val = 123.456_789_f64;
        let scaled = from_f64(val);
        let back = to_f64(scaled);
        // Must be exact to 8 decimal places
        assert!((back - val).abs() < 1e-8, "roundtrip failed: got {back}");
    }
}
