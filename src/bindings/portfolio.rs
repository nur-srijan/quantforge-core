use pyo3::prelude::*;
use pyo3::types::PyDict;

use crate::math::fixed_point::to_f64;
use crate::portfolio::account::Portfolio;

/// Read-only snapshot of portfolio state, passed to Python's on_bar / on_bars.
/// Constructed cheaply from a reference to the live Rust Portfolio.
#[pyclass(get_all, frozen)]
pub struct PyPortfolio {
    pub cash: f64,
    pub total_equity: f64,
    /// (asset_id, qty, avg_entry_price, unrealised_pnl) for all non-zero positions.
    /// Use .position() or .positions() for ergonomic access.
    _positions_raw: Vec<(u32, f64, f64, f64)>,
}

impl PyPortfolio {
    pub fn from_portfolio(p: &Portfolio, prices: &std::collections::HashMap<u32, i64>) -> Self {
        let _positions_raw = p
            .positions
            .values()
            .filter(|pos| pos.qty != 0)
            .map(|pos| {
                (
                    pos.asset_id,
                    to_f64(pos.qty),
                    to_f64(pos.avg_entry_price),
                    to_f64(pos.unrealised_pnl),
                )
            })
            .collect();

        PyPortfolio {
            cash: to_f64(p.cash),
            total_equity: to_f64(p.total_equity(prices)),
            _positions_raw,
        }
    }
}

#[pymethods]
impl PyPortfolio {
    /// Returns the net quantity held for `asset_id` (negative = short, 0.0 = no position).
    pub fn position_qty(&self, asset_id: u32) -> f64 {
        self._positions_raw
            .iter()
            .find(|(id, _, _, _)| *id == asset_id)
            .map(|(_, qty, _, _)| *qty)
            .unwrap_or(0.0)
    }

    /// Returns the average entry price for `asset_id` (0.0 if no position).
    pub fn position_avg_price(&self, asset_id: u32) -> f64 {
        self._positions_raw
            .iter()
            .find(|(id, _, _, _)| *id == asset_id)
            .map(|(_, _, avg, _)| *avg)
            .unwrap_or(0.0)
    }

    /// Returns a dict with full position details for `asset_id`, or `None`.
    ///
    /// Dict keys: `asset_id`, `qty`, `avg_entry_price`, `unrealised_pnl`.
    pub fn position(&self, py: Python, asset_id: u32) -> Option<PyObject> {
        self._positions_raw
            .iter()
            .find(|(id, _, _, _)| *id == asset_id)
            .map(|(id, qty, avg, upnl)| {
                let d = PyDict::new(py);
                d.set_item("asset_id", id).unwrap();
                d.set_item("qty", qty).unwrap();
                d.set_item("avg_entry_price", avg).unwrap();
                d.set_item("unrealised_pnl", upnl).unwrap();
                d.into()
            })
    }

    /// Returns a list of dicts for all open positions.
    ///
    /// Each dict has keys: `asset_id`, `qty`, `avg_entry_price`, `unrealised_pnl`.
    pub fn positions(&self, py: Python) -> Vec<PyObject> {
        self._positions_raw
            .iter()
            .map(|(id, qty, avg, upnl)| {
                let d = PyDict::new(py);
                d.set_item("asset_id", id).unwrap();
                d.set_item("qty", qty).unwrap();
                d.set_item("avg_entry_price", avg).unwrap();
                d.set_item("unrealised_pnl", upnl).unwrap();
                d.into()
            })
            .collect()
    }

    fn __repr__(&self) -> String {
        format!(
            "Portfolio(cash={:.2}, equity={:.2}, positions={})",
            self.cash,
            self.total_equity,
            self._positions_raw.len()
        )
    }
}
