use crate::models::types::{AssetId, Price, Quantity, Timestamp};
use serde::{Deserialize, Serialize};

/// A Level-1 market tick: best bid and ask for a single asset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tick {
    pub timestamp: Timestamp,
    pub asset_id: AssetId,
    /// Scaled by SCALE_FACTOR
    pub bid: Price,
    /// Scaled by SCALE_FACTOR
    pub ask: Price,
}

/// A completed OHLCV bar for a single asset over some time period.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bar {
    pub timestamp: Timestamp,
    pub asset_id: AssetId,
    pub open: Price,
    pub high: Price,
    pub low: Price,
    pub close: Price,
    /// Raw volume (shares / units, not scaled)
    pub volume: u64,
}

/// A fill notification produced by the matching engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrderFill {
    pub timestamp: Timestamp,
    pub order_id: u64,
    pub asset_id: AssetId,
    pub side: crate::models::order::Side,
    pub price: Price,
    pub qty: Quantity,
}

/// The unified event type flowing through the event loop.
/// Using `Copy` keeps the hot path allocation-free — no heap involved.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Event {
    Tick(Tick),
    Bar(Bar),
    OrderFill(OrderFill),
}

impl Event {
    /// Returns the event's timestamp regardless of variant.
    /// `#[inline(always)]` because this is called on every loop iteration.
    #[inline(always)]
    pub fn timestamp(&self) -> Timestamp {
        match self {
            Event::Tick(t) => t.timestamp,
            Event::Bar(b) => b.timestamp,
            Event::OrderFill(f) => f.timestamp,
        }
    }
}
