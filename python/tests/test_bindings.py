"""
Python integration tests for the core_engine PyO3 bindings.

Run with:
    python -m pytest python/tests/ -v
"""

import pytest
from core_engine import Backtest, Strategy

# ── Helpers ──────────────────────────────────────────────────────────────────

def synthetic_parquet(tmp_path, n_bars: int = 100) -> str:
    """Generate a synthetic n-bar OHLCV Parquet file using pyarrow."""
    import pyarrow as pa
    import pyarrow.parquet as pq

    timestamps = [i * 60_000_000_000 for i in range(n_bars)]  # 1-min in ns
    price_base = 100.0

    # Rising then falling prices to guarantee at least one SMA crossover
    closes = [
        price_base + i * 0.5 if i < n_bars // 2
        else price_base + (n_bars // 2) * 0.5 - (i - n_bars // 2) * 0.5
        for i in range(n_bars)
    ]

    table = pa.table({
        "timestamp": pa.array(timestamps, type=pa.int64()),
        "open":  pa.array(closes, type=pa.float64()),
        "high":  pa.array(closes, type=pa.float64()),
        "low":   pa.array(closes, type=pa.float64()),
        "close": pa.array(closes, type=pa.float64()),
        "volume": pa.array([1000] * n_bars, type=pa.int64()),
    })

    path = str(tmp_path / "test_data.parquet")
    pq.write_table(table, path)
    return path


class SMAStrategy(Strategy):
    """Minimal SMA crossover strategy for testing."""

    def __init__(self, fast: int = 5, slow: int = 20):
        self.fast, self.slow = fast, slow
        self._closes: list[float] = []
        self._prev_fast_above: bool | None = None

    def on_bar(self, bar, portfolio, orders):
        self._closes.append(bar.close)
        if len(self._closes) < self.slow:
            return
        fast_sma = sum(self._closes[-self.fast:]) / self.fast
        slow_sma = sum(self._closes[-self.slow:]) / self.slow
        fast_above = fast_sma > slow_sma
        if self._prev_fast_above is not None:
            if fast_above and not self._prev_fast_above:
                orders.buy(asset_id=bar.asset_id, qty=1.0)
            elif not fast_above and self._prev_fast_above:
                orders.sell(asset_id=bar.asset_id, qty=1.0)
        self._prev_fast_above = fast_above


class NoOpStrategy(Strategy):
    """Strategy that never submits any orders — for baseline tests."""
    def on_bar(self, bar, portfolio, orders):
        pass


# ── Tests ─────────────────────────────────────────────────────────────────────

def test_import():
    """The extension module can be imported and classes are accessible."""
    from core_engine import Backtest, Strategy, PyBar, PyPortfolio, PyOrderRequest
    assert Backtest is not None
    assert Strategy is not None


def test_backtest_file_not_found():
    """Backtest raises FileNotFoundError for a non-existent path."""
    with pytest.raises(FileNotFoundError):
        Backtest(data="/tmp/__nonexistent__.parquet")


def test_no_trades_equity_equals_initial_cash(tmp_path):
    """With a no-op strategy, final equity should equal initial cash."""
    path = synthetic_parquet(tmp_path, n_bars=10)
    bt = Backtest(data=path, asset_id=1, initial_cash=50_000.0)
    result = bt.run(strategy=NoOpStrategy())
    assert result.total_trades == 0
    assert abs(result.final_equity - 50_000.0) < 0.01
    assert abs(result.pnl) < 0.01


def test_bars_processed_count(tmp_path):
    """bars_processed must equal the number of rows in the Parquet file."""
    n = 100
    path = synthetic_parquet(tmp_path, n_bars=n)
    bt = Backtest(data=path, asset_id=1)
    result = bt.run(strategy=NoOpStrategy())
    assert result.bars_processed == n


def test_at_least_one_trade_executed(tmp_path):
    """SMA strategy should produce at least one trade on a 100-bar trending series."""
    path = synthetic_parquet(tmp_path, n_bars=100)
    bt = Backtest(data=path, asset_id=1)
    result = bt.run(strategy=SMAStrategy(fast=5, slow=20))
    assert result.total_trades > 0, (
        f"Expected trades but got 0. bars={result.bars_processed}"
    )


def test_equity_curve_length(tmp_path):
    """equity_curve() should have exactly bars_processed entries."""
    n = 100
    path = synthetic_parquet(tmp_path, n_bars=n)
    bt = Backtest(data=path, asset_id=1)
    result = bt.run(strategy=NoOpStrategy())
    curve = result.equity_curve()
    assert len(curve) == n
    # Each entry is (timestamp_ns: int, equity: float)
    ts, eq = curve[0]
    assert isinstance(ts, int)
    assert isinstance(eq, float)


def test_equity_curve_values_positive(tmp_path):
    """All equity values in the curve should be positive (no catastrophic loss)."""
    path = synthetic_parquet(tmp_path, n_bars=100)
    bt = Backtest(data=path, asset_id=1, initial_cash=100_000.0)
    result = bt.run(strategy=SMAStrategy(fast=5, slow=20))
    curve = result.equity_curve()
    assert all(eq > 0 for _, eq in curve), "Equity went negative — check cost model"


def test_trade_log_structure(tmp_path):
    """trades() should return a list of dicts with the expected keys."""
    path = synthetic_parquet(tmp_path, n_bars=100)
    bt = Backtest(data=path, asset_id=1)
    result = bt.run(strategy=SMAStrategy(fast=5, slow=20))
    trades = result.trades()
    if trades:
        expected_keys = {"timestamp", "asset_id", "side", "price", "qty", "commission"}
        assert set(trades[0].keys()) == expected_keys


def test_result_repr(tmp_path):
    """BacktestResult should have a useful __repr__."""
    path = synthetic_parquet(tmp_path, n_bars=10)
    bt = Backtest(data=path, asset_id=1)
    result = bt.run(strategy=NoOpStrategy())
    r = repr(result)
    assert "BacktestResult" in r
    assert "bars=" in r


def test_bar_fields_accessible(tmp_path):
    """PyBar should expose all OHLCV fields as Python floats/ints."""
    received: list = []

    class CapturingStrategy(Strategy):
        def on_bar(self, bar, portfolio, orders):
            received.append(bar)

    path = synthetic_parquet(tmp_path, n_bars=5)
    Backtest(data=path, asset_id=1).run(strategy=CapturingStrategy())

    assert len(received) == 5
    bar = received[0]
    assert hasattr(bar, "timestamp")
    assert hasattr(bar, "asset_id")
    assert hasattr(bar, "open")
    assert hasattr(bar, "high")
    assert hasattr(bar, "low")
    assert hasattr(bar, "close")
    assert hasattr(bar, "volume")
    assert isinstance(bar.close, float)
    assert isinstance(bar.timestamp, int)


def test_portfolio_accessible_in_callback(tmp_path):
    """PyPortfolio should expose cash and equity to the Python strategy."""
    cash_values: list[float] = []

    class CashInspector(Strategy):
        def on_bar(self, bar, portfolio, orders):
            cash_values.append(portfolio.cash)

    path = synthetic_parquet(tmp_path, n_bars=5)
    bt = Backtest(data=path, asset_id=1, initial_cash=100_000.0)
    bt.run(strategy=CashInspector())

    # Before any trades, cash should equal initial_cash
    assert abs(cash_values[0] - 100_000.0) < 0.01


def test_order_submission_affects_position(tmp_path):
    """Buying 1 unit should result in the position showing up in the next bar."""
    bought_bar: list[int] = []
    position_qtys: list[float] = []

    class OneShotBuyer(Strategy):
        def __init__(self):
            self.bought = False

        def on_bar(self, bar, portfolio, orders):
            position_qtys.append(portfolio.position_qty(bar.asset_id))
            if not self.bought and len(position_qtys) > 1:
                orders.buy(asset_id=bar.asset_id, qty=1.0)
                self.bought = True
                bought_bar.append(len(position_qtys))

    path = synthetic_parquet(tmp_path, n_bars=20)
    bt = Backtest(data=path, asset_id=1)
    bt.run(strategy=OneShotBuyer())

    # After the buy bar, the following bar should show qty ~1.0
    if bought_bar:
        bar_idx = bought_bar[0]  # bar index when buy was submitted
        if bar_idx + 1 < len(position_qtys):
            assert abs(position_qtys[bar_idx + 1] - 1.0) < 0.001, (
                f"Expected qty≈1.0 after buy, got {position_qtys[bar_idx+1]}"
            )
