use std::collections::VecDeque;

use crate::matching::engine::MatchingEngine;
use crate::models::event::Bar;
use crate::models::order::{Order, OrderKind, OrderStatus, Side};
use crate::models::types::SCALE_FACTOR;
use crate::portfolio::account::Portfolio;
use crate::strategy::interface::Strategy;

/// A simple SMA crossover strategy for Sprint 2 integration testing.
///
/// Logic:
/// - Computes SMA(fast) and SMA(slow) of bar close prices.
/// - When fast crosses above slow → buy 1 unit (Market order).
/// - When fast crosses below slow → sell 1 unit (close long or open short).
///
/// Only one outstanding order per signal (does not stack orders).
pub struct MovingAverageCross {
    pub asset_id: u32,
    pub fast_period: usize,
    pub slow_period: usize,
    // Rolling window of close prices (scaled i64)
    closes: VecDeque<i64>,
    // Track previous cross direction to avoid repeatedly sending orders
    prev_fast_above: Option<bool>,
}

impl MovingAverageCross {
    pub fn new(asset_id: u32, fast_period: usize, slow_period: usize) -> Self {
        assert!(fast_period < slow_period, "fast_period must be < slow_period");
        Self {
            asset_id,
            fast_period,
            slow_period,
            closes: VecDeque::with_capacity(slow_period + 1),
            prev_fast_above: None,
        }
    }

    /// Compute the simple moving average of the last `period` values.
    /// Returns None if there are fewer than `period` closes available.
    fn sma(&self, period: usize) -> Option<i64> {
        if self.closes.len() < period {
            return None;
        }
        let sum: i64 = self
            .closes
            .iter()
            .rev()
            .take(period)
            .sum();
        Some(sum / period as i64)
    }

    fn make_order(&self, side: Side) -> Order {
        Order {
            id: 0,            // assigned by MatchingEngine on submit
            asset_id: self.asset_id,
            side,
            kind: OrderKind::Market,
            qty: SCALE_FACTOR, // 1 unit (scaled)
            filled_qty: 0,
            status: OrderStatus::Open,
            submitted_at: 0,
        }
    }
}

impl Strategy for MovingAverageCross {
    fn on_bar(
        &mut self,
        bar: &Bar,
        _portfolio: &Portfolio,
        engine: &mut MatchingEngine,
        _prices: &std::collections::HashMap<crate::models::types::AssetId, crate::models::types::Price>,
    ) {
        if bar.asset_id != self.asset_id {
            return;
        }

        self.closes.push_back(bar.close);
        // Trim window to slow_period to bound memory use
        if self.closes.len() > self.slow_period + 1 {
            self.closes.pop_front();
        }

        let (Some(fast_sma), Some(slow_sma)) = (self.sma(self.fast_period), self.sma(self.slow_period))
        else {
            return; // Not enough data yet
        };

        let fast_above = fast_sma > slow_sma;

        if let Some(prev) = self.prev_fast_above {
            if fast_above && !prev {
                // Golden cross → buy
                engine.submit(self.make_order(Side::Buy));
            } else if !fast_above && prev {
                // Death cross → sell
                engine.submit(self.make_order(Side::Sell));
            }
        }

        self.prev_fast_above = Some(fast_above);
    }
}
