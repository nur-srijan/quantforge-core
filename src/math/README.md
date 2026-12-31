# Math

## Overview

Overflow-checked fixed-point `i64` arithmetic scaled by `SCALE_FACTOR` ($10^8$) using `i128` intermediates to avoid IEEE-754 float drift.

## Interface

- Module: `[mod.rs:fixed_point]`
- Error type: `[fixed_point.rs:FixedPointError]` (`Overflow`, `DivisionByZero`)
- Hot-path operations: `[fixed_point.rs:mul]`, `[fixed_point.rs:div]`, `[fixed_point.rs:add]`, `[fixed_point.rs:sub]`, `[fixed_point.rs:pnl]`
- Boundary conversions: `[fixed_point.rs:from_f64]`, `[fixed_point.rs:to_f64]`

## Invariants

- `[fixed_point.rs:mul]` and `[fixed_point.rs:div]` widen to `i128` before rescaling by `SCALE_FACTOR` and return `Err(FixedPointError::Overflow)` if the final value falls outside `[i64::MIN, i64::MAX]`.
- `[fixed_point.rs:div]` returns `Err(FixedPointError::DivisionByZero)` when divisor `b == 0`.
- `[fixed_point.rs:from_f64]` and `[fixed_point.rs:to_f64]` are boundary-only helpers for parsing and display, not hot-path arithmetic.

## Side Effects

- None

## Verification

- Run: `cargo test` (from `core_engine/`)
