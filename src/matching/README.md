# Matching

## Overview

Simulated mock exchange managing per-asset resting orders and generating atomic fills with adverse slippage.

## Interface

- Module: `[mod.rs:engine]`
- Engine struct: `[engine.rs:MatchingEngine]`
- Methods: `[engine.rs:MatchingEngine::new]`, `[engine.rs:MatchingEngine::submit]`, `[engine.rs:MatchingEngine::cancel]`, `[engine.rs:MatchingEngine::process_price_update]`, `[engine.rs:MatchingEngine::open_order_count]`

## Invariants

- Atomic fills only: triggered orders fill for full `order.qty`, transition to `OrderStatus::Filled`, and are removed in one `retain` pass.
- FIFO order evaluation per asset (`open_orders: HashMap<AssetId, Vec<Order>>`).
- Trigger rules in `[engine.rs:MatchingEngine::process_price_update]`: `Market` always triggers; `Limit` triggers on `price <= limit_price` (Buy) or `price >= limit_price` (Sell); `Stop` triggers on `price >= stop_price` (Buy) or `price <= stop_price` (Sell).
- `[engine.rs:MatchingEngine::submit]` overwrites `order.id` with a monotonically increasing ID starting at `1` and sets `order.status = OrderStatus::Open`.

## Side Effects

- `[engine.rs:MatchingEngine::submit]`, `[engine.rs:MatchingEngine::cancel]`, and `[engine.rs:MatchingEngine::process_price_update]` mutate internal `open_orders` and `next_order_id`.
- `[engine.rs:MatchingEngine::process_price_update]` appends `OrderFill` items to the caller-owned `fill_buf`.

## Verification

- Run: `cargo test` (from `core_engine/`)
