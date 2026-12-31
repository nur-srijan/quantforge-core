# Scripts

## Overview

Utility script for generating synthetic 1,000,000-row OHLCV Parquet benchmark datasets.

## Interface

- Constants: `[gen_bench_data.py:ROWS]` (`1_000_000`), `[gen_bench_data.py:OUT]` (`../benches/data/ohlcv_1m.parquet`)

## Invariants

- Uses fixed seed `np.random.seed(42)` and generates 1-minute nanosecond timestamps starting at `1_700_000_000_000_000_000`.
- Outputs schema `timestamp`, `open`, `high`, `low`, `close`, `volume`.
- Requires `numpy`, `pandas`, and `pyarrow`.

## Side Effects

- Creates `benches/data/` if missing.
- Writes Snappy-compressed Parquet file `benches/data/ohlcv_1m.parquet`.
- Prints row count and file size to stdout.

## Verification

- Run: `python scripts/gen_bench_data.py` (from `core_engine/`)
