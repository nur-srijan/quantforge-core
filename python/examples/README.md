# Python Examples

## Overview

Runnable Python strategy and optimization examples plus a sample YAML CLI configuration demonstrating single-asset SMA crossover, multi-asset pairs trading, and parallel grid search.

## Interface

- Single-asset example: `[sma_cross.py:MovingAverageCross]` (`on_bar`), `[sma_cross.py:main]`
- Multi-asset example: `[pairs_trade.py:PairsTrade]` (`on_bars`), `[pairs_trade.py:make_demo_parquet]`, `[pairs_trade.py:main]` (supports `--demo`)
- Optimization example: `[optimize_sma.py:SMACross]` (`on_bar`), `[optimize_sma.py:make_demo_parquet]`, `[optimize_sma.py:main]` (supports `--demo`)
- Sample config: `[config.yaml]` (YAML schema for `core-engine run python/examples/config.yaml` referencing `python.examples.sma_cross.MovingAverageCross`)

## Invariants

- `[sma_cross.py:MovingAverageCross.__init__]` asserts `fast < slow`.
- `[pairs_trade.py:PairsTrade.on_bars]` skips timestamps where either `asset_id_1` or `asset_id_2` is absent, while spread history is shorter than `window`, or when `std < 1e-10`.
- `[optimize_sma.py:SMACross.__init__]` accepts `float` parameters from `Optimizer` and casts them to `int`.

## Side Effects

- `[pairs_trade.py:main]` in `--demo` mode writes synthetic Parquet files to `/tmp/asset1.parquet` and `/tmp/asset2.parquet`.
- `[optimize_sma.py:main]` in `--demo` mode writes `/tmp/ohlcv_optimize_demo.parquet`.
- All example `main()` entry points read Parquet files and print results to stdout; `[pairs_trade.py:main]` and `[optimize_sma.py:main]` mutate `sys.path`.

## Verification

- Run: `pytest python/tests/` (from `core_engine/`)
- Demo runs: `python python/examples/pairs_trade.py --demo` and `python python/examples/optimize_sma.py --demo` (from `core_engine/`)
