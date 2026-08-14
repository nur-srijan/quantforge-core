use std::collections::HashMap;

use crate::math::fixed_point;
use crate::models::event::OrderFill;
use crate::models::order::{Position, Side, Trade};
use crate::models::types::{AssetId, Price, Timestamp};

/// The complete state of the simulated account.
pub struct Portfolio {
    /// Available cash (scaled by SCALE_FACTOR). Can go negative only if shorting
    /// and the strategy over-allocates — the engine does not enforce margin here.
    pub cash: Price,
    /// Live positions, keyed by AssetId.
    pub positions: HashMap<AssetId, Position>,
    /// Immutable record of every executed trade.
    pub trades: Vec<Trade>,
    /// `(timestamp, total_equity)` sampled once per bar.
    pub equity_curve: Vec<(Timestamp, Price)>,
}

impl Portfolio {
    pub fn new(initial_cash: Price) -> Self {
        Self {
            cash: initial_cash,
            positions: HashMap::new(),
            trades: Vec::new(),
            equity_curve: Vec::new(),
        }
    }

    /// Get a reference to the position for `asset_id`, if it exists and is non-zero.
    #[inline]
    pub fn position(&self, asset_id: AssetId) -> Option<&Position> {
        self.positions.get(&asset_id).filter(|p| p.qty != 0)
    }

    /// Return all non-zero positions as a vec of `(asset_id, qty, avg_entry_price)`.
    /// Useful for building Python-facing snapshots.
    pub fn positions_vec(&self) -> Vec<(AssetId, i64, i64)> {
        self.positions
            .values()
            .filter(|p| p.qty != 0)
            .map(|p| (p.asset_id, p.qty, p.avg_entry_price))
            .collect()
    }

    /// Apply a completed fill to the portfolio state.
    ///
    /// - Buy → deduct (price * qty + commission) from cash, increase position
    /// - Sell → credit (price * qty - commission) to cash, decrease position.
    ///   If this takes qty below 0, the position becomes short.
    pub fn apply_fill(
        &mut self,
        fill: &OrderFill,
        commission: Price,
    ) {
        let side = fill.side;
        let asset_id = fill.asset_id;
        let notional = fixed_point::mul(fill.price, fill.qty)
            .expect("overflow computing notional — check qty/price scale");

        match side {
            Side::Buy => {
                self.cash -= notional + commission;
                let pos = self.positions.entry(asset_id).or_insert(Position {
                    asset_id,
                    qty: 0,
                    avg_entry_price: 0,
                    unrealised_pnl: 0,
                });
                // VWAP update: new_avg = (old_avg * old_qty + price * new_qty) / (old_qty + new_qty)
                let new_qty = pos.qty + fill.qty;
                if new_qty != 0 {
                    let old_cost = fixed_point::mul(pos.avg_entry_price, pos.qty)
                        .unwrap_or(0);
                    let new_cost = fixed_point::mul(fill.price, fill.qty)
                        .unwrap_or(0);
                    pos.avg_entry_price = fixed_point::div(
                        old_cost.saturating_add(new_cost),
                        new_qty,
                    )
                    .unwrap_or(fill.price);
                }
                pos.qty = new_qty;
            }
            Side::Sell => {
                self.cash += notional - commission;
                let pos = self.positions.entry(asset_id).or_insert(Position {
                    asset_id,
                    qty: 0,
                    avg_entry_price: 0,
                    unrealised_pnl: 0,
                });
                let new_qty = pos.qty - fill.qty;
                // When flipping long→short or opening a short, reset avg_entry_price
                if pos.qty > 0 && new_qty <= 0 {
                    pos.avg_entry_price = fill.price; // opening short at this price
                } else if new_qty != 0 && pos.qty < 0 {
                    // Adding to existing short: VWAP of negative position
                    let old_cost = fixed_point::mul(pos.avg_entry_price, pos.qty.abs())
                        .unwrap_or(0);
                    let new_cost = fixed_point::mul(fill.price, fill.qty).unwrap_or(0);
                    pos.avg_entry_price = fixed_point::div(
                        old_cost.saturating_add(new_cost),
                        new_qty.abs(),
                    )
                    .unwrap_or(fill.price);
                }
                pos.qty = new_qty;
            }
        }

        // Record the trade
        self.trades.push(Trade {
            order_id: fill.order_id,
            asset_id,
            side,
            fill_price: fill.price,
            qty: fill.qty,
            timestamp: fill.timestamp,
            commission,
        });
    }

