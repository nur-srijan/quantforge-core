use pyo3::prelude::*;

use crate::math::fixed_point::to_f64;
use crate::models::event::Bar;
use crate::models::types::SCALE_FACTOR;

/// Python-facing representation of an OHLCV bar.
///
/// Prices are converted from scaled i64 → f64 at the Python boundary only.
/// All internal engine arithmetic remains in fixed-point i64.
#[pyclass(get_all, frozen)]
pub struct PyBar {
    pub timestamp: u64,
    pub asset_id: u32,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub volume: u64,
}

impl From<&Bar> for PyBar {
    fn from(bar: &Bar) -> Self {
        PyBar {
            timestamp: bar.timestamp,
            asset_id: bar.asset_id,
            open: to_f64(bar.open),
            high: to_f64(bar.high),
            low: to_f64(bar.low),
            close: to_f64(bar.close),
            volume: bar.volume,
        }
    }
}

#[pymethods]
impl PyBar {
    fn __repr__(&self) -> String {
        format!(
            "Bar(ts={}, asset={}, o={:.4} h={:.4} l={:.4} c={:.4} vol={})",
            self.timestamp, self.asset_id,
            self.open, self.high, self.low, self.close, self.volume
        )
    }
}

/// Python-facing order submission handle.
/// Passed into `Strategy.on_bar` / `Strategy.on_bars` — gives the strategy a way to submit orders.
#[pyclass]
pub struct PyOrderRequest {
    pub asset_id: u32,
    /// Accumulated order requests this bar; drained by the event loop after on_bar/on_bars.
    pub(crate) pending: Vec<crate::models::order::Order>,
}

#[pymethods]
impl PyOrderRequest {
    /// Submit a market buy order.
    pub fn buy(&mut self, asset_id: u32, qty: f64) {
        self.pending.push(make_market_order(
            asset_id,
            crate::models::order::Side::Buy,
            qty,
        ));
    }

    /// Submit a market sell order.
    pub fn sell(&mut self, asset_id: u32, qty: f64) {
        self.pending.push(make_market_order(
            asset_id,
            crate::models::order::Side::Sell,
            qty,
        ));
    }

    /// Submit a limit buy order (fills when price ≤ limit_price).
    pub fn buy_limit(&mut self, asset_id: u32, qty: f64, limit_price: f64) {
        self.pending.push(make_limit_order(
            asset_id,
            crate::models::order::Side::Buy,
            qty,
            limit_price,
        ));
    }

    /// Submit a limit sell order (fills when price ≥ limit_price).
    pub fn sell_limit(&mut self, asset_id: u32, qty: f64, limit_price: f64) {
        self.pending.push(make_limit_order(
            asset_id,
            crate::models::order::Side::Sell,
            qty,
            limit_price,
        ));
    }

    /// Submit a stop buy order (triggers when price rises to or above `stop_price`).
    pub fn buy_stop(&mut self, asset_id: u32, qty: f64, stop_price: f64) {
        self.pending.push(make_stop_order(
            asset_id,
            crate::models::order::Side::Buy,
            qty,
            stop_price,
        ));
    }

    /// Submit a stop sell order (triggers when price falls to or below `stop_price`).
    pub fn sell_stop(&mut self, asset_id: u32, qty: f64, stop_price: f64) {
        self.pending.push(make_stop_order(
            asset_id,
            crate::models::order::Side::Sell,
            qty,
            stop_price,
        ));
    }
}

// ── Private order constructors ───────────────────────────────────────────────

fn make_market_order(
    asset_id: u32,
    side: crate::models::order::Side,
    qty: f64,
) -> crate::models::order::Order {
    crate::models::order::Order {
        id: 0,
        asset_id,
        side,
        kind: crate::models::order::OrderKind::Market,
        qty: (qty * SCALE_FACTOR as f64).round() as i64,
        filled_qty: 0,
        status: crate::models::order::OrderStatus::Open,
        submitted_at: 0,
    }
}

fn make_limit_order(
    asset_id: u32,
    side: crate::models::order::Side,
    qty: f64,
    limit_price: f64,
) -> crate::models::order::Order {
    crate::models::order::Order {
        id: 0,
        asset_id,
        side,
        kind: crate::models::order::OrderKind::Limit {
            limit_price: (limit_price * SCALE_FACTOR as f64).round() as i64,
        },
        qty: (qty * SCALE_FACTOR as f64).round() as i64,
        filled_qty: 0,
        status: crate::models::order::OrderStatus::Open,
        submitted_at: 0,
    }
}

fn make_stop_order(
    asset_id: u32,
    side: crate::models::order::Side,
    qty: f64,
    stop_price: f64,
) -> crate::models::order::Order {
    crate::models::order::Order {
        id: 0,
        asset_id,
        side,
        kind: crate::models::order::OrderKind::Stop {
            stop_price: (stop_price * SCALE_FACTOR as f64).round() as i64,
        },
        qty: (qty * SCALE_FACTOR as f64).round() as i64,
        filled_qty: 0,
        status: crate::models::order::OrderStatus::Open,
        submitted_at: 0,
    }
}
