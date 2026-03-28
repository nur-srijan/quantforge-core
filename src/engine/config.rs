use crate::models::types::Price;

/// Engine-wide simulation configuration.
#[derive(Debug, Clone, Copy)]
pub struct EngineConfig {
    /// Starting cash for the portfolio, scaled by SCALE_FACTOR.
    pub initial_cash: Price,
    /// Commission charged per trade in basis points (1 bps = 0.01%).
    /// Applied to the notional value of the fill (price * qty).
    pub commission_bps: u32,
    /// Slippage applied to the fill price in basis points.
    /// Buys fill at a slightly higher price, sells at a slightly lower price.
    pub slippage_bps: u32,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            initial_cash: 100_000 * crate::models::types::SCALE_FACTOR, // $100,000
            commission_bps: 1,  // 1 bps = 0.01%
            slippage_bps: 1,    // 1 bps
        }
    }
}
