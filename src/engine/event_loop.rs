use std::collections::HashMap;

use crate::engine::config::EngineConfig;
use crate::matching::engine::MatchingEngine;
use crate::models::event::{Event, OrderFill};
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
}

/// Run the event loop over a pre-loaded, chronologically sorted `Vec<Event>`.
///
/// Execution model per bar (no look-ahead bias):
///   1. Fill any open orders from the *previous* bar at the *current* close.
///   2. Apply fills + costs to the portfolio.
///   3. Update unrealised PnL & snapshot equity.
///   4. Call `strategy.on_bar` → strategy may submit orders for the *next* bar.
pub fn run(
    events: Vec<Event>,
    mut strategy: impl Strategy,
    config: EngineConfig,
) -> BacktestResult {
    let mut matching = MatchingEngine::new(config.slippage_bps);
    let mut portfolio = Portfolio::new(config.initial_cash);
    let mut current_prices: HashMap<AssetId, Price> = HashMap::new();

    // Caller-owned fill buffer — never reallocated after first fills.
    let mut fill_buf: Vec<OrderFill> = Vec::with_capacity(16);

    let mut bars_processed = 0usize;

    for event in &events {
        let Event::Bar(bar) = event else {
            continue;
        };

        // Step 1 — update current price for this asset
        current_prices.insert(bar.asset_id, bar.close);

        // Step 2 — match open orders against the new price
        fill_buf.clear();
        matching.process_price_update(bar.asset_id, bar.close, bar.timestamp, &mut fill_buf);

        // Step 3 — apply fills: compute costs, update portfolio
        for fill in &fill_buf {
            let comm = commission(fill.price, fill.qty, config.commission_bps).unwrap_or(0);
            portfolio.apply_fill(fill, fill.side, comm, fill.asset_id);
        }

        // Step 4 — update unrealised PnL and snapshot equity curve
        portfolio.update_unrealised_pnl(&current_prices);
        portfolio.snapshot_equity(bar.timestamp, &current_prices);

        // Step 5 — let the strategy react to this bar (orders fill next bar)
        strategy.on_bar(bar, &portfolio, &mut matching);

        bars_processed += 1;
    }

    let final_equity = portfolio.total_equity(&current_prices);
    let pnl = final_equity - config.initial_cash;

    BacktestResult {
        bars_processed,
        total_trades: portfolio.trades.len(),
        final_equity,
        pnl,
    }
}
