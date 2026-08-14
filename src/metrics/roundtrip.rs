//! FIFO Roundtrip Trade Matcher and derived metrics: Win Rate, Profit Factor.
//!
//! A "roundtrip" is the full lifecycle of a position in one asset:
//!   - Long roundtrip: entry Buy fills, fully offset by Sell fills.
//!   - Short roundtrip: entry Sell fills, fully offset by Buy fills.
//!
//! Implementation:
//!  - One `HashMap<AssetId, VecDeque<OpenLeg>>` to maintain per-asset FIFO queues.
//!  - Fills are sorted by timestamp before matching (expected to already be sorted).
//!  - All arithmetic is in scaled i64 to preserve precision.
//!
//! Note: Partial fills are supported — a single close fill can close multiple entry legs.

use std::collections::HashMap;

use crate::math::fixed_point::{mul, to_f64};
use crate::models::order::{Side, Trade};
use crate::models::types::{AssetId, Price, Quantity, Timestamp};

/// A single matched entry + exit pair.
#[derive(Debug, Clone)]
pub struct RoundtripTrade {
    pub asset_id: AssetId,
    pub entry_side: Side,
    pub entry_ts: Timestamp,
    pub exit_ts: Timestamp,
    pub qty: Quantity,
    pub entry_price: Price,
    pub exit_price: Price,
    /// Realised PnL in scaled Price units (positive = profit).
    pub pnl: Price,
}

impl RoundtripTrade {
    /// PnL as a human-readable f64.
    pub fn pnl_f64(&self) -> f64 {
        to_f64(self.pnl)
    }
    /// Whether this roundtrip was profitable.
    #[inline]
    pub fn is_win(&self) -> bool {
        self.pnl > 0
    }
}

/// An open (unmatched) entry leg in the FIFO queue.
struct OpenLeg {
    ts: Timestamp,
    side: Side,
    price: Price,
    remaining_qty: Quantity, // may be fractionally consumed by partial exits
}

/// Match a chronologically-sorted trade list into roundtrip trades.
///
/// Trades must already be sorted by `timestamp`. (The event loop produces them
/// in order, and `Portfolio::trades` is append-only, so this is already true.)
pub fn match_roundtrips(trades: &[Trade]) -> Vec<RoundtripTrade> {
    // Per-asset FIFO queue of open legs.
    let mut queues: HashMap<AssetId, Vec<OpenLeg>> = HashMap::new();
    let mut roundtrips: Vec<RoundtripTrade> = Vec::new();

    for trade in trades {
        let queue = queues.entry(trade.asset_id).or_default();

        match trade.side {
            // A Buy fill:
            //  - If the queue contains Sell legs (open short), this is a close → match.
            //  - Otherwise, it's an open long → push to queue.
            Side::Buy => {
                process_fill(
                    queue,
                    Side::Buy,
                    trade,
                    &mut roundtrips,
                );
            }
            // A Sell fill:
            //  - If the queue contains Buy legs (open long), this is a close → match.
            //  - Otherwise, it's an open short → push to queue.
            Side::Sell => {
                process_fill(
                    queue,
                    Side::Sell,
                    trade,
                    &mut roundtrips,
                );
            }
        }
    }

    roundtrips
}

fn process_fill(
    queue: &mut Vec<OpenLeg>,
    closing_side: Side,
    trade: &Trade,
    roundtrips: &mut Vec<RoundtripTrade>,
) {
    // Determine which side this fill *closes* (opposite of the fill side).
    let open_side = match closing_side {
        Side::Buy => Side::Sell,
        Side::Sell => Side::Buy,
    };

    // Check if the queue contains open legs on the opposite side (this is a close).
    let is_close = queue.first().map(|l| l.side == open_side).unwrap_or(false);

    if !is_close {
        // Opening a new position — push to queue.
        queue.push(OpenLeg {
            ts: trade.timestamp,
            side: closing_side,
            price: trade.fill_price,
            remaining_qty: trade.qty,
        });
        return;
    }

    // Closing existing positions via FIFO matching.
    let mut remaining_close = trade.qty;

    while remaining_close > 0 {
        let Some(leg) = queue.first_mut() else {
            break;
        };

        let matched_qty = remaining_close.min(leg.remaining_qty);

        // Realised PnL for this portion:
        //   Long entry  → sell close: PnL = (exit_price - entry_price) * qty
        //   Short entry → buy close:  PnL = (entry_price - exit_price) * qty
        let pnl = match open_side {
            Side::Buy => {
                // Long: we entered by buying at leg.price, exit by selling at trade.fill_price
                let entry_val = mul(leg.price, matched_qty).unwrap_or(0);
                let exit_val  = mul(trade.fill_price, matched_qty).unwrap_or(0);
                exit_val - entry_val
            }
            Side::Sell => {
                // Short: we entered by selling at leg.price, exit by buying at trade.fill_price
                let entry_val = mul(leg.price, matched_qty).unwrap_or(0);
                let exit_val  = mul(trade.fill_price, matched_qty).unwrap_or(0);
                entry_val - exit_val
            }
        };

        roundtrips.push(RoundtripTrade {
            asset_id: trade.asset_id,
            entry_side: open_side,
            entry_ts: leg.ts,
            exit_ts: trade.timestamp,
            qty: matched_qty,
            entry_price: leg.price,
            exit_price: trade.fill_price,
            pnl,
        });

        leg.remaining_qty -= matched_qty;
        remaining_close   -= matched_qty;

        if leg.remaining_qty == 0 {
            queue.remove(0);
        }
    }

    // If there's remaining close qty with no more open legs, open a new position
    // in the closing direction (position flip).
    if remaining_close > 0 {
        queue.push(OpenLeg {
            ts: trade.timestamp,
            side: closing_side,
            price: trade.fill_price,
            remaining_qty: remaining_close,
        });
    }
}

