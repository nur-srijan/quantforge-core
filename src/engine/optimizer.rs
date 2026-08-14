//! Parallel parameter optimizer using Rayon.
//!
//! Runs N independent backtests in parallel using Rayon's work-stealing thread pool.
//! Each run gets its own strategy instance (created by a factory function) and its own
//! `MatchingEngine` and `Portfolio`. Zero shared mutable state — embarrassingly parallel.
//!
//! The event data (`&[Event]`) is **shared** across all runs (read-only borrow). This
//! avoids cloning potentially millions of bars per run — a critical memory saving.

use rayon::prelude::*;

use crate::engine::config::EngineConfig;
use crate::engine::event_loop::{self, BacktestResult};
use crate::metrics::summary::MetricsSummary;
use crate::models::event::Event;
use crate::strategy::interface::Strategy;

/// The result of a single parameter combination in an optimization run.
#[derive(Debug)]
pub struct OptimizeResult {
    /// The parameter set used for this run (name→value pairs, ordered as provided).
    pub params: Vec<(String, f64)>,
    /// Core backtest output stats.
    pub bars_processed: usize,
    pub total_trades: usize,
    pub final_equity: crate::models::types::Price,
    pub pnl: crate::models::types::Price,
    /// Full metrics computed post-run.
    pub metrics: MetricsSummary,
}

/// Run multiple backtests in parallel, one per entry in `param_sets`.
///
/// # Arguments
/// - `events`: Shared event data (read-only). Not cloned per run.
/// - `config`: Engine config (commission, slippage) shared across all runs.
/// - `param_sets`: Each element is a set of `(name, value)` parameter pairs.
/// - `strategy_factory`: A function that builds a fresh `Strategy` from a param set.
///   Must be `Send + Sync` because it will be called from Rayon worker threads.
///
/// # Returns
/// One `OptimizeResult` per entry in `param_sets`, in the **same order** as `param_sets`.
/// (Rayon's `par_iter().map().collect()` preserves order.)
pub fn run_optimize<S, F>(
    events: &[Event],
    config: EngineConfig,
    param_sets: Vec<Vec<(String, f64)>>,
    strategy_factory: F,
) -> Vec<OptimizeResult>
where
    S: Strategy + Send,
    F: Fn(&[(String, f64)]) -> S + Send + Sync,
{
    param_sets
        .into_par_iter()
        .map(|params| {
            let strategy = strategy_factory(&params);
            let result: BacktestResult = event_loop::run(events, strategy, config);
            let metrics = MetricsSummary::compute(&result);

            OptimizeResult {
                bars_processed: result.bars_processed,
                total_trades: result.total_trades,
                final_equity: result.final_equity,
                pnl: result.pnl,
                params,
                metrics,
            }
        })
        .collect()
}
