# Strategy

## Overview

Strategy trait contract for single- and multi-asset trading logic plus a built-in Rust SMA crossover reference strategy.

## Interface

- Modules: `[mod.rs:interface]`, `[mod.rs:moving_average]`
- Trait: `[interface.rs:Strategy]` (`on_bar`, `on_bars`)
- Built-in strategy: `[moving_average.rs:MovingAverageCross]` (`asset_id`, `fast_period`, `slow_period`, `new`, `Strategy` implementation)

## Invariants

- `[interface.rs:Strategy::on_bars]` defaults to iterating `bars` and calling `on_bar` for backward compatibility; `[interface.rs:Strategy::on_bar]` defaults to a no-op.
- `[moving_average.rs:MovingAverageCross::new]` asserts `fast_period < slow_period` (panics otherwise).
- `[moving_average.rs:MovingAverageCross::on_bar]` ignores bars whose `asset_id != self.asset_id`, bounds its rolling close window to `slow_period + 1`, and submits 1-unit (`SCALE_FACTOR`) market orders only on crossover transitions.

## Side Effects

- `[moving_average.rs:MovingAverageCross::on_bar]` mutates internal `closes` and `prev_fast_above` state and submits orders via `MatchingEngine::submit`.

## Verification

- Run: `cargo test` (from `core_engine/`)
