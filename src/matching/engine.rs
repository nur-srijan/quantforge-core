use std::collections::HashMap;

use crate::models::event::OrderFill;
use crate::models::order::{Order, OrderKind, OrderStatus, Side};
use crate::models::types::{AssetId, Price, Timestamp};
use crate::portfolio::costs::apply_slippage;

/// The mock exchange. Accumulates open orders and generates fills
/// when market prices cross order trigger levels.
///
/// Atomic fills only: each order fills completely in a single bar.
pub struct MatchingEngine {
    /// Open orders grouped by asset for O(1) lookup during price update.
    open_orders: HashMap<AssetId, Vec<Order>>,
    next_order_id: u64,
    /// Basis points for slippage, copied from EngineConfig.
    slippage_bps: u32,
}

impl MatchingEngine {
    pub fn new(slippage_bps: u32) -> Self {
        Self {
            open_orders: HashMap::new(),
            next_order_id: 1,
            slippage_bps,
        }
    }

    /// Submit a new order. Assigns a unique order ID and stores it.
    /// Returns the assigned order_id.
    pub fn submit(&mut self, mut order: Order) -> u64 {
        let id = self.next_order_id;
        self.next_order_id += 1;
        order.id = id;
        order.status = OrderStatus::Open;
        self.open_orders
            .entry(order.asset_id)
            .or_default()
            .push(order);
        id
    }

    /// Cancel an open order by ID. Returns the removed order if found.
    pub fn cancel(&mut self, order_id: u64) -> Option<Order> {
        for orders in self.open_orders.values_mut() {
            if let Some(pos) = orders.iter().position(|o| o.id == order_id) {
                let mut order = orders.remove(pos);
                order.status = OrderStatus::Cancelled;
                return Some(order);
            }
        }
        None
    }

    /// Process a new price for `asset_id`. Checks all open orders for that asset
    /// and pushes fills into `fill_buf` (caller-owned, cleared by caller each tick).
    ///
    /// FIFO: orders are held in submission order and checked front-to-back.
    /// Filled orders are marked and removed in a single retain pass.
    pub fn process_price_update(
        &mut self,
        asset_id: AssetId,
        price: Price,
        timestamp: Timestamp,
        fill_buf: &mut Vec<OrderFill>,
    ) {
        let Some(orders) = self.open_orders.get_mut(&asset_id) else {
            return;
        };

        for order in orders.iter_mut() {
            if order.status != OrderStatus::Open {
                continue;
            }

            let triggered = match order.kind {
                OrderKind::Market => true,
                OrderKind::Limit { limit_price } => match order.side {
                    Side::Buy => price <= limit_price,
                    Side::Sell => price >= limit_price,
                },
                OrderKind::Stop { stop_price } => match order.side {
                    Side::Buy => price >= stop_price,
                    Side::Sell => price <= stop_price,
                },
            };

            if triggered {
                let fill_price = apply_slippage(price, order.side, self.slippage_bps);
                fill_buf.push(OrderFill {
                    timestamp,
                    order_id: order.id,
                    asset_id,
                    side: order.side,
                    price: fill_price,
                    qty: order.qty,
                });
                order.filled_qty = order.qty;
                order.status = OrderStatus::Filled;
            }
        }

        // Remove all filled orders in one pass (avoids shifting on each fill).
        orders.retain(|o| o.status == OrderStatus::Open);
    }

    /// Returns the number of open orders across all assets.
    #[inline]
    pub fn open_order_count(&self) -> usize {
        self.open_orders.values().map(|v| v.len()).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::order::{Order, OrderKind, OrderStatus, Side};
    use crate::models::types::SCALE_FACTOR;

    fn scaled(v: f64) -> i64 {
        (v * SCALE_FACTOR as f64).round() as i64
    }

    fn make_order(side: Side, kind: OrderKind, qty: f64) -> Order {
        Order {
            id: 0,
            asset_id: 1,
            side,
            kind,
            qty: scaled(qty),
            filled_qty: 0,
            status: OrderStatus::Open,
            submitted_at: 0,
        }
    }

    #[test]
    fn test_market_order_fills_immediately() {
        let mut eng = MatchingEngine::new(0);
        eng.submit(make_order(Side::Buy, OrderKind::Market, 1.0));
        let mut fills = Vec::new();
        eng.process_price_update(1, scaled(100.0), 1000, &mut fills);
        assert_eq!(fills.len(), 1);
        assert_eq!(fills[0].price, scaled(100.0));
        assert_eq!(eng.open_order_count(), 0);
    }

    #[test]
    fn test_limit_buy_triggers_when_price_at_or_below_limit() {
        let mut eng = MatchingEngine::new(0);
        eng.submit(make_order(
            Side::Buy,
            OrderKind::Limit { limit_price: scaled(100.0) },
            1.0,
        ));
        let mut fills = Vec::new();

        // Price above limit → no fill
        eng.process_price_update(1, scaled(101.0), 1000, &mut fills);
        assert_eq!(fills.len(), 0);

        // Resubmit (previous order was kept)
        assert_eq!(eng.open_order_count(), 1);

        // Price at limit → fill
        eng.process_price_update(1, scaled(100.0), 1001, &mut fills);
        assert_eq!(fills.len(), 1);
    }

    #[test]
    fn test_limit_sell_triggers_when_price_at_or_above_limit() {
        let mut eng = MatchingEngine::new(0);
        eng.submit(make_order(
            Side::Sell,
            OrderKind::Limit { limit_price: scaled(100.0) },
            1.0,
        ));
        let mut fills = Vec::new();
        eng.process_price_update(1, scaled(99.0), 1000, &mut fills);
        assert_eq!(fills.len(), 0);
        eng.process_price_update(1, scaled(100.0), 1001, &mut fills);
        assert_eq!(fills.len(), 1);
    }

    #[test]
    fn test_stop_buy_triggers_at_or_above_stop() {
        let mut eng = MatchingEngine::new(0);
        eng.submit(make_order(
            Side::Buy,
            OrderKind::Stop { stop_price: scaled(105.0) },
            1.0,
        ));
        let mut fills = Vec::new();
        eng.process_price_update(1, scaled(104.0), 1000, &mut fills);
        assert_eq!(fills.len(), 0);
        eng.process_price_update(1, scaled(105.0), 1001, &mut fills);
        assert_eq!(fills.len(), 1);
    }

    #[test]
    fn test_cancel_removes_order() {
        let mut eng = MatchingEngine::new(0);
        let id = eng.submit(make_order(Side::Buy, OrderKind::Market, 1.0));
        let cancelled = eng.cancel(id);
        assert!(cancelled.is_some());
        let mut fills = Vec::new();
        eng.process_price_update(1, scaled(100.0), 1000, &mut fills);
        assert_eq!(fills.len(), 0);
    }

    #[test]
    fn test_slippage_applied_to_buy() {
        let mut eng = MatchingEngine::new(10); // 10 bps slippage
        eng.submit(make_order(Side::Buy, OrderKind::Market, 1.0));
        let mut fills = Vec::new();
        eng.process_price_update(1, scaled(100.0), 1000, &mut fills);
        // buy should fill above $100
        assert!(fills[0].price > scaled(100.0));
    }

    #[test]
    fn test_no_fill_for_other_asset() {
        let mut eng = MatchingEngine::new(0);
        eng.submit(make_order(Side::Buy, OrderKind::Market, 1.0)); // asset_id=1
        let mut fills = Vec::new();
        eng.process_price_update(2, scaled(100.0), 1000, &mut fills); // different asset
        assert_eq!(fills.len(), 0);
        assert_eq!(eng.open_order_count(), 1); // still open
    }
}
