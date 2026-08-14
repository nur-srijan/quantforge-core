"""
core_engine — High-speed Rust backtesting engine.

The compiled Rust extension is in ``_core``. This package re-exports the
public API so users write:

    from core_engine import Backtest, Strategy, Optimizer

Sprint 5 adds:
    - Multi-asset backtesting: Backtest(data=[("aapl.parquet", 1), ("btc.parquet", 2)])
    - Strategy.on_bars() for multi-asset strategies (sees all assets at each timestamp)
    - portfolio.position(asset_id) and portfolio.positions() for multi-asset queries
    - Stop orders: orders.buy_stop() / orders.sell_stop()
    - Parallel parameter optimization: Optimizer(bt).grid_search(SMACross, params={...})
    - CLI: ``core-engine optimize config.yaml``
"""

from __future__ import annotations

from ._core import (
    Backtest as _RustBacktest,
    PyBacktestResult,
    PyBar,
    PyOptimizer,
    PyOrderRequest,
    PyPortfolio,
)
from .optimizer import Optimizer
from .result import BacktestResult
from .strategy import Strategy


class Backtest:
    """
    Entry point for running a backtest.

    Wraps the underlying Rust Backtest class and returns a :class:`BacktestResult`
    with DataFrame helpers instead of the raw ``PyBacktestResult``.

    Single-asset example::

        bt = Backtest(data="ohlcv_1m.parquet", asset_id=1, initial_cash=100_000.0)
        result = bt.run(strategy=MyStrategy())
        df = result.equity_df()

    Multi-asset example::

        bt = Backtest(
            data=[("aapl.parquet", 1), ("btc.parquet", 2)],
            initial_cash=100_000.0,
        )
        result = bt.run(strategy=MyPairsStrategy())

    Args:
        data:           Either a ``str`` path to a single Parquet file, or a
                        ``list[tuple[str, int]]`` of ``(path, asset_id)`` pairs for
                        multi-asset backtesting.
        asset_id:       Asset ID to tag bars with. Only used when ``data`` is a ``str``.
        initial_cash:   Starting portfolio value in USD.
        commission_bps: Commission in basis points (1 bps = 0.01%), applied to notional.
        slippage_bps:   Slippage in basis points applied to the fill price.
    """

    def __init__(
        self,
        data: "str | list[tuple[str, int]]",
        asset_id: int = 1,
        initial_cash: float = 100_000.0,
        commission_bps: int = 1,
        slippage_bps: int = 1,
    ) -> None:
        self._inner = _RustBacktest(
            data=data,
            asset_id=asset_id,
            initial_cash=initial_cash,
            commission_bps=commission_bps,
            slippage_bps=slippage_bps,
        )

    def run(self, strategy: Strategy) -> BacktestResult:
        """Run the backtest and return a :class:`BacktestResult`."""
        raw = self._inner.run(strategy=strategy)
        return BacktestResult(raw)

    @property
    def event_count(self) -> int:
        """Number of bars (events) loaded from the Parquet file(s)."""
        return self._inner.event_count


__all__ = [
    "Backtest",
    "BacktestResult",
    "Optimizer",
    "Strategy",
    "PyBacktestResult",
    "PyBar",
    "PyOptimizer",
    "PyOrderRequest",
    "PyPortfolio",
]
