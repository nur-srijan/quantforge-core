# Examples

## Overview

Standalone native Rust example executable running `MovingAverageCross` directly on the Rust event loop and checking the `< 1000ms` 1M-bar latency target.

## Interface

- Binary entry point: `[run_hardcoded.rs:main]` (optional CLI arg 1 specifies Parquet path; defaults to `benches/data/ohlcv_1m.parquet`)

## Invariants

- Runs `MovingAverageCross::new(1, 10, 30)` with `EngineConfig::default()` on `asset_id = 1`.
- Panics if the target Parquet file fails to load.

## Side Effects

- Reads a Parquet file from disk.
- Prints loading, backtest timing, and performance summary to stdout.

## Verification

- Run: `cargo run --release --example run_hardcoded` (from `core_engine/`)
