"""
BacktestResult — Python wrapper around the Rust PyBacktestResult.

Adds ergonomic DataFrame conversion methods using the zero-copy Arrow IPC
byte streams produced by the Rust engine.
"""

from __future__ import annotations

import io
from typing import TYPE_CHECKING

import pyarrow as pa

if TYPE_CHECKING:
    import pandas as pd
    import polars as pl


class BacktestResult:
    """
    Wraps ``_core.PyBacktestResult`` with Pandas/Polars DataFrame helpers.

    The underlying Rust object is accessible via ``._inner`` if you need
    raw attribute access (``bars_processed``, ``sharpe_ratio``, etc.).
    """

    def __init__(self, inner) -> None:
        self._inner = inner

    # ── Core stats (delegate to Rust) ──────────────────────────────────────────
    @property
    def bars_processed(self) -> int:
        return self._inner.bars_processed

    @property
    def total_trades(self) -> int:
        return self._inner.total_trades

    @property
    def final_equity(self) -> float:
        return self._inner.final_equity

    @property
    def pnl(self) -> float:
        return self._inner.pnl

    # ── Performance metrics ────────────────────────────────────────────────────
    @property
    def sharpe_ratio(self) -> float:
        return self._inner.sharpe_ratio

    @property
    def max_drawdown(self) -> float:
        """Max drawdown as a negative fraction (e.g. -0.25 = −25%)."""
        return self._inner.max_drawdown

    @property
    def cagr(self) -> float:
        """Compound Annual Growth Rate as a fraction (e.g. 0.12 = +12%/yr)."""
        return self._inner.cagr

    @property
    def win_rate(self) -> float:
        """Fraction of roundtrip trades that were profitable (0.0 – 1.0)."""
        return self._inner.win_rate

    @property
    def profit_factor(self) -> float:
        """Gross profit / gross loss; float('inf') if no losing trades."""
        return self._inner.profit_factor

    @property
    def total_roundtrips(self) -> int:
        return self._inner.total_roundtrips

    # ── Sprint-3 compatible list APIs ─────────────────────────────────────────
    def equity_curve(self) -> list[tuple[int, float]]:
        """Returns [(timestamp_ns, equity)] — prefer equity_df() for large curves."""
        return self._inner.equity_curve()

    def trades(self) -> list[dict]:
        """Returns fill-level trade log as list of dicts."""
        return self._inner.trades()

    # ── Zero-copy Arrow IPC → Pandas ─────────────────────────────────────────
    def equity_df(self) -> "pd.DataFrame":
        """
        Return the equity curve as a Pandas DataFrame.

        Columns: ``timestamp`` (uint64, ns), ``equity`` (float64).
        Uses zero-copy Arrow IPC serialization.
        """
        buf = self._inner.equity_curve_ipc()
        reader = pa.ipc.open_stream(pa.BufferReader(bytes(buf)))
        return reader.read_all().to_pandas()

    def trades_df(self) -> "pd.DataFrame":
        """
        Return the FIFO-matched roundtrip trade log as a Pandas DataFrame.

        Columns: asset_id, entry_side, entry_ts, exit_ts,
                 qty, entry_price, exit_price, pnl.
        """
        buf = self._inner.trades_ipc()
        reader = pa.ipc.open_stream(pa.BufferReader(bytes(buf)))
        return reader.read_all().to_pandas()

    # ── Zero-copy Arrow IPC → Polars ─────────────────────────────────────────
    def equity_pl(self) -> "pl.DataFrame":
        """Return the equity curve as a Polars DataFrame (zero-copy IPC stream)."""
        import polars as pl
        buf = bytes(self._inner.equity_curve_ipc())
        return pl.read_ipc_stream(io.BytesIO(buf))

    def trades_pl(self) -> "pl.DataFrame":
        """Return the roundtrip trade log as a Polars DataFrame (zero-copy IPC stream)."""
        import polars as pl
        buf = bytes(self._inner.trades_ipc())
        return pl.read_ipc_stream(io.BytesIO(buf))

    def __repr__(self) -> str:
        return repr(self._inner)
