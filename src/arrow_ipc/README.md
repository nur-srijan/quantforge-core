# Arrow IPC

## Overview

In-memory Apache Arrow IPC stream serializers (via `arrow2`) for zero-copy transfer of equity curves and roundtrip trade logs to Python DataFrames.

## Interface

- Modules: `[mod.rs:equity]`, `[mod.rs:trades]`
- Equity serializer: `[equity.rs:equity_to_ipc]`
- Trade serializer: `[trades.rs:trades_to_ipc]`

## Invariants

- `[equity.rs:equity_to_ipc]` writes an uncompressed Arrow IPC stream with non-nullable schema: `timestamp` (`UInt64`), `equity` (`Float64`, unscaled via `to_f64`).
- `[trades.rs:trades_to_ipc]` writes an uncompressed Arrow IPC stream with non-nullable schema: `asset_id` (`UInt32`), `entry_side` (`Utf8`: `"Buy"` or `"Sell"`), `entry_ts` (`UInt64`), `exit_ts` (`UInt64`), `qty` (`Float64`), `entry_price` (`Float64`), `exit_price` (`Float64`), `pnl` (`Float64`).

## Side Effects

- None (serializes solely into in-memory `Vec<u8>`).

## Verification

- Run: `cargo test` (from `core_engine/`)
