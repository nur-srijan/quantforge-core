# Metrics

## Overview

Post-run cold-path performance analytics computing daily returns, annualised Sharpe ratio, max drawdown, CAGR, and FIFO-matched roundtrip trade statistics.

## Interface

- Modules: `[mod.rs:cagr]`, `[mod.rs:daily_returns]`, `[mod.rs:drawdown]`, `[mod.rs:roundtrip]`, `[mod.rs:sharpe]`, `[mod.rs:summary]`
- Aggregator: `[summary.rs:MetricsSummary]`, `[summary.rs:MetricsSummary::compute]`
- Return and risk functions: `[daily_returns.rs:daily_returns]`, `[sharpe.rs:sharpe_ratio]`, `[drawdown.rs:max_drawdown]`, `[cagr.rs:cagr]`
- Roundtrip analytics: `[roundtrip.rs:RoundtripTrade]` (`pnl_f64`, `is_win`), `[roundtrip.rs:match_roundtrips]`, `[roundtrip.rs:win_rate]`, `[roundtrip.rs:profit_factor]`

## Invariants

- `[daily_returns.rs:daily_returns]` buckets timestamps by `ts / NS_PER_DAY` (calendar day) and returns simple percentage returns (`curr / prev - 1.0`); sub-day or `< 2`-point curves return empty.
- `[sharpe.rs:sharpe_ratio]` uses risk-free rate `0`, Bessel-corrected sample variance (`n - 1`), and `sqrt(252)` annualisation; returns `0.0` when `n < 2` or variance `<= 1e-30`.
- `[drawdown.rs:max_drawdown]` returns a non-positive fraction (`<= 0.0`, e.g., `-0.25`).
- `[cagr.rs:cagr]` returns `0.0` if `< 2` points, `start_equity <= 0`, or timespan `< 1 / 365.25` years.
- `[roundtrip.rs:match_roundtrips]` requires chronologically sorted trades and performs per-asset FIFO matching with partial closes and position flips; `[roundtrip.rs:profit_factor]` returns `f64::INFINITY` when `gross_profit > 0` and `gross_loss == 0`.

## Side Effects

- None

## Verification

- Run: `cargo test` (from `core_engine/`)
