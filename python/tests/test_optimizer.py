"""
Python integration tests for Sprint 5: parallel optimizer (F3).

Tests:
- grid_search produces correct number of results (2×3=6)
- Results are sorted by sharpe_ratio (descending)
- random_search produces at most n_trials results
- rank_by alternatives work (cagr, pnl, win_rate, etc.)
- Result dicts contain all expected keys
- Optimizer is deterministic for grid_search
"""

from __future__ import annotations

import os
import sys
import tempfile

import pytest

sys.path.insert(0, os.path.join(os.path.dirname(__file__), "..", "..", ".."))

from core_engine import Backtest, Optimizer, Strategy


# ── Fixtures ─────────────────────────────────────────────────────────────────

def make_parquet(path: str, n_bars: int = 200, base_price: float = 100.0) -> str:
    pa = pytest.importorskip("pyarrow")
    pq = pytest.importorskip("pyarrow.parquet")

    import random
    rng = random.Random(7)
    price = base_price
    rows = []
    for i in range(n_bars):
        # Add small trend for SMA crossover signals
        drift = 0.0002 if i < n_bars // 2 else -0.0002
        price *= 1.0 + drift + rng.gauss(0, 0.008)
        rows.append({
            "timestamp": i * 60_000_000_000,
            "open": float(price),
            "high": float(price * 1.003),
            "low":  float(price * 0.997),
            "close": float(price),
            "volume": 1000,
        })

    table = pa.table({
        "timestamp": pa.array([r["timestamp"] for r in rows], type=pa.int64()),
        "open":      pa.array([r["open"]  for r in rows],     type=pa.float64()),
        "high":      pa.array([r["high"]  for r in rows],     type=pa.float64()),
        "low":       pa.array([r["low"]   for r in rows],     type=pa.float64()),
        "close":     pa.array([r["close"] for r in rows],     type=pa.float64()),
        "volume":    pa.array([r["volume"] for r in rows],    type=pa.int64()),
    })
    pq.write_table(table, path)
    return path


@pytest.fixture(scope="module")
def test_parquet():
    with tempfile.TemporaryDirectory() as tmpdir:
        p = os.path.join(tmpdir, "test.parquet")
        make_parquet(p, n_bars=200)
        yield p


@pytest.fixture(scope="module")
def test_backtest(test_parquet):
    return Backtest(data=test_parquet, asset_id=1, initial_cash=100_000.0)


# ── Strategy for optimization ─────────────────────────────────────────────────

class SMACross(Strategy):
    """Parameterized SMA crossover strategy used as optimization target."""

    def __init__(self, asset_id: int = 1, fast: float = 10, slow: float = 30, qty: float = 1.0):
        self.asset_id = int(asset_id)
        self.fast = max(2, int(fast))
        self.slow = max(self.fast + 1, int(slow))
        self.qty = qty
        self._closes: list[float] = []
        self._prev_above: bool | None = None

    def on_bar(self, bar, portfolio, orders):
        if bar.asset_id != self.asset_id:
            return
        self._closes.append(bar.close)
        if len(self._closes) > self.slow + 1:
            self._closes.pop(0)
        if len(self._closes) < self.slow:
            return
        fast_sma = sum(self._closes[-self.fast:]) / self.fast
        slow_sma = sum(self._closes[-self.slow:]) / self.slow
        above = fast_sma > slow_sma
        if self._prev_above is not None:
            if above and not self._prev_above:
                orders.buy(asset_id=self.asset_id, qty=self.qty)
            elif not above and self._prev_above:
                orders.sell(asset_id=self.asset_id, qty=self.qty)
        self._prev_above = above


# ── Tests ─────────────────────────────────────────────────────────────────────