    /// Compute and record total equity at the current timestamp.
    /// Call this once per bar after all fills have been applied.
    pub fn snapshot_equity(&mut self, timestamp: Timestamp, prices: &HashMap<AssetId, Price>) {
        let equity = self.total_equity(prices);
        self.equity_curve.push((timestamp, equity));
    }

    /// Total equity = cash + sum(position unrealised value at current prices).
    pub fn total_equity(&self, prices: &HashMap<AssetId, Price>) -> Price {
        let position_value: Price = self
            .positions
            .values()
            .filter(|p| p.qty != 0)
            .map(|p| {
                let current_price = prices.get(&p.asset_id).copied().unwrap_or(0);
                // For shorts (qty < 0), the position value is negative
                fixed_point::mul(current_price, p.qty).unwrap_or(0)
            })
            .fold(0i64, |acc, v| acc.saturating_add(v));

        self.cash.saturating_add(position_value)
    }

    /// Update unrealised PnL for all open positions (call after price update).
    #[inline(always)]
    pub fn update_unrealised_pnl(&mut self, prices: &HashMap<AssetId, Price>) {
        for pos in self.positions.values_mut() {
            if pos.qty == 0 {
                pos.unrealised_pnl = 0;
                continue;
            }
            let current_price = prices.get(&pos.asset_id).copied().unwrap_or(0);
            pos.unrealised_pnl =
                fixed_point::pnl(pos.avg_entry_price, current_price, pos.qty).unwrap_or(0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::event::OrderFill;
    use crate::models::types::SCALE_FACTOR;

    fn scaled(v: f64) -> i64 {
        (v * SCALE_FACTOR as f64).round() as i64
    }

    fn make_fill(asset_id: u32, side: crate::models::order::Side, price: f64, qty: f64) -> OrderFill {
        OrderFill {
            timestamp: 1000,
            order_id: 1,
            asset_id,
            side,
            price: scaled(price),
            qty: scaled(qty),
        }
    }

    #[test]
    fn test_buy_reduces_cash_and_adds_position() {
        let mut p = Portfolio::new(scaled(100_000.0));
        let fill = make_fill(1, Side::Buy, 50.0, 1.0);
        p.apply_fill(&fill, 0);
        let expected_cash = scaled(100_000.0) - scaled(50.0);
        assert_eq!(p.cash, expected_cash);
        assert_eq!(p.positions[&1].qty, scaled(1.0));
        assert_eq!(p.positions[&1].avg_entry_price, scaled(50.0));
    }

    #[test]
    fn test_sell_opens_short() {
        let mut p = Portfolio::new(scaled(100_000.0));
        let fill = make_fill(1, Side::Sell, 50.0, 1.0);
        p.apply_fill(&fill, 0);
        assert_eq!(p.positions[&1].qty, -scaled(1.0));
        assert!(p.cash > scaled(100_000.0));
    }

    #[test]
    fn test_vwap_avg_entry_price() {
        let mut p = Portfolio::new(scaled(100_000.0));
        p.apply_fill(&make_fill(1, Side::Buy, 100.0, 1.0), 0);
        p.apply_fill(&make_fill(1, Side::Buy, 200.0, 1.0), 0);
        let avg = p.positions[&1].avg_entry_price;
        let expected = scaled(150.0);
        assert!((avg - expected).abs() <= 2, "avg={avg} expected≈{expected}");
    }

    #[test]
    fn test_total_equity_long() {
        let mut p = Portfolio::new(scaled(100_000.0));
        p.apply_fill(&make_fill(1, Side::Buy, 100.0, 1.0), 0);
        let mut prices = HashMap::new();
        prices.insert(1u32, scaled(110.0)); // price rose $10
        // equity = (100_000 - 100) cash + 110 position = 100_010
        let equity = p.total_equity(&prices);
        let expected = scaled(100_010.0);
        assert!((equity - expected).abs() <= 2, "equity={equity} expected≈{expected}");
    }

    #[test]
    fn test_trade_log_populated() {
        let mut p = Portfolio::new(scaled(10_000.0));
        p.apply_fill(&make_fill(1, Side::Buy, 50.0, 2.0), 0);
        assert_eq!(p.trades.len(), 1);
        assert_eq!(p.trades[0].side, Side::Buy);
    }
}
