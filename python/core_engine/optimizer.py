"""
Optimizer — Python wrapper around the Rust-powered parallel parameter optimizer.

Uses Rayon under the hood to run N independent backtests in parallel across all
available CPU cores. The GIL is released for the entire Rust compute phase.

Example usage
-------------

Grid search::

    from core_engine import Backtest, Optimizer
    from my_strategy import SMACross

    bt = Backtest(data="ohlcv_1m.parquet", asset_id=1, initial_cash=100_000.0)
    opt = Optimizer(bt)

    results = opt.grid_search(
        strategy_class=SMACross,
        params={
            "fast": [5, 10, 15, 20],
            "slow": [30, 50, 100],
        },
        rank_by="sharpe_ratio",
    )
    print(results[0])  # best parameter combination

Random search::

    results = opt.random_search(
        strategy_class=SMACross,
        params={
            "fast": [5, 10, 15, 20, 25],
            "slow": [20, 30, 50, 75, 100],
        },
        n_trials=30,
        rank_by="cagr",
    )

Result format
-------------

Each result is a dict with:

    {
        "params":         {"fast": 10, "slow": 50},   # parameter values used
        "sharpe_ratio":   1.234,
        "max_drawdown":  -0.15,
        "cagr":           0.23,
        "win_rate":       0.55,
        "profit_factor":  1.8,
        "total_roundtrips": 42,
        "final_equity":   115000.0,
        "pnl":             15000.0,
        "bars_processed": 1000000,
        "total_trades":   84,
    }
"""

from __future__ import annotations

from typing import TYPE_CHECKING

from ._core import PyOptimizer

if TYPE_CHECKING:
    from .result import BacktestResult


class Optimizer:
    """
    Parallel parameter optimizer for QuantForge strategies.

    Wraps the Rust :class:`PyOptimizer` which uses Rayon for work-stealing
    parallelism. CPU cores are used automatically.

    Args:
        backtest: A configured :class:`Backtest` instance (data already loaded).
    """

    def __init__(self, backtest) -> None:
        self._inner = PyOptimizer(backtest._inner)

    def grid_search(
        self,
        strategy_class: type,
        params: dict[str, list[float | int]],
        rank_by: str = "sharpe_ratio",
    ) -> list[dict]:
        """
        Exhaustive grid search over all combinations of ``params``.

        Args:
            strategy_class: A :class:`Strategy` subclass. Its ``__init__`` must accept
                            keyword arguments matching every key in ``params``.
            params: Mapping of parameter name → list of candidate values.
                    e.g. ``{"fast": [5, 10], "slow": [20, 50]}`` → 4 runs.
            rank_by: Metric to sort results by (descending). One of:
                     ``"sharpe_ratio"``, ``"cagr"``, ``"max_drawdown"``,
                     ``"win_rate"``, ``"profit_factor"``, ``"pnl"``, ``"final_equity"``.

        Returns:
            List of result dicts sorted best-first. Each dict contains ``"params"``
            (dict of param name → value) and all standard performance metrics.
        """
        # Convert int values to float for Rust (which expects f64)
        float_params = {k: [float(v) for v in vs] for k, vs in params.items()}
        return self._inner.grid_search(
            strategy_class=strategy_class,
            params=float_params,
            rank_by=rank_by,
        )

    def random_search(
        self,
        strategy_class: type,
        params: dict[str, list[float | int]],
        n_trials: int = 50,
        rank_by: str = "sharpe_ratio",
    ) -> list[dict]:
        """
        Random search over ``n_trials`` samples from ``params``.

        Args:
            strategy_class: A :class:`Strategy` subclass.
            params: Mapping of parameter name → list of candidate values to sample from.
            n_trials: Number of random combinations to evaluate.
            rank_by: Metric to sort results by.

        Returns:
            List of result dicts sorted best-first (up to ``n_trials`` entries,
            possibly fewer after deduplication).
        """
        float_params = {k: [float(v) for v in vs] for k, vs in params.items()}
        return self._inner.random_search(
            strategy_class=strategy_class,
            params=float_params,
            n_trials=n_trials,
            rank_by=rank_by,
        )

    @property
    def event_count(self) -> int:
        """Number of bars (events) in the loaded dataset."""
        return self._inner.event_count
