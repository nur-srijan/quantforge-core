use std::collections::HashMap;

use pyo3::prelude::*;

use crate::bindings::portfolio::PyPortfolio;
use crate::bindings::types::{PyBar, PyOrderRequest};
use crate::matching::engine::MatchingEngine;
use crate::models::event::Bar;
use crate::models::types::{AssetId, Price};
use crate::portfolio::account::Portfolio;
use crate::strategy::interface::Strategy;

/// Adapts a Python strategy object (which has an `on_bar` or `on_bars` method) to the
/// Rust `Strategy` trait so it can be driven by the Rust event loop.
///
/// Design:
/// - GIL is held only during the Python callback.
/// - If the Python strategy has an `on_bars` method, it is called with a list of all bars
///   in the current timestamp-batch. Otherwise, `on_bar` is called for each bar.
/// - Order submission is handled via `PyOrderRequest` — a simple pyclass accumulator
///   whose `pending` Vec is drained after the Python call returns.
///   This avoids passing `&mut MatchingEngine` into the Python GIL context.
/// - The rest of the event loop (matching, portfolio) runs without GIL overhead.
pub struct PyStrategyAdapter {
    py_strategy: PyObject,
    /// Cached: does the Python strategy implement `on_bars`?
    /// None = not yet checked; Some(true/false) = cached result.
    has_on_bars: Option<bool>,
}

impl PyStrategyAdapter {
    pub fn new(py_strategy: PyObject) -> Self {
        Self {
            py_strategy,
            has_on_bars: None,
        }
    }

    /// Check (and cache) whether the Python strategy has an `on_bars` method.
    /// This check happens on the first call — it's a one-time overhead.
    fn check_has_on_bars(&mut self, py: Python) -> bool {
        if let Some(v) = self.has_on_bars {
            return v;
        }
        let v = self
            .py_strategy
            .bind(py)
            .hasattr("on_bars")
            .unwrap_or(false);
        self.has_on_bars = Some(v);
        v
    }
}

impl Strategy for PyStrategyAdapter {
    fn on_bars(
        &mut self,
        bars: &[Bar],
        portfolio: &Portfolio,
        engine: &mut MatchingEngine,
        prices: &HashMap<AssetId, Price>,
    ) {
        Python::with_gil(|py| {
            // Build the shared portfolio snapshot once per batch.
            let py_portfolio = PyPortfolio::from_portfolio(portfolio, prices)
                .into_pyobject(py)
                .expect("PyPortfolio construction failed");

            // Create a single order accumulator for the whole batch.
            // The asset_id on the accumulator is not used here — strategies call
            // orders.buy(asset_id=...) explicitly.
            let order_req = Py::new(
                py,
                PyOrderRequest {
                    asset_id: bars.first().map(|b| b.asset_id).unwrap_or(0),
                    pending: Vec::new(),
                },
            )
            .expect("PyOrderRequest construction failed");

            if self.check_has_on_bars(py) {
                // Strategy implements on_bars — pass the full batch as a Python list.
                use pyo3::types::PyList;
                let py_bars: Vec<PyObject> = bars
                    .iter()
                    .map(|bar| {
                        PyBar::from(bar)
                            .into_pyobject(py)
                            .expect("PyBar construction failed")
                            .into()
                    })
                    .collect();
                let bars_list = PyList::new(py, &py_bars)
                    .expect("PyList construction failed");

                self.py_strategy
                    .bind(py)
                    .call_method1("on_bars", (bars_list, py_portfolio, order_req.bind(py)))
                    .expect("Python strategy.on_bars() raised an exception — check your strategy code");
            } else {
                // Strategy only implements on_bar — call it for each bar individually.
                for bar in bars {
                    let py_bar = PyBar::from(bar)
                        .into_pyobject(py)
                        .expect("PyBar construction failed");

                    self.py_strategy
                        .bind(py)
                        .call_method1("on_bar", (py_bar, py_portfolio.clone(), order_req.bind(py)))
                        .expect("Python strategy.on_bar() raised an exception — check your strategy code");
                }
            }

            // Drain accumulated orders into the matching engine.
            // Safe because Python has returned and we hold the GIL.
            let mut req = order_req.borrow_mut(py);
            for order in req.pending.drain(..) {
                engine.submit(order);
            }
        });
    }
}
