use std::collections::HashMap;

use crate::engine::config::EngineConfig;
use crate::matching::engine::MatchingEngine;
use crate::models::event::{Bar, Event, OrderFill};
use crate::models::types::{AssetId, Price};
use crate::portfolio::costs::commission;
use crate::portfolio::account::Portfolio;
use crate::strategy::interface::Strategy;

/// Final summary produced by a completed backtest run.
#[derive(Debug)]
pub struct BacktestResult {
    pub bars_processed: usize,
    pub total_trades: usize,
    /// Final total equity (cash + open position value at last prices)
    pub final_equity: Price,
    /// PnL = final_equity − initial_cash
    pub pnl: Price,
    /// Full equity curve: (timestamp_ns, equity) sampled once per bar-batch.
    pub equity_curve: Vec<(crate::models::types::Timestamp, Price)>,
    /// Complete trade log for post-run analysis.
    pub trades: Vec<crate::models::order::Trade>,
}

/// Run the event loop over a pre-loaded, chronologically sorted slice of `Event`s.
///
/// Accepts `&[Event]` (not `Vec<Event>`) so the same event data can be shared
/// across parallel optimizer runs without cloning the full dataset.
///
/// ## Execution model per timestamp-batch (no look-ahead bias)
///
/// A timestamp-batch is a group of consecutive bars that all share the same
/// timestamp (one per asset in multi-asset mode; just one in single-asset mode).
///
/// For each batch:
///   1. Update `current_prices` for every asset in the batch.
///   2. Run matching: fill open orders for every asset in the batch.
///   3. Apply fills + costs to the portfolio.
///   4. Snapshot equity once per batch.
///   5. Call `strategy.on_bars(bars)` → strategy may submit orders for the next batch.
pub fn run(
    events: &[Event],
    mut strategy: impl Strategy,
    config: EngineConfig,
) -> BacktestResult {
    let mut matching = MatchingEngine::new(config.slippage_bps);
    let mut portfolio = Portfolio::new(config.initial_cash);
    let mut current_prices: HashMap<AssetId, Price> = HashMap::new();

    // Caller-owned fill buffer — cleared each batch, never reallocated after warm-up.
    let mut fill_buf: Vec<OrderFill> = Vec::with_capacity(16);
    // Reusable buffer for the current timestamp-batch of bars.
    let mut bar_batch: Vec<Bar> = Vec::with_capacity(8);

    let mut bars_processed = 0usize;

    // Iterate in one pass using a manually advanced index so we can peek ahead
    // and accumulate same-timestamp bars into a single batch.
    let mut i = 0;
    while i < events.len() {
        let Event::Bar(first_bar) = &events[i] else {
            i += 1;
            continue;
        };

        let batch_ts = first_bar.timestamp;

        // Collect all consecutive bars at `batch_ts` into `bar_batch`.
        bar_batch.clear();
        while i < events.len() {
            match &events[i] {
                Event::Bar(bar) if bar.timestamp == batch_ts => {
                    bar_batch.push(*bar);
                    i += 1;
                }
                // Non-bar event or bar at a different timestamp → end of batch
                _ => break,
            }
        }

        if bar_batch.is_empty() {
            continue;
        }

        // Step 1 — update current prices for every asset in this batch
        for bar in &bar_batch {
            current_prices.insert(bar.asset_id, bar.close);
        }

        // Step 2 — match open orders for every asset in this batch
        fill_buf.clear();
        for bar in &bar_batch {
            matching.process_price_update(bar.asset_id, bar.close, bar.timestamp, &mut fill_buf);
        }

        // Step 3 — apply fills: compute costs, update portfolio
        for fill in &fill_buf {
            let comm = commission(fill.price, fill.qty, config.commission_bps).unwrap_or(0);
            portfolio.apply_fill(fill, comm);
        }

        // Step 4 — update unrealised PnL and snapshot equity curve (once per batch)
        portfolio.update_unrealised_pnl(&current_prices);
        portfolio.snapshot_equity(batch_ts, &current_prices);

        // Step 5 — let the strategy react to this batch (orders fill next batch)
        strategy.on_bars(&bar_batch, &portfolio, &mut matching, &current_prices);

        bars_processed += bar_batch.len();
    }

    let final_equity = portfolio.total_equity(&current_prices);
    let pnl = final_equity - config.initial_cash;

    BacktestResult {
        bars_processed,
        total_trades: portfolio.trades.len(),
        final_equity,
        pnl,
        equity_curve: portfolio.equity_curve,
        trades: portfolio.trades,
    }
}
