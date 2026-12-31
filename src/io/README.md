# IO

## Overview

Parquet OHLCV market data ingestion via `arrow2`, converting columnar data into chronologically sorted fixed-point `Vec<Event>` streams.

## Interface

- Module: `[mod.rs:parquet_reader]`
- Error type: `[parquet_reader.rs:ParquetReaderError]` (`Io`, `Arrow`, `MissingColumn`, `UnexpectedType`)
- Single-asset loader: `[parquet_reader.rs:load_bars]`
- Multi-asset loader: `[parquet_reader.rs:load_bars_multi]`

## Invariants

- Input Parquet files must contain case-sensitive columns `timestamp` (`Int64`), `open` (`Float64`), `high` (`Float64`), `low` (`Float64`), `close` (`Float64`), and `volume` (`Int64`); otherwise `[parquet_reader.rs:load_bars]` returns `MissingColumn` or `UnexpectedType`.
- Rows containing any null value in those 6 columns are skipped.
- Both `[parquet_reader.rs:load_bars]` and `[parquet_reader.rs:load_bars_multi]` return events sorted by `Event::timestamp()` via `sort_unstable_by_key`.

## Side Effects

- `[parquet_reader.rs:load_bars]` and `[parquet_reader.rs:load_bars_multi]` read Parquet files from local disk via `std::fs::File::open`.

## Verification

- Run: `cargo test` (from `core_engine/`)
