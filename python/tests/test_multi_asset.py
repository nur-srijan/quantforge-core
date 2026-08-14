"""
Python integration tests for Sprint 5: multi-asset backtesting (F2).

Tests:
- Backtest accepts list[tuple[str,int]] for multi-asset data
- on_bars receives all bars at the same timestamp
- portfolio.positions() returns dicts for all open positions
- portfolio.position(asset_id) returns dict for a specific asset
- On-bar and on-bars strategies both work (backward compat)
"""

from __future__ import annotations

import math
import os
import sys
import tempfile
import time

import pytest

# Add project root to path
sys.path.insert(0, os.path.join(os.path.dirname(__file__), "..", "..", ".."))

from core_engine import Backtest, Strategy


# ── Fixtures ────────────────────────────────────────────────────────────────────

def make_parquet(path: str, asset_id: int, n_bars: int = 100, base_price: float = 100.0) -> str:
    """Write a simple OHLCV Parquet file and return its path."""
    pa = pytest.importorskip("pyarrow")
    pq = pytest.importorskip("pyarrow.parquet")

    import random
    rng = random.Random(42 + asset_id)
    price = base_price
    rows = []
    for i in range(n_bars):
        price *= 1.0 + rng.gauss(0, 0.005)
        rows.append({
            "timestamp": i * 60_000_000_000,
            "open": float(price),
            "high": float(price * 1.002),
            "low": float(price * 0.998),
            "close": float(price),
            "volume": 1000,
        })

    table = pa.table({
        "timestamp": pa.array([r["timestamp"] for r in rows], type=pa.int64()),
        "open":      pa.array([r["open"] for r in rows],      type=pa.float64()),
        "high":      pa.array([r["high"] for r in rows],      type=pa.float64()),
        "low":       pa.array([r["low"]  for r in rows],      type=pa.float64()),
        "close":     pa.array([r["close"] for r in rows],     type=pa.float64()),
        "volume":    pa.array([r["volume"] for r in rows],    type=pa.int64()),
    })
    pq.write_table(table, path)
    return path


@pytest.fixture(scope="module")
def two_asset_parquets():
    """Create two temporary Parquet files for the test module."""
    with tempfile.TemporaryDirectory() as tmpdir:
        p1 = os.path.join(tmpdir, "asset1.parquet")
        p2 = os.path.join(tmpdir, "asset2.parquet")
        make_parquet(p1, asset_id=1, n_bars=100, base_price=100.0)
        make_parquet(p2, asset_id=2, n_bars=100, base_price=200.0)
        yield p1, p2


@pytest.fixture(scope="module")
def single_asset_parquet():
    """Create a single temporary Parquet file."""
    with tempfile.TemporaryDirectory() as tmpdir:
        p = os.path.join(tmpdir, "asset1.parquet")
        make_parquet(p, asset_id=1, n_bars=100)
        yield p


# ── Strategy helpers ─────────────────────────────────────────────────────────────

class RecordBatchStrategy(Strategy):
    """Records each on_bars call: (timestamp, list of asset_ids)."""

    def __init__(self):
        self.calls = []

    def on_bars(self, bars, portfolio, orders):
        self.calls.append((bars[0].timestamp, sorted(b.asset_id for b in bars)))


class BuyFirstBatchStrategy(Strategy):
    """Buys 1 unit of every asset in the first on_bars call, then holds."""

    def __init__(self):
        self._done = False

    def on_bars(self, bars, portfolio, orders):
        if not self._done:
            for bar in bars:
                orders.buy(asset_id=bar.asset_id, qty=1.0)
            self._done = True


class BuyOnBarStrategy(Strategy):
    """Single-asset strategy using the on_bar API — backward compat test."""

    def __init__(self, asset_id: int = 1):
        self.asset_id = asset_id
        self._done = False

    def on_bar(self, bar, portfolio, orders):
        if bar.asset_id == self.asset_id and not self._done:
            orders.buy(asset_id=self.asset_id, qty=1.0)
            self._done = True


# ── Tests ────────────────────────────────────────────────────────────────────────

