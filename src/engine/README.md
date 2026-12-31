# Engine

## Overview

Backtest simulation configuration, zero-look-ahead timestamp-batch event loop, and Rayon-parallel parameter optimizer.

## Interface

- Modules: `[mod.rs:config]`, `[mod.rs:event_loop]`, `[mod.rs:optimizer]`
- Configuration: `[config.rs:EngineConfig]` (`initial_cash`, `commission_bps`, `slippage_bps`, `Default`: `$100,000`, 1 bps commission, 1 bps slippage)
- Event loop: `[event_loop.rs:BacktestResult]` (`bars_processed`, `total_trades`, `final_equity`, `pnl`, `equity_curve`, `trades`), `[event_loop.rs:run]`
- Optimizer: `[optimizer.rs:OptimizeResult]` (`params`, `bars_processed`, `total_trades`, `final_equity`, `pnl`, `metrics`), `[optimizer.rs:run_optimize]`

## Invariants

- `[event_loop.rs:run]` requires `events: &[Event]` to be pre-sorted chronologically; non-`Event::Bar` variants are skipped.
- Zero look-ahead per timestamp batch: updates `current_prices`, matches open orders, applies fills and commissions, snapshots equity once per batch, and only then invokes `strategy.on_bars(...)` so submitted orders fill on subsequent batches.
- `[optimizer.rs:run_optimize]` shares `&[Event]` read-only across Rayon threads without cloning, requires `S: Strategy + Send` and `F: Fn(&[(String, f64)]) -> S + Send + Sync`, and preserves `param_sets` order in its returned `Vec<OptimizeResult>`.

## Side Effects

- `[optimizer.rs:run_optimize]` dispatches parallel tasks onto the global Rayon thread pool.

## Verification

- Run: `cargo test` (from `core_engine/`)
