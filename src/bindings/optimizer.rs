//! Python-facing optimizer bindings.
//!
//! Exposes `run_grid_search` and `run_random_search` as Python-callable functions.
//! These run Rayon-parallel backtests with the GIL released for the Rust compute phase.

use pyo3::prelude::*;
use pyo3::types::PyDict;

use crate::bindings::strategy::PyStrategyAdapter;
use crate::engine::config::EngineConfig;
use crate::engine::optimizer;
use crate::math::fixed_point::to_f64;
use crate::models::event::Event;
use crate::models::types::SCALE_FACTOR;

/// Convert a single `OptimizeResult` into a Python dict for return to the user.
fn result_to_py(py: Python, r: optimizer::OptimizeResult) -> PyObject {
    let d = PyDict::new(py);
    // Params
    let params_dict = PyDict::new(py);
    for (name, val) in &r.params {
        params_dict.set_item(name, val).unwrap();
    }
    d.set_item("params", params_dict).unwrap();
    // Core stats
    d.set_item("bars_processed", r.bars_processed).unwrap();
    d.set_item("total_trades", r.total_trades).unwrap();
    d.set_item("final_equity", to_f64(r.final_equity)).unwrap();
    d.set_item("pnl", to_f64(r.pnl)).unwrap();
    // Metrics
    d.set_item("sharpe_ratio", r.metrics.sharpe_ratio).unwrap();
    d.set_item("max_drawdown", r.metrics.max_drawdown).unwrap();
    d.set_item("cagr", r.metrics.cagr).unwrap();
    d.set_item("win_rate", r.metrics.win_rate).unwrap();
    d.set_item("profit_factor", r.metrics.profit_factor).unwrap();
    d.set_item("total_roundtrips", r.metrics.total_roundtrips).unwrap();
    d.into()
}

/// Build a `PyStrategyAdapter` from a Python strategy class and a param dict.
/// This is called from within Rayon worker threads (with GIL acquired).
fn build_adapter(py: Python, strategy_class: &PyObject, params: &[(String, f64)]) -> PyStrategyAdapter {
    // Build keyword arguments from params
    let kwargs = PyDict::new(py);
    for (name, val) in params {
        kwargs.set_item(name, val).unwrap();
    }
    let instance = strategy_class
        .bind(py)
        .call((), Some(&kwargs))
        .expect("Failed to instantiate strategy class with given parameters — check strategy __init__ signature");
    PyStrategyAdapter::new(instance.into())
}

/// Run a grid search over a Cartesian product of parameter values.
///
/// # Arguments
/// - `events`: Pre-loaded event data (shared Arc).
/// - `config`: Engine config.
/// - `strategy_class`: A Python class with `on_bar` or `on_bars`. Its `__init__` must accept
///   keyword arguments matching the keys in `param_grid`.
/// - `param_grid`: Dict mapping parameter name → list of values.
///   e.g. `{"fast": [5, 10], "slow": [20, 50]}` → 4 runs.
/// - `rank_by`: Metric name to sort results by (descending). Defaults to `"sharpe_ratio"`.
///
/// Returns a list of result dicts, sorted best-first by `rank_by`.
#[pyfunction]
#[pyo3(signature = (events_arc, initial_cash, commission_bps, slippage_bps, strategy_class, param_grid, rank_by="sharpe_ratio"))]
pub fn run_grid_search(
    py: Python,
    events_arc: PyObject,  // We pass the raw Arc ptr via a Python capsule trick below
    initial_cash: f64,
    commission_bps: u32,
    slippage_bps: u32,
    strategy_class: PyObject,
    param_grid: &Bound<'_, PyDict>,
    rank_by: &str,
) -> PyResult<Vec<PyObject>> {
    // Extract param names and value lists
    let mut param_names: Vec<String> = Vec::new();
    let mut param_value_lists: Vec<Vec<f64>> = Vec::new();

    for (key, val) in param_grid.iter() {
        let name: String = key.extract()?;
        let values: Vec<f64> = val.extract()?;
        if values.is_empty() {
            return Err(pyo3::exceptions::PyValueError::new_err(format!(
                "Parameter '{name}' has an empty value list"
            )));
        }
        param_names.push(name);
        param_value_lists.push(values);
    }

    // Build Cartesian product of all parameter combinations
    let param_sets = cartesian_product(&param_names, &param_value_lists);

    // Extract the Arc<Vec<Event>> from the Python capsule
    // We receive it as a Rust-side pointer via the Backtest object — see PyOptimizer below
    let events_ptr: u64 = events_arc.extract(py)?;
    // SAFETY: This pointer was created by PyOptimizer::events_ptr() below and is valid for
    // the duration of the call (the Python caller must keep the Backtest alive).
    let events: &[Event] = unsafe {
        let ptr = events_ptr as *const Vec<Event>;
        &*ptr
    };

    let config = EngineConfig {
        initial_cash: (initial_cash * SCALE_FACTOR as f64).round() as i64,
        commission_bps,
        slippage_bps,
    };

    // Release GIL for the Rayon parallel batch
    let results = py.allow_threads(move || {
        optimizer::run_optimize(
            events,
            config,
            param_sets,
            |params: &[(String, f64)]| {
                // Re-acquire GIL only to construct the Python strategy instance
                Python::with_gil(|py| build_adapter(py, &strategy_class, params))
            },
        )
    });

    // Convert results to Python dicts and sort by rank_by (descending)
    let rank_by = rank_by.to_string();
    let mut py_results: Vec<(f64, PyObject)> = results
        .into_iter()
        .map(|r| {
            let score = match rank_by.as_str() {
                "sharpe_ratio"    => r.metrics.sharpe_ratio,
                "max_drawdown"    => -r.metrics.max_drawdown, // less negative = better
                "cagr"            => r.metrics.cagr,
                "win_rate"        => r.metrics.win_rate,
                "profit_factor"   => r.metrics.profit_factor,
                "pnl"             => to_f64(r.pnl),
                "final_equity"    => to_f64(r.final_equity),
                _                 => r.metrics.sharpe_ratio,  // default fallback
            };
            (score, result_to_py(py, r))
        })
        .collect();

    // Sort descending by score (highest = best)
    py_results.sort_unstable_by(|(a, _), (b, _)| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));

    Ok(py_results.into_iter().map(|(_, obj)| obj).collect())
}