/// Win Rate: fraction of roundtrips that were profitable (PnL > 0).
/// Returns 0.0 if there are no roundtrips.
#[inline]
pub fn win_rate(roundtrips: &[RoundtripTrade]) -> f64 {
    if roundtrips.is_empty() {
        return 0.0;
    }
    let wins = roundtrips.iter().filter(|r| r.is_win()).count();
    wins as f64 / roundtrips.len() as f64
}

/// Profit Factor: gross profit / gross loss (absolute value).
/// Returns 0.0 if there are no losers (or no roundtrips at all).
/// Returns `f64::INFINITY` if there are only winners.
#[inline]
pub fn profit_factor(roundtrips: &[RoundtripTrade]) -> f64 {
    if roundtrips.is_empty() {
        return 0.0;
    }
    let gross_profit: f64 = roundtrips
        .iter()
        .filter(|r| r.pnl > 0)
        .map(|r| r.pnl_f64())
        .sum();
    let gross_loss: f64 = roundtrips
        .iter()
        .filter(|r| r.pnl < 0)
        .map(|r| r.pnl_f64().abs())
        .sum();

    if gross_loss == 0.0 {
        if gross_profit > 0.0 {
            return f64::INFINITY;
        }
        return 0.0;
    }
    gross_profit / gross_loss
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::types::SCALE_FACTOR;

    fn s(v: f64) -> i64 {
        (v * SCALE_FACTOR as f64).round() as i64
    }

    fn make_trade(ts: u64, side: Side, price: f64, qty: f64) -> Trade {
        Trade {
            order_id: 0,
            asset_id: 1,
            side,
            fill_price: s(price),
            qty: s(qty),
            timestamp: ts,
            commission: 0,
        }
    }

    #[test]
    fn test_simple_long_roundtrip_profit() {
        let trades = vec![
            make_trade(100, Side::Buy,  100.0, 1.0),
            make_trade(200, Side::Sell, 110.0, 1.0),
        ];
        let rt = match_roundtrips(&trades);
        assert_eq!(rt.len(), 1);
        let r = &rt[0];
        assert!(r.is_win(), "expected profit");
        // PnL ≈ (110 - 100) * 1 = 10 (in scaled units, small fp tolerance)
        assert!((r.pnl_f64() - 10.0).abs() < 0.001, "pnl={}", r.pnl_f64());
    }

    #[test]
    fn test_simple_long_roundtrip_loss() {
        let trades = vec![
            make_trade(100, Side::Buy,  100.0, 1.0),
            make_trade(200, Side::Sell,  90.0, 1.0),
        ];
        let rt = match_roundtrips(&trades);
        assert_eq!(rt.len(), 1);
        assert!(!rt[0].is_win(), "expected loss");
        assert!((rt[0].pnl_f64() - (-10.0)).abs() < 0.001);
    }

    #[test]
    fn test_short_roundtrip_profit() {
        let trades = vec![
            make_trade(100, Side::Sell, 100.0, 1.0), // open short at 100
            make_trade(200, Side::Buy,   90.0, 1.0), // close short at 90 → profit
        ];
        let rt = match_roundtrips(&trades);
        assert_eq!(rt.len(), 1);
        assert!(rt[0].is_win());
        assert!((rt[0].pnl_f64() - 10.0).abs() < 0.001);
    }

    #[test]
    fn test_partial_close_two_roundtrips() {
        // Buy 2 units, sell 1 (partial close), then sell 1 (full close)
        let trades = vec![
            make_trade(100, Side::Buy,  100.0, 2.0),
            make_trade(200, Side::Sell, 110.0, 1.0),
            make_trade(300, Side::Sell, 120.0, 1.0),
        ];
        let rt = match_roundtrips(&trades);
        assert_eq!(rt.len(), 2);
        assert!((rt[0].pnl_f64() - 10.0).abs() < 0.001);
        assert!((rt[1].pnl_f64() - 20.0).abs() < 0.001);
    }

    #[test]
    fn test_win_rate_all_wins() {
        let trades = vec![
            make_trade(0, Side::Buy, 100.0, 1.0),
            make_trade(1, Side::Sell, 110.0, 1.0),
        ];
        let rt = match_roundtrips(&trades);
        assert!((win_rate(&rt) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn test_profit_factor_all_losses() {
        let trades = vec![
            make_trade(0, Side::Buy, 100.0, 1.0),
            make_trade(1, Side::Sell, 90.0, 1.0),
        ];
        let rt = match_roundtrips(&trades);
        assert_eq!(profit_factor(&rt), 0.0);
    }

    #[test]
    fn test_no_trades_returns_defaults() {
        let rt = match_roundtrips(&[]);
        assert_eq!(win_rate(&rt), 0.0);
        assert_eq!(profit_factor(&rt), 0.0);
    }
}
