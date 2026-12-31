# Portfolio

## Overview

Simulated account ledger tracking cash, multi-asset positions, VWAP entry prices, unrealised PnL, equity snapshots, and transaction costs.

## Interface

- Modules: `[mod.rs:account]`, `[mod.rs:costs]`
- Account struct: `[account.rs:Portfolio]` (`cash`, `positions`, `trades`, `equity_curve`)
- Account methods: `[account.rs:Portfolio::new]`, `[account.rs:Portfolio::position]`, `[account.rs:Portfolio::positions_vec]`, `[account.rs:Portfolio::apply_fill]`, `[account.rs:Portfolio::snapshot_equity]`, `[account.rs:Portfolio::total_equity]`, `[account.rs:Portfolio::update_unrealised_pnl]`
- Cost helpers: `[costs.rs:commission]`, `[costs.rs:apply_slippage]`

## Invariants

- `[account.rs:Portfolio::position]` and `[account.rs:Portfolio::positions_vec]` exclude flat positions (`qty == 0`).
- `[account.rs:Portfolio::apply_fill]` permits shorting and negative cash (no margin enforcement), maintains VWAP `avg_entry_price` when adding to same-direction positions, and resets `avg_entry_price` to `fill.price` when flipping long to short.
- `[account.rs:Portfolio::apply_fill]` panics on notional multiplication overflow (`fixed_point::mul(...).expect(...)`).
- `[costs.rs:apply_slippage]` always shifts fill prices adversely (`+` for `Side::Buy`, `-` for `Side::Sell`).

## Side Effects

- `[account.rs:Portfolio::apply_fill]` mutates `cash`, `positions`, and appends to `trades`.
- `[account.rs:Portfolio::snapshot_equity]` appends `(Timestamp, Price)` to `equity_curve`.
- `[account.rs:Portfolio::update_unrealised_pnl]` mutates `unrealised_pnl` on all entries in `positions`.

## Verification

- Run: `cargo test` (from `core_engine/`)
