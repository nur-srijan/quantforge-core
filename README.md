# core_engine

## Overview

Hybrid Rust/Python backtesting engine crate (`Cargo.toml`, `pyproject.toml`) built with Maturin/PyO3, combining a fixed-point `i64` Rust simulation core with an idiomatic Python SDK, benchmarks, examples, and data scripts.

## Subdirectories & Boundaries

- [src](./src/README.md) — Rust core library and `_core` PyO3 extension module.
- [python](./python/README.md) — Python SDK, CLI, and runnable strategy examples.
- [benches](./benches/README.md) — Criterion Parquet loading benchmark.
- [examples](./examples/README.md) — Native Rust end-to-end backtest example (`run_hardcoded.rs`).
- [scripts](./scripts/README.md) — Synthetic 1M-bar OHLCV Parquet dataset generator.