/// Compute the Cartesian product of parameter value lists.
///
/// Returns a Vec of param sets, where each set is a Vec<(name, value)>.
fn cartesian_product(names: &[String], value_lists: &[Vec<f64>]) -> Vec<Vec<(String, f64)>> {
    if names.is_empty() {
        return vec![vec![]];
    }

    let mut result: Vec<Vec<(String, f64)>> = vec![vec![]];

    for (name, values) in names.iter().zip(value_lists.iter()) {
        let mut new_result = Vec::with_capacity(result.len() * values.len());
        for existing in &result {
            for &val in values {
                let mut combo = existing.clone();
                combo.push((name.clone(), val));
                new_result.push(combo);
            }
        }
        result = new_result;
    }

    result
}

/// PyOptimizer — Python-facing class that wraps a Backtest for optimization.
///
/// ```python
/// from core_engine import Backtest, PyOptimizer
///
/// bt = Backtest(data="ohlcv.parquet", asset_id=1, initial_cash=100_000.0)
/// opt = PyOptimizer(bt)
/// results = opt.grid_search(
///     strategy_class=SMACross,
///     params={"fast": [5, 10, 15], "slow": [30, 50]},
///     rank_by="sharpe_ratio",
/// )
/// print(results[0])  # best params
/// ```
#[pyclass]
pub struct PyOptimizer {
    events: std::sync::Arc<Vec<Event>>,
    config: EngineConfig,
}

#[pymethods]
impl PyOptimizer {
    #[new]
    pub fn new(backtest: &crate::bindings::backtest::Backtest) -> Self {
        PyOptimizer {
            events: backtest.events.clone(),
            config: backtest.config,
        }
    }

    /// Run an exhaustive grid search over all combinations of `params`.
    ///
    /// Args:
    ///     strategy_class: Python class whose `__init__` accepts keyword args from `params`.
    ///     params: Dict mapping param name → list of values. e.g. {"fast": [5, 10], "slow": [20, 50]}
    ///     rank_by: Metric to sort results by (descending). Options: "sharpe_ratio", "cagr",
    ///              "max_drawdown", "win_rate", "profit_factor", "pnl", "final_equity".
    ///
    /// Returns:
    ///     List of result dicts sorted best-first. Each dict contains "params" (dict) and
    ///     all standard backtest metrics.
    #[pyo3(signature = (strategy_class, params, rank_by="sharpe_ratio"))]
    pub fn grid_search(
        &self,
        py: Python,
        strategy_class: PyObject,
        params: &Bound<'_, PyDict>,
        rank_by: &str,
    ) -> PyResult<Vec<PyObject>> {
        let mut param_names: Vec<String> = Vec::new();
        let mut param_value_lists: Vec<Vec<f64>> = Vec::new();

        for (key, val) in params.iter() {
            let name: String = key.extract()?;
            let values: Vec<f64> = val.extract()?;
            if values.is_empty() {
                return Err(pyo3::exceptions::PyValueError::new_err(format!(
                    "Parameter '{name}' has an empty value list"
                )));
            }
            param_names.push(name);
            param_value_lists.push(values);
        }

        let param_sets = cartesian_product(&param_names, &param_value_lists);
        self.run_optimize_inner(py, strategy_class, param_sets, rank_by)
    }

