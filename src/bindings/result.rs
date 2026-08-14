//! Python-facing backtest result.
//!
//! Wraps the raw `BacktestResult` from the event loop and augments it with:
//!  - Standard performance metrics (Sharpe, Max DD, CAGR, Win Rate, Profit Factor)
//!  - Arrow IPC serialization for zero-copy DataFrame conversion
//!  - Roundtrip trade log (FIFO-matched entries and exits)

use pyo3::prelude::*;

use crate::arrow_ipc::{equity::equity_to_ipc, trades::trades_to_ipc};
use crate::engine::event_loop::BacktestResult;
use crate::math::fixed_point::to_f64;
use crate::metrics::summary::MetricsSummary;

/// Python-facing backtest result with full metrics.
///
/// All metrics are computed once at construction time (post-run).
#[pyclass]
pub struct PyBacktestResult {
    // ── Core stats ──────────────────────────────────────────────────────────
    pub bars_processed: usize,
    pub total_trades:   usize,
    pub final_equity:   f64,
    pub pnl:            f64,

    // ── Performance metrics ──────────────────────────────────────────────────
    pub sharpe_ratio:     f64,
    pub max_drawdown:     f64,
    pub cagr:             f64,
    pub win_rate:         f64,
    pub profit_factor:    f64,
    pub total_roundtrips: usize,

    // ── Raw data (kept for IPC serialization) ────────────────────────────────
    equity_curve_raw: Vec<(u64, i64)>,
    /// Parallel column vecs for the raw fill-level trade log (Sprint 3 compat).
    trade_timestamps:  Vec<u64>,
    trade_asset_ids:   Vec<u32>,
    trade_sides:       Vec<String>,
    trade_prices:      Vec<f64>,
    trade_qtys:        Vec<f64>,
    trade_commissions: Vec<f64>,
    /// FIFO-matched roundtrips (for IPC export).
    roundtrips:        Vec<crate::metrics::roundtrip::RoundtripTrade>,
}

impl PyBacktestResult {
    /// Build from a raw `BacktestResult`, computing all metrics in one pass.
    pub fn from_result(r: BacktestResult) -> Self {
        // Compute metrics before consuming `r`.
        let metrics = MetricsSummary::compute(&r);

        // Build parallel column vecs for the fill-level trade log.
        let n = r.trades.len();
        let mut trade_timestamps  = Vec::with_capacity(n);
        let mut trade_asset_ids   = Vec::with_capacity(n);
        let mut trade_sides       = Vec::with_capacity(n);
        let mut trade_prices      = Vec::with_capacity(n);
        let mut trade_qtys        = Vec::with_capacity(n);
        let mut trade_commissions = Vec::with_capacity(n);

        for t in &r.trades {
            trade_timestamps.push(t.timestamp);
            trade_asset_ids.push(t.asset_id);
            trade_sides.push(format!("{:?}", t.side));
            trade_prices.push(to_f64(t.fill_price));
            trade_qtys.push(to_f64(t.qty));
            trade_commissions.push(to_f64(t.commission));
        }

        let equity_curve_raw: Vec<(u64, i64)> = r.equity_curve
            .iter()
            .map(|(ts, eq)| (*ts, *eq))
            .collect();

        PyBacktestResult {
            bars_processed: r.bars_processed,
            total_trades:   r.total_trades,
            final_equity:   to_f64(r.final_equity),
            pnl:            to_f64(r.pnl),

            sharpe_ratio:     metrics.sharpe_ratio,
            max_drawdown:     metrics.max_drawdown,
            cagr:             metrics.cagr,
            win_rate:         metrics.win_rate,
            profit_factor:    metrics.profit_factor,
            total_roundtrips: metrics.total_roundtrips,

            equity_curve_raw,
            trade_timestamps,
            trade_asset_ids,
            trade_sides,
            trade_prices,
            trade_qtys,
            trade_commissions,
            roundtrips: metrics.roundtrips,
        }
    }
}

