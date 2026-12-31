# Models

## Overview

Core fixed-point domain types, market and fill events, and order/position structs shared across the backtesting engine.

## Interface

- Modules: `[mod.rs:event]`, `[mod.rs:order]`, `[mod.rs:types]`
- Domain aliases and scale: `[types.rs:AssetId]` (`u32`), `[types.rs:Price]` (`i64`), `[types.rs:Quantity]` (`i64`), `[types.rs:Timestamp]` (`u64`), `[types.rs:SCALE_FACTOR]` (`100_000_000_i64`, $10^8$)
- Events: `[event.rs:Tick]`, `[event.rs:Bar]`, `[event.rs:OrderFill]`, `[event.rs:Event]`, `[event.rs:Event::timestamp]`
- Orders and positions: `[order.rs:Side]` (`Buy`, `Sell`), `[order.rs:OrderKind]` (`Market`, `Limit { limit_price }`, `Stop { stop_price }`), `[order.rs:OrderStatus]` (`Open`, `PartiallyFilled`, `Filled`, `Cancelled`), `[order.rs:Order]`, `[order.rs:Trade]`, `[order.rs:Position]`

## Invariants

- All `[types.rs:Price]` and `[types.rs:Quantity]` values are scaled by `[types.rs:SCALE_FACTOR]` ($10^8$); `[event.rs:Bar::volume]` is raw unscaled `u64`.
- `[event.rs:Event]`, `[event.rs:Tick]`, `[event.rs:Bar]`, `[event.rs:OrderFill]`, `[order.rs:Order]`, `[order.rs:Trade]`, and `[order.rs:Position]` derive `Copy` to keep the hot path heap-allocation-free.
- `[order.rs:Position::qty]` uses sign for direction (positive = long, negative = short).

## Side Effects

- None

## Verification

- Run: `cargo test` (from `core_engine/`)
