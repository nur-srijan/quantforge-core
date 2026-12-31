# Bindings

## Overview

PyO3 bindings (feature-gated behind `#[cfg(feature = "python")]`) exposing the Rust engine, multi-asset backtest runner, parallel optimizer, portfolio snapshots, order request accumulator, and Arrow IPC results to Python as `_core`.

## Interface

- Modules: `[mod.rs:backtest]`, `[mod.rs:optimizer]`, `[mod.rs:portfolio]`, `[mod.rs:result]`, `[mod.rs:strategy]`, `[mod.rs:types]`
- Backtest: `[backtest.rs:Backtest]` (`new`, `run`, `event_count`)
- Optimizer: `[optimizer.rs:PyOptimizer]` (`new`, `grid_search`, `random_search`, `event_count`), `[optimizer.rs:run_grid_search]`
- Portfolio: `[portfolio.rs:PyPortfolio]` (`cash`, `total_equity`, `position_qty`, `position_avg_price`, `position`, `positions`)
- Results: `[result.rs:PyBacktestResult]` (metric/stat getters, `equity_curve`, `trades`, `equity_curve_ipc`, `trades_ipc`)
- Strategy adapter: `[strategy.rs:PyStrategyAdapter]` (`new`, `Strategy` implementation)
- Types: `[types.rs:PyBar]` (`From<&Bar>`), `[types.rs:PyOrderRequest]` (`buy`, `sell`, `buy_limit`, `sell_limit`, `buy_stop`, `sell_stop`)

## Invariants

- Compiled only when Cargo feature `python` is enabled (`#[cfg(feature = "python")]`).
- `[backtest.rs:Backtest::new]` accepts `str` or `list[tuple[str, int]]`, validates file existence, stores events in `Arc<Vec<Event>>`, and scales `initial_cash` by `SCALE_FACTOR`.
- `[backtest.rs:Backtest::run]` and `[optimizer.rs:PyOptimizer]` release the Python GIL (`py.allow_threads`) during Rust execution; `[strategy.rs:PyStrategyAdapter::on_bars]` reacquires the GIL per timestamp-batch callback, caches `hasattr("on_bars")` once, and drains `PyOrderRequest::pending` into `MatchingEngine` after the Python call returns.
- `[optimizer.rs:PyOptimizer::random_search]` uses deterministic `DefaultHasher` seeding starting at `seed = 42` and deduplicates sampled combinations; empty parameter lists raise `ValueError`.
- `[optimizer.rs:run_grid_search]` dereferences a raw `u64` pointer (`events_arc`) via `unsafe` — caller must keep the owning `Backtest` alive.

## Side Effects

- `[backtest.rs:Backtest::new]` reads Parquet files from disk.
- `[optimizer.rs:PyOptimizer::grid_search]` and `[optimizer.rs:PyOptimizer::random_search]` execute parallel Rayon threads and reacquire the Python GIL inside worker threads to instantiate and invoke Python strategy objects.

## Verification

- Run: `cargo test` (from `core_engine/`)
