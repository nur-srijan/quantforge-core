# core_engine Rust Source (`src`)

## Overview

Rust crate root (`core_engine`) wiring together core simulation modules and the optional PyO3 `_core` Python extension module.

## Interface

- Public modules in `[lib.rs]`: `arrow_ipc`, `engine`, `io`, `matching`, `math`, `metrics`, `models`, `portfolio`, `strategy`, and `#[cfg(feature = "python")] bindings`
- PyO3 module entry point: `[lib.rs:_core]` (`#[pymodule]` registering `Backtest`, `PyOptimizer`, `PyBacktestResult`, `PyBar`, `PyOrderRequest`, `PyPortfolio`)
- Subdirectories:
  - [arrow_ipc](./arrow_ipc/README.md) — Arrow IPC stream serialization for equity curves and roundtrip trades
  - [bindings](./bindings/README.md) — PyO3 Python extension bindings (`_core`)
  - [engine](./engine/README.md) — Simulation config, timestamp-batch event loop, and Rayon optimizer
  - [io](./io/README.md) — Parquet OHLCV market data loaders (`arrow2`)
  - [matching](./matching/README.md) — Atomic FIFO mock exchange with slippage
  - [math](./math/README.md) — Overflow-checked `i64` fixed-point arithmetic
  - [metrics](./metrics/README.md) — Post-run performance and roundtrip trade analytics
  - [models](./models/README.md) — Fixed-point domain types, events, orders, and positions
  - [portfolio](./portfolio/README.md) — Account ledger, VWAP tracking, and transaction costs
  - [strategy](./strategy/README.md) — `Strategy` trait and built-in `MovingAverageCross`

## Invariants

- `[lib.rs:bindings]` and `[lib.rs:_core]` compile only when Cargo feature `python` is enabled.
- Crate builds both `cdylib` and `rlib` targets (`Cargo.toml`).

## Side Effects

- None at module root (delegated to submodules).

## Verification

- Run: `cargo test` (from `core_engine/`)