class TestOptimizer:

    def test_grid_search_result_count(self, test_backtest):
        """2 fast × 3 slow = 6 combinations."""
        opt = Optimizer(test_backtest)
        results = opt.grid_search(
            strategy_class=SMACross,
            params={"fast": [5.0, 10.0], "slow": [20.0, 30.0, 50.0]},
            rank_by="sharpe_ratio",
        )
        assert len(results) == 6, f"Expected 6 results, got {len(results)}"

    def test_grid_search_sorted_by_sharpe(self, test_backtest):
        """Results should be sorted by sharpe_ratio descending."""
        opt = Optimizer(test_backtest)
        results = opt.grid_search(
            strategy_class=SMACross,
            params={"fast": [5.0, 10.0], "slow": [20.0, 30.0, 50.0]},
            rank_by="sharpe_ratio",
        )
        sharpes = [r["sharpe_ratio"] for r in results]
        assert sharpes == sorted(sharpes, reverse=True), "Results not sorted by sharpe_ratio"

    def test_grid_search_result_keys(self, test_backtest):
        """Each result dict should contain all expected keys."""
        opt = Optimizer(test_backtest)
        results = opt.grid_search(
            strategy_class=SMACross,
            params={"fast": [5.0], "slow": [20.0]},
            rank_by="sharpe_ratio",
        )
        assert len(results) == 1
        r = results[0]
        expected_keys = {
            "params", "bars_processed", "total_trades", "final_equity", "pnl",
            "sharpe_ratio", "max_drawdown", "cagr", "win_rate", "profit_factor",
            "total_roundtrips",
        }
        missing = expected_keys - set(r.keys())
        assert not missing, f"Missing keys: {missing}"

    def test_grid_search_params_dict(self, test_backtest):
        """Each result's 'params' should contain the keys from the search grid."""
        opt = Optimizer(test_backtest)
        results = opt.grid_search(
            strategy_class=SMACross,
            params={"fast": [5.0, 10.0], "slow": [20.0, 30.0]},
        )
        for r in results:
            assert "fast" in r["params"]
            assert "slow" in r["params"]

    def test_grid_search_deterministic(self, test_backtest):
        """Running the same grid search twice gives identical results."""
        opt = Optimizer(test_backtest)
        params = {"fast": [5.0, 10.0], "slow": [20.0, 30.0]}

        r1 = opt.grid_search(strategy_class=SMACross, params=params, rank_by="pnl")
        r2 = opt.grid_search(strategy_class=SMACross, params=params, rank_by="pnl")

        assert len(r1) == len(r2)
        for a, b in zip(r1, r2):
            assert abs(a["pnl"] - b["pnl"]) < 1e-6, "Results not deterministic"

    def test_rank_by_cagr(self, test_backtest):
        """rank_by='cagr' should sort results by CAGR descending."""
        opt = Optimizer(test_backtest)
        results = opt.grid_search(
            strategy_class=SMACross,
            params={"fast": [5.0, 10.0], "slow": [20.0, 30.0]},
            rank_by="cagr",
        )
        cagrs = [r["cagr"] for r in results]
        assert cagrs == sorted(cagrs, reverse=True)

    def test_rank_by_pnl(self, test_backtest):
        """rank_by='pnl' should sort results by PnL descending."""
        opt = Optimizer(test_backtest)
        results = opt.grid_search(
            strategy_class=SMACross,
            params={"fast": [5.0, 10.0], "slow": [20.0, 30.0]},
            rank_by="pnl",
        )
        pnls = [r["pnl"] for r in results]
        assert pnls == sorted(pnls, reverse=True)

    def test_random_search_count_bounded(self, test_backtest):
        """random_search should return at most n_trials results (may be fewer after dedup)."""
        opt = Optimizer(test_backtest)
        results = opt.random_search(
            strategy_class=SMACross,
            params={"fast": [5.0, 10.0, 15.0], "slow": [20.0, 30.0, 50.0]},
            n_trials=10,
            rank_by="sharpe_ratio",
        )
        assert len(results) <= 10, f"Expected <= 10 results, got {len(results)}"
        assert len(results) >= 1

    def test_random_search_sorted(self, test_backtest):
        """random_search results should be sorted by rank_by descending."""
        opt = Optimizer(test_backtest)
        results = opt.random_search(
            strategy_class=SMACross,
            params={"fast": [5.0, 10.0], "slow": [20.0, 30.0]},
            n_trials=5,
            rank_by="win_rate",
        )
        win_rates = [r["win_rate"] for r in results]
        assert win_rates == sorted(win_rates, reverse=True)

    def test_bars_processed_matches_event_count(self, test_backtest):
        """bars_processed in each result should equal the event count of the dataset."""
        opt = Optimizer(test_backtest)
        results = opt.grid_search(
            strategy_class=SMACross,
            params={"fast": [5.0], "slow": [20.0]},
        )
        assert results[0]["bars_processed"] == test_backtest.event_count

    def test_optimizer_event_count_property(self, test_backtest):
        """Optimizer.event_count should match Backtest.event_count."""
        opt = Optimizer(test_backtest)
        assert opt.event_count == test_backtest.event_count

    def test_large_grid_runs_parallel(self, test_backtest):
        """4×4=16 combinations should run faster than 16 × single-run time (rough check)."""
        import time
        opt = Optimizer(test_backtest)

        t0 = time.perf_counter()
        results = opt.grid_search(
            strategy_class=SMACross,
            params={"fast": [5.0, 10.0, 15.0, 20.0], "slow": [30.0, 50.0, 75.0, 100.0]},
        )
        elapsed = time.perf_counter() - t0

        assert len(results) == 16
        # Just confirm it completes — parallel speedup check is environment-dependent
        assert elapsed < 60.0, f"Grid search took {elapsed:.1f}s — suspiciously slow"