class TestMultiAssetBacktest:

    def test_backtest_accepts_list_of_tuples(self, two_asset_parquets):
        """Backtest(data=[(path1, 1), (path2, 2)]) should load without error."""
        p1, p2 = two_asset_parquets
        bt = Backtest(data=[(p1, 1), (p2, 2)], initial_cash=100_000.0)
        assert bt.event_count == 200  # 100 bars × 2 assets

    def test_event_count_multi_asset(self, two_asset_parquets):
        """event_count should equal sum of bars across all assets."""
        p1, p2 = two_asset_parquets
        bt = Backtest(data=[(p1, 1), (p2, 2)], initial_cash=100_000.0)
        assert bt.event_count == 200

    def test_on_bars_called_once_per_timestamp(self, two_asset_parquets):
        """on_bars should be called once per timestamp, not once per bar."""
        p1, p2 = two_asset_parquets
        bt = Backtest(data=[(p1, 1), (p2, 2)], initial_cash=100_000.0)
        strategy = RecordBatchStrategy()
        result = bt.run(strategy=strategy)

        # 200 bars, 100 timestamps (one per minute), each with 2 assets
        assert result.bars_processed == 200
        assert len(strategy.calls) == 100, f"Expected 100 on_bars calls, got {len(strategy.calls)}"

    def test_on_bars_batch_contains_both_assets(self, two_asset_parquets):
        """Each on_bars call should receive bars for both assets."""
        p1, p2 = two_asset_parquets
        bt = Backtest(data=[(p1, 1), (p2, 2)], initial_cash=100_000.0)
        strategy = RecordBatchStrategy()
        bt.run(strategy=strategy)

        for ts, asset_ids in strategy.calls:
            assert asset_ids == [1, 2], f"At ts={ts}: expected [1,2], got {asset_ids}"

    def test_portfolio_positions_after_buy(self, two_asset_parquets):
        """After buying both assets, portfolio.positions() should show 2 open positions."""
        p1, p2 = two_asset_parquets

        positions_at_close: list[list[dict]] = []

        class SnapshotLast(Strategy):
            def on_bars(self, bars, portfolio, orders):
                # Capture the last snapshot every call
                positions_at_close.clear()
                positions_at_close.append(portfolio.positions())
                # Buy on first bar
                if not positions_at_close[0]:  # no positions yet → first call
                    for bar in bars:
                        orders.buy(asset_id=bar.asset_id, qty=1.0)

        bt = Backtest(data=[(p1, 1), (p2, 2)], initial_cash=100_000.0)
        bt.run(strategy=SnapshotLast())

        # The final snapshot should have positions (after buys were filled)
        # Note: orders at t=0 fill at t=1 → positions present from t=1 onwards
        # positions_at_close is the last call's snapshot
        final_positions = positions_at_close[-1] if positions_at_close else []
        assert len(final_positions) == 2, f"Expected 2 positions, got {len(final_positions)}"
        asset_ids = {p["asset_id"] for p in final_positions}
        assert asset_ids == {1, 2}

    def test_portfolio_position_single_asset_query(self, two_asset_parquets):
        """portfolio.position(asset_id) should return a dict for held assets."""
        p1, p2 = two_asset_parquets

        pos_snapshots: list[dict | None] = []

        class SnapshotPosition(Strategy):
            def __init__(self):
                self._bought = False

            def on_bars(self, bars, portfolio, orders):
                if not self._bought:
                    for bar in bars:
                        orders.buy(asset_id=bar.asset_id, qty=1.0)
                    self._bought = True
                pos = portfolio.position(1)
                pos_snapshots.append(pos)

        bt = Backtest(data=[(p1, 1), (p2, 2)], initial_cash=100_000.0)
        bt.run(strategy=SnapshotPosition())

        # First call has no position (order submitted but not yet filled)
        # From second call onwards, position should be present
        non_null = [p for p in pos_snapshots if p is not None]
        assert len(non_null) > 0, "position(1) should return a dict after buying"
        assert "qty" in non_null[0]
        assert "avg_entry_price" in non_null[0]
        assert "unrealised_pnl" in non_null[0]

    def test_backward_compat_on_bar_in_multi_asset(self, two_asset_parquets):
        """Strategies using on_bar still work in multi-asset mode via default delegation."""
        p1, p2 = two_asset_parquets
        bt = Backtest(data=[(p1, 1), (p2, 2)], initial_cash=100_000.0)
        result = bt.run(strategy=BuyOnBarStrategy(asset_id=1))

        # Should process all 200 bars without error
        assert result.bars_processed == 200
        # Should have at least 1 trade (buy on asset 1)
        assert result.total_trades >= 1

    def test_single_asset_str_backward_compat(self, single_asset_parquet):
        """Single-asset Backtest(data=str) still works as before."""
        bt = Backtest(data=single_asset_parquet, asset_id=1, initial_cash=100_000.0)
        result = bt.run(strategy=BuyOnBarStrategy(asset_id=1))
        assert result.bars_processed == 100
        assert result.total_trades >= 1

    def test_stop_orders_available(self, single_asset_parquet):
        """buy_stop and sell_stop should be callable via PyOrderRequest."""

        class StopOrderStrategy(Strategy):
            def __init__(self):
                self._submitted = False

            def on_bar(self, bar, portfolio, orders):
                if not self._submitted:
                    # Place a stop-buy well above current price (won't fill in test)
                    orders.buy_stop(asset_id=1, qty=1.0, stop_price=bar.close * 2.0)
                    # Place a stop-sell well below current price (won't fill)
                    orders.sell_stop(asset_id=1, qty=1.0, stop_price=bar.close * 0.5)
                    self._submitted = True

        bt = Backtest(data=single_asset_parquet, asset_id=1, initial_cash=100_000.0)
        result = bt.run(strategy=StopOrderStrategy())
        # Just checking it doesn't crash
        assert result.bars_processed == 100
