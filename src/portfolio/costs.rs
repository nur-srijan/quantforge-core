use crate::math::fixed_point::{self, FixedPointError};
use crate::models::order::Side;
use crate::models::types::{Price, Quantity, SCALE_FACTOR};

/// Commission charged on a fill: `notional * bps / 10_000`.
///
/// `price` and `qty` are both scaled by SCALE_FACTOR.
/// The result is also scaled by SCALE_FACTOR (a Price value).
pub fn commission(price: Price, qty: Quantity, bps: u32) -> Result<Price, FixedPointError> {
    // notional = price * qty (both scaled, mul re-scales back to SCALE_FACTOR)
    let notional = fixed_point::mul(price, qty)?;
    // commission = notional * bps / 10_000
    // bps is a small integer, so we can multiply notional directly
    let bps_scaled = (bps as i64)
        .checked_mul(SCALE_FACTOR)
        .ok_or(FixedPointError::Overflow)?
        / 10_000;
    fixed_point::mul(notional, bps_scaled)
}

/// Adjust fill price for slippage.
///
/// Buys fill at a slightly higher price (adverse).
/// Sells fill at a slightly lower price (adverse).
/// `bps` is in basis points (1 bps = 0.01%).
#[inline(always)]
pub fn apply_slippage(price: Price, side: Side, bps: u32) -> Price {
    let amount = price / 10_000 * (bps as i64);
    match side {
        Side::Buy => price.saturating_add(amount),
        Side::Sell => price.saturating_sub(amount),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::types::SCALE_FACTOR;

    fn scaled(v: f64) -> i64 {
        (v * SCALE_FACTOR as f64).round() as i64
    }

    #[test]
    fn test_commission_1bps() {
        // Price $100, Qty 1, 1 bps → commission = $0.01
        let c = commission(scaled(100.0), scaled(1.0), 1).unwrap();
        let expected = scaled(0.01);
        // Allow ±1 unit rounding tolerance
        assert!((c - expected).abs() <= 1, "commission={c} expected≈{expected}");
    }

    #[test]
    fn test_slippage_buy_increases_price() {
        let price = scaled(100.0);
        let slipped = apply_slippage(price, Side::Buy, 1); // +1 bps
        assert!(slipped > price, "buy slippage must raise price");
    }

    #[test]
    fn test_slippage_sell_decreases_price() {
        let price = scaled(100.0);
        let slipped = apply_slippage(price, Side::Sell, 1); // -1 bps
        assert!(slipped < price, "sell slippage must lower price");
    }

    #[test]
    fn test_slippage_zero_bps() {
        let price = scaled(50.0);
        assert_eq!(apply_slippage(price, Side::Buy, 0), price);
        assert_eq!(apply_slippage(price, Side::Sell, 0), price);
    }
}