    /// Run a random search over `n_trials` random samples from `params`.
    ///
    /// Args:
    ///     strategy_class: Python class whose `__init__` accepts keyword args from `params`.
    ///     params: Dict mapping param name → list of values to sample from.
    ///     n_trials: Number of random combinations to evaluate.
    ///     rank_by: Metric to sort results by (descending).
    ///
    /// Returns:
    ///     List of result dicts sorted best-first (up to n_trials entries).
    #[pyo3(signature = (strategy_class, params, n_trials=50, rank_by="sharpe_ratio"))]
    pub fn random_search(
        &self,
        py: Python,
        strategy_class: PyObject,
        params: &Bound<'_, PyDict>,
        n_trials: usize,
        rank_by: &str,
    ) -> PyResult<Vec<PyObject>> {
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};

        let mut param_names: Vec<String> = Vec::new();
        let mut param_value_lists: Vec<Vec<f64>> = Vec::new();

        for (key, val) in params.iter() {
            let name: String = key.extract()?;
            let values: Vec<f64> = val.extract()?;
            if values.is_empty() {
                return Err(pyo3::exceptions::PyValueError::new_err(format!(
                    "Parameter '{name}' has an empty value list"
                )));
            }
            param_names.push(name);
            param_value_lists.push(values);
        }

        // Deterministic "random" sampling using a simple hash-based LCG.
        // Not cryptographically random — just repeatable and dependency-free.
        let mut seed: u64 = 42;
        let mut param_sets: Vec<Vec<(String, f64)>> = Vec::with_capacity(n_trials);

        for trial in 0..n_trials {
            let mut hasher = DefaultHasher::new();
            seed.hash(&mut hasher);
            trial.hash(&mut hasher);
            seed = hasher.finish();

            let combo: Vec<(String, f64)> = param_names
                .iter()
                .zip(param_value_lists.iter())
                .map(|(name, values)| {
                    // Use seed to pick an index
                    let mut h = DefaultHasher::new();
                    seed.hash(&mut h);
                    name.hash(&mut h);
                    let idx = (h.finish() as usize) % values.len();
                    (name.clone(), values[idx])
                })
                .collect();
            param_sets.push(combo);
        }

        // Deduplicate (random sampling can repeat combinations)
        param_sets.sort_unstable_by(|a, b| {
            for ((_, va), (_, vb)) in a.iter().zip(b.iter()) {
                let ord = va.partial_cmp(vb).unwrap_or(std::cmp::Ordering::Equal);
                if ord != std::cmp::Ordering::Equal {
                    return ord;
                }
            }
            std::cmp::Ordering::Equal
        });
        param_sets.dedup_by(|a, b| {
            a.iter().zip(b.iter()).all(|((_, va), (_, vb))| (va - vb).abs() < f64::EPSILON)
        });

        self.run_optimize_inner(py, strategy_class, param_sets, rank_by)
    }

    /// Returns the number of events (bars) in the loaded dataset.
    #[getter]
    pub fn event_count(&self) -> usize {
        self.events.len()
    }
}

impl PyOptimizer {
    fn run_optimize_inner(
        &self,
        py: Python,
        strategy_class: PyObject,
        param_sets: Vec<Vec<(String, f64)>>,
        rank_by: &str,
    ) -> PyResult<Vec<PyObject>> {
        let events = self.events.clone();
        let config = self.config;

        // Release GIL for the Rayon parallel batch.
        let results = py.allow_threads(move || {
            optimizer::run_optimize(
                &events,
                config,
                param_sets,
                |params: &[(String, f64)]| {
                    // Re-acquire GIL only to construct each Python strategy instance.
                    Python::with_gil(|py| build_adapter(py, &strategy_class, params))
                },
            )
        });

        // Sort and convert to Python dicts
        let rank_by = rank_by.to_string();
        let mut scored: Vec<(f64, optimizer::OptimizeResult)> = results
            .into_iter()
            .map(|r| {
                let score = match rank_by.as_str() {
                    "sharpe_ratio"  => r.metrics.sharpe_ratio,
                    "max_drawdown"  => -r.metrics.max_drawdown,
                    "cagr"          => r.metrics.cagr,
                    "win_rate"      => r.metrics.win_rate,
                    "profit_factor" => r.metrics.profit_factor,
                    "pnl"           => to_f64(r.pnl),
                    "final_equity"  => to_f64(r.final_equity),
                    _               => r.metrics.sharpe_ratio,
                };
                (score, r)
            })
            .collect();

        scored.sort_unstable_by(|(a, _), (b, _)| {
            b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal)
        });

        Ok(scored
            .into_iter()
            .map(|(_, r)| result_to_py(py, r))
            .collect())
    }
}
