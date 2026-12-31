# core_engine (Python Package)

## Overview

Public Python SDK and CLI wrapping the compiled Rust `_core` PyO3 extension with ergonomic `Backtest`, `BacktestResult` (Pandas/Polars Arrow IPC), `Strategy` ABC, `Optimizer`, and `core-engine` CLI entry points.

## Interface

- Entry point and exports: `[__init__.py:Backtest]` (`__init__`, `run`, `event_count`), `[__init__.py:__all__]` (`Backtest`, `BacktestResult`, `Optimizer`, `Strategy`, `PyBacktestResult`, `PyBar`, `PyOptimizer`, `PyOrderRequest`, `PyPortfolio`)
- Strategy ABC: `[strategy.py:Strategy]` (`on_bar`, `on_bars`)
- Result wrapper: `[result.py:BacktestResult]` (stat/metric properties, `equity_curve`, `trades`, `equity_df`, `trades_df`, `equity_pl`, `trades_pl`)
- Optimizer wrapper: `[optimizer.py:Optimizer]` (`grid_search`, `random_search`, `event_count`)
- CLI: `[cli.py:main]`, `[cli.py:cmd_run]`, `[cli.py:cmd_optimize]` (registered as `core-engine` script in `pyproject.toml`)

## Invariants

- `[__init__.py:Backtest]` delegates execution to `_core.Backtest` and wraps raw results in `[result.py:BacktestResult]`.
- `[optimizer.py:Optimizer]` casts all parameter candidate values to `float` before delegating to `_core.PyOptimizer`.
- `[result.py:BacktestResult.equity_df]` and `trades_df` require `pyarrow` and `pandas`; `equity_pl` and `trades_pl` require `polars`.
- `[cli.py:_load_class]` prepends `os.getcwd()` to `sys.path` to resolve dotted strategy class paths; missing config or required keys exit with status `1`.

## Side Effects

- `[cli.py:cmd_run]` and `[cli.py:cmd_optimize]` read YAML configs from disk, mutate `sys.path`, print formatted tables to stdout, and call `sys.exit(1)` on error.
- `[cli.py:_export]` creates parent directories and writes equity CSV and/or trades Parquet files to disk when configured.

## Verification

- Run: `pytest python/tests/` (from `core_engine/`)
