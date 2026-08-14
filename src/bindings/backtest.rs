use std::path::PathBuf;

use pyo3::prelude::*;
use pyo3::types::{PyList, PyString, PyTuple};

use crate::bindings::result::PyBacktestResult;
use crate::bindings::strategy::PyStrategyAdapter;
use crate::engine::config::EngineConfig;
use crate::engine::event_loop;
use crate::io::parquet_reader::{load_bars, load_bars_multi};
use crate::models::types::SCALE_FACTOR;

/// The main entry point for Python users.
///
/// ## Single-asset usage
/// ```python
/// from core_engine import Backtest, Strategy
///
/// bt = Backtest(
///     data="ohlcv_1m.parquet",
///     asset_id=1,
///     initial_cash=100_000.0,
///     commission_bps=1,
///     slippage_bps=1,
/// )
/// result = bt.run(strategy=my_strategy)
/// print(result.pnl)
/// ```
///
/// ## Multi-asset usage
/// ```python
/// bt = Backtest(
///     data=[("aapl.parquet", 1), ("btc.parquet", 2)],
///     initial_cash=100_000.0,
/// )
/// result = bt.run(strategy=my_pairs_strategy)
/// ```
#[pyclass]
pub struct Backtest {
    /// Pre-loaded, time-sorted event stream (shared across optimizer runs as Arc).
    pub events: std::sync::Arc<Vec<crate::models::event::Event>>,
    pub config: EngineConfig,
}

#[pymethods]
impl Backtest {
    /// Construct a backtest.
    ///
    /// `data` can be:
    ///   - A `str`: path to a single Parquet file. Requires `asset_id` to be set.
    ///   - A `list[tuple[str, int]]`: multiple `(path, asset_id)` pairs for multi-asset backtesting.
    ///
    /// `asset_id` is only used when `data` is a single string path.
    #[new]
    #[pyo3(signature = (data, asset_id=1, initial_cash=100_000.0, commission_bps=1, slippage_bps=1))]
    fn new(
        py: Python,
        data: PyObject,
        asset_id: u32,
        initial_cash: f64,
        commission_bps: u32,
        slippage_bps: u32,
    ) -> PyResult<Self> {
        let events = if data.bind(py).is_instance_of::<PyString>() {
            // Single-asset: data is a path string
            let path_str: String = data.extract(py)?;
            let path = PathBuf::from(&path_str);
            if !path.exists() {
                return Err(pyo3::exceptions::PyFileNotFoundError::new_err(format!(
                    "Parquet file not found: {path_str}"
                )));
            }
            load_bars(&path, asset_id).map_err(|e| {
                pyo3::exceptions::PyRuntimeError::new_err(e.to_string())
            })?
        } else if data.bind(py).is_instance_of::<PyList>() {
            // Multi-asset: data is list[tuple[str, int]]
            let list = data.downcast_bound::<PyList>(py)?;
            let mut sources: Vec<(PathBuf, u32)> = Vec::with_capacity(list.len());
            for item in list.iter() {
                let tuple = item.downcast::<PyTuple>().map_err(|_| {
                    pyo3::exceptions::PyTypeError::new_err(
                        "Each element of data must be a (path: str, asset_id: int) tuple",
                    )
                })?;
                if tuple.len() != 2 {
                    return Err(pyo3::exceptions::PyTypeError::new_err(
                        "Each element of data must be a (path: str, asset_id: int) tuple",
                    ));
                }
                let path_str: String = tuple.get_item(0)?.extract()?;
                let aid: u32 = tuple.get_item(1)?.extract()?;
                let path = PathBuf::from(&path_str);
                if !path.exists() {
                    return Err(pyo3::exceptions::PyFileNotFoundError::new_err(format!(
                        "Parquet file not found: {path_str}"
                    )));
                }
                sources.push((path, aid));
            }
            load_bars_multi(&sources).map_err(|e| {
                pyo3::exceptions::PyRuntimeError::new_err(e.to_string())
            })?
        } else {
            return Err(pyo3::exceptions::PyTypeError::new_err(
                "data must be a str (single asset) or list[tuple[str, int]] (multi-asset)",
            ));
        };

        Ok(Backtest {
            events: std::sync::Arc::new(events),
            config: EngineConfig {
                initial_cash: (initial_cash * SCALE_FACTOR as f64).round() as i64,
                commission_bps,
                slippage_bps,
            },
        })
    }

    /// Run the backtest with the given Python strategy object.
    ///
    /// Releases the GIL during the Rust event loop so CPU-bound simulation
    /// does not block the Python interpreter.
    fn run(&self, py: Python, strategy: PyObject) -> PyResult<PyBacktestResult> {
        let adapter = PyStrategyAdapter::new(strategy);
        let config = self.config;
        // Clone the Arc (cheap — just increments refcount), not the event data.
        let events = self.events.clone();

        // Release GIL for the entire Rust event loop
        let result = py.allow_threads(move || event_loop::run(&events, adapter, config));

        Ok(PyBacktestResult::from_result(result))
    }

    /// Returns the number of events (bars) loaded.
    #[getter]
    fn event_count(&self) -> usize {
        self.events.len()
    }
}
