use crate::models::types::{AssetId, Price, Quantity, Timestamp};
use serde::{Deserialize, Serialize};

/// Whether an order is directional.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Side {
    Buy,
    Sell,
}

/// The execution condition for an order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OrderKind {
    Market,
    Limit { limit_price: Price },
    Stop { stop_price: Price },
}

/// The lifecycle state of an order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OrderStatus {
    Open,
    PartiallyFilled,
    Filled,
    Cancelled,
}

/// A resting order submitted by the strategy.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Order {
    pub id: u64,
    pub asset_id: AssetId,
    pub side: Side,
    pub kind: OrderKind,
    pub qty: Quantity,
    pub filled_qty: Quantity,
    pub status: OrderStatus,
    pub submitted_at: Timestamp,
}

/// A record of an executed trade (an order that was fully or partially filled).
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Trade {
    pub order_id: u64,
    pub asset_id: AssetId,
    pub side: Side,
    pub fill_price: Price,
    pub qty: Quantity,
    pub timestamp: Timestamp,
    /// Commission in scaled Price units
    pub commission: Price,
}

/// Tracks the engine's live exposure to a single asset.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct Position {
    pub asset_id: AssetId,
    /// Net quantity (positive = long, negative = short)
    pub qty: Quantity,
    /// Volume-weighted average entry price (scaled)
    pub avg_entry_price: Price,
    /// Unrealised PnL (scaled). Computed by the portfolio module.
    pub unrealised_pnl: Price,
}
