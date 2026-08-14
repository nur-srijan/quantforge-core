//! `MetricsSummary` — all computed performance metrics in one place.
//!
//! Computed by `MetricsSummary::compute` directly from a `BacktestResult`.
//! This is a cold-path (post-run) computation — performance is secondary to
//! correctness and readability.

use crate::engine::event_loop::BacktestResult;
use crate::metrics::{
    cagr::cagr,
    daily_returns::daily_returns,
    drawdown::max_drawdown,
    roundtrip::{match_roundtrips, profit_factor, win_rate, RoundtripTrade},
    sharpe::sharpe_ratio,
};

/// Complete performance metrics for a single backtest run.
#[derive(Debug, Clone)]
pub struct MetricsSummary {
    // Standard performance
    pub sharpe_ratio: f64,
    pub max_drawdown: f64,    // negative fraction, e.g. -0.25
    pub cagr: f64,            // annual growth rate, e.g. 0.12

    // Trade-level metrics (requires roundtrip matching)
    pub win_rate: f64,        // 0.0 – 1.0
    pub profit_factor: f64,   // gross_profit / gross_loss; ∞ if no losses
    pub total_roundtrips: usize,

    /// Matched roundtrip records — passed to `PyBacktestResult` for export.
    pub roundtrips: Vec<RoundtripTrade>,
}

impl MetricsSummary {
    /// Compute all metrics from a completed `BacktestResult`.
    /// This is called once, synchronously, after the event loop finishes.
    pub fn compute(result: &BacktestResult) -> Self {
        // 1. Daily returns from equity curve
        let returns = daily_returns(&result.equity_curve);

        // 2. Per-metric calculations
        let sharpe = sharpe_ratio(&returns);
        let dd     = max_drawdown(&result.equity_curve);
        let c      = cagr(&result.equity_curve);

        // 3. Roundtrip matching
        let roundtrips = match_roundtrips(&result.trades);
        let wr = win_rate(&roundtrips);
        let pf = profit_factor(&roundtrips);
        let total_rts = roundtrips.len();

        MetricsSummary {
            sharpe_ratio: sharpe,
            max_drawdown: dd,
            cagr: c,
            win_rate: wr,
            profit_factor: pf,
            total_roundtrips: total_rts,
            roundtrips,
        }
    }
}