#[pymethods]
impl PyBacktestResult {
    // ── Getters (core stats) ─────────────────────────────────────────────────
    #[getter] fn bars_processed(&self) -> usize { self.bars_processed }
    #[getter] fn total_trades(&self)   -> usize { self.total_trades }
    #[getter] fn final_equity(&self)   -> f64   { self.final_equity }
    #[getter] fn pnl(&self)            -> f64   { self.pnl }

    // ── Getters (metrics) ────────────────────────────────────────────────────
    #[getter] fn sharpe_ratio(&self)     -> f64   { self.sharpe_ratio }
    #[getter] fn max_drawdown(&self)     -> f64   { self.max_drawdown }
    #[getter] fn cagr(&self)             -> f64   { self.cagr }
    #[getter] fn win_rate(&self)         -> f64   { self.win_rate }
    #[getter] fn profit_factor(&self)    -> f64   { self.profit_factor }
    #[getter] fn total_roundtrips(&self) -> usize { self.total_roundtrips }

    // ── Sprint-3 compatible list-of-tuples API ───────────────────────────────

    /// Returns the equity curve as a list of (timestamp_ns: int, equity: float) tuples.
    /// For large curves, prefer `equity_curve_ipc()` for zero-copy DataFrame conversion.
    fn equity_curve(&self) -> Vec<(u64, f64)> {
        self.equity_curve_raw
            .iter()
            .map(|(ts, eq)| (*ts, to_f64(*eq)))
            .collect()
    }

    /// Returns the fill-level trade log as a list of dicts (Sprint 3 format).
    /// For large logs, prefer `trades_ipc()`.
    fn trades(&self, py: Python) -> Vec<PyObject> {
        use pyo3::types::PyDict;
        (0..self.total_trades)
            .map(|i| {
                let d = PyDict::new(py);
                d.set_item("timestamp",  self.trade_timestamps[i]).unwrap();
                d.set_item("asset_id",   self.trade_asset_ids[i]).unwrap();
                d.set_item("side",      &self.trade_sides[i]).unwrap();
                d.set_item("price",      self.trade_prices[i]).unwrap();
                d.set_item("qty",        self.trade_qtys[i]).unwrap();
                d.set_item("commission", self.trade_commissions[i]).unwrap();
                d.into()
            })
            .collect()
    }

    // ── Arrow IPC serialization ──────────────────────────────────────────────

    /// Returns the equity curve as an Arrow IPC byte stream.
    ///
    /// Consume in Python:
    /// ```python
    /// import pyarrow as pa
    /// buf = result.equity_curve_ipc()
    /// table = pa.ipc.open_stream(buf).read_all()
    /// df = table.to_pandas()
    /// ```
    fn equity_curve_ipc(&self) -> PyResult<Vec<u8>> {
        equity_to_ipc(&self.equity_curve_raw)
            .map_err(|e| pyo3::exceptions::PyRuntimeError::new_err(e.to_string()))
    }

    /// Returns the roundtrip trade log as an Arrow IPC byte stream.
    ///
    /// Schema: asset_id, entry_side, entry_ts, exit_ts, qty, entry_price, exit_price, pnl
    fn trades_ipc(&self) -> PyResult<Vec<u8>> {
        trades_to_ipc(&self.roundtrips)
            .map_err(|e| pyo3::exceptions::PyRuntimeError::new_err(e.to_string()))
    }

    fn __repr__(&self) -> String {
        format!(
            "BacktestResult(bars={}, trades={}, equity={:.2}, pnl={:+.2}, \
             sharpe={:.3}, maxDD={:.1}%, cagr={:.1}%, winRate={:.1}%)",
            self.bars_processed,
            self.total_trades,
            self.final_equity,
            self.pnl,
            self.sharpe_ratio,
            self.max_drawdown * 100.0,
            self.cagr * 100.0,
            self.win_rate * 100.0,
        )
    }
}
