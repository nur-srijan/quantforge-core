"""
Python-level tests for backtest performance metrics.

Tests the Rust-computed Sharpe ratio, Max Drawdown, CAGR, Win Rate,
and Profit Factor via the Python bindings layer.
"""

import math
import pytest
from core_engine import Backtest, Strategy


# ── Synthetic strategy helpers ─────────────────────────────────────────────────

class BuyHoldFlat(Strategy):
    """Buys once on the first bar and holds. Generates no active signals."""
    def __init__(self):
        self._bought = False

    def on_bar(self, bar, portfolio, orders):
        if not self._bought and portfolio.cash > 0:
            orders.buy(asset_id=bar.asset_id, qty=1.0)
            self._bought = True


class AlwaysBuy(Strategy):
    """Buys every bar — generates many roundtrip trades."""
    def on_bar(self, bar, portfolio, orders):
        orders.buy(asset_id=bar.asset_id, qty=0.01)


class AlternateBuySell(Strategy):
    """Alternates buy / sell every bar — creates many roundtrips with defined PnL."""
    def __init__(self):
        self._tick = 0

    def on_bar(self, bar, portfolio, orders):
        if self._tick % 2 == 0:
            orders.buy(asset_id=bar.asset_id, qty=1.0)
        else:
            orders.sell(asset_id=bar.asset_id, qty=1.0)
        self._tick += 1


@pytest.fixture(scope="module")
def small_result():
    """100-bar backtest with alternating buy/sell — produces active roundtrips."""
    import tempfile, os, struct
    import pyarrow as pa
    import pyarrow.parquet as pq

    # Build a simple 100-bar Parquet in a temp file
    n = 100
    NS_PER_DAY = 24 * 3600 * 1_000_000_000
    timestamps = [i * 60_000_000_000 + j * NS_PER_DAY for j in range(2) for i in range(50)]
    timestamps.sort()

    prices = [100.0 + i * 0.1 for i in range(n)]
    table = pa.table({
        "timestamp": pa.array(timestamps[:n], type=pa.int64()),
        "open":   pa.array(prices, type=pa.float64()),
        "high":   pa.array([p + 0.5 for p in prices], type=pa.float64()),
        "low":    pa.array([p - 0.5 for p in prices], type=pa.float64()),
        "close":  pa.array(prices, type=pa.float64()),
        "volume": pa.array([1000] * n, type=pa.int64()),
    })

    with tempfile.NamedTemporaryFile(suffix=".parquet", delete=False) as f:
        path = f.name
    pq.write_table(table, path)

    bt = Backtest(data=path, asset_id=1, initial_cash=100_000.0)
    result = bt.run(strategy=AlternateBuySell())
    os.unlink(path)
    return result


class TestBasicMetricsPresent:
    """All metric attributes must exist and be finite floats."""

    def test_sharpe_ratio_is_float(self, small_result):
        assert isinstance(small_result.sharpe_ratio, float)
        assert math.isfinite(small_result.sharpe_ratio)

    def test_max_drawdown_nonpositive(self, small_result):
        assert small_result.max_drawdown <= 0.0

    def test_cagr_is_float(self, small_result):
        assert isinstance(small_result.cagr, float)

    def test_win_rate_bounded(self, small_result):
        assert 0.0 <= small_result.win_rate <= 1.0

    def test_profit_factor_nonnegative(self, small_result):
        pf = small_result.profit_factor
        assert pf >= 0.0 or pf == float("inf")


class TestRoundtripCounts:
    """total_roundtrips must be consistent with the trade count."""

    def test_roundtrips_positive(self, small_result):
        # AlternateBuySell submits 50 buys and 50 sells → should have roundtrips
        assert small_result.total_roundtrips > 0

    def test_roundtrips_leq_fills(self, small_result):
        # Can't have more roundtrips than fills (two fills = one roundtrip minimum)
        assert small_result.total_roundtrips <= small_result.total_trades


class TestMetricSemantics:
    """Sanity-check metric values against known expected ranges."""

    def test_flat_equity_zero_sharpe(self, tmp_path):
        """With no trades the equity is flat → zero Sharpe."""
        import pyarrow as pa, pyarrow.parquet as pq
        n = 500
        NS_PER_DAY = 24 * 3600 * 1_000_000_000
        ts = [i * NS_PER_DAY + j * 60_000_000_000 for i in range(10) for j in range(50)]
        ts = sorted(ts[:n])
        table = pa.table({
            "timestamp": pa.array(ts, type=pa.int64()),
            "open":   pa.array([100.0] * n, type=pa.float64()),
            "high":   pa.array([100.0] * n, type=pa.float64()),
            "low":    pa.array([100.0] * n, type=pa.float64()),
            "close":  pa.array([100.0] * n, type=pa.float64()),
            "volume": pa.array([1000] * n, type=pa.int64()),
        })
        path = tmp_path / "flat.parquet"
        pq.write_table(table, str(path))

        class DoNothing(Strategy):
            def on_bar(self, bar, portfolio, orders): pass

        bt = Backtest(data=str(path), asset_id=1, initial_cash=100_000.0)
        result = bt.run(strategy=DoNothing())
        assert result.sharpe_ratio == 0.0
        assert result.max_drawdown == 0.0
        assert result.win_rate == 0.0
