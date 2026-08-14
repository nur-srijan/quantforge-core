"""
SMA parameter optimization example — Sprint 5 demo.

Demonstrates parallel grid search over SMA fast/slow periods using
the Optimizer class. Runs N backtests in parallel via Rayon.

Usage:
    python python/examples/optimize_sma.py [path_to_ohlcv.parquet]
    python python/examples/optimize_sma.py --demo   # uses synthetic data
"""

from __future__ import annotations

import sys
import time
from pathlib import Path


class SMACross:
    """
    SMA crossover strategy — parameterized for optimization.

    Args:
        asset_id: Asset to trade.
        fast:     Fast SMA period.
        slow:     Slow SMA period.
        qty:      Units per trade.
    """

    def __init__(
        self,
        asset_id: int = 1,
        fast: float = 10,  # float for Rust f64 compatibility
        slow: float = 30,
        qty: float = 1.0,
    ) -> None:
        self.asset_id = int(asset_id)
        self.fast = int(fast)
        self.slow = int(slow)
        self.qty = qty
        self._closes: list[float] = []
        self._prev_fast_above: bool | None = None

    def on_bar(self, bar, portfolio, orders) -> None:
        if bar.asset_id != self.asset_id:
            return

        self._closes.append(bar.close)
        if len(self._closes) > self.slow + 1:
            self._closes.pop(0)

        if len(self._closes) < self.slow:
            return

        fast_sma = sum(self._closes[-self.fast:]) / self.fast
        slow_sma = sum(self._closes[-self.slow:]) / self.slow
        fast_above = fast_sma > slow_sma

        if self._prev_fast_above is not None:
            if fast_above and not self._prev_fast_above:
                orders.buy(asset_id=self.asset_id, qty=self.qty)
            elif not fast_above and self._prev_fast_above:
                orders.sell(asset_id=self.asset_id, qty=self.qty)

        self._prev_fast_above = fast_above


def make_demo_parquet(path: str, n_bars: int = 1000) -> None:
    """Generate a synthetic OHLCV Parquet file with a trending price."""
    try:
        import pyarrow as pa
        import pyarrow.parquet as pq
    except ImportError:
        print("pyarrow required for demo data generation")
        sys.exit(1)

    import random
    rng = random.Random(0)
    price = 100.0
    timestamps, opens, highs, lows, closes, volumes = [], [], [], [], [], []

    for i in range(n_bars):
        # Add some trend + noise for interesting crossovers
        drift = 0.0001 if i < n_bars // 2 else -0.0001
        price *= 1.0 + drift + rng.gauss(0, 0.008)
        price = max(price, 1.0)
        timestamps.append(i * 60_000_000_000)
        opens.append(float(price))
        highs.append(float(price * 1.005))
        lows.append(float(price * 0.995))
        closes.append(float(price))
        volumes.append(1000)

    table = pa.table({
        "timestamp": pa.array(timestamps, type=pa.int64()),
        "open": pa.array(opens, type=pa.float64()),
        "high": pa.array(highs, type=pa.float64()),
        "low": pa.array(lows, type=pa.float64()),
        "close": pa.array(closes, type=pa.float64()),
        "volume": pa.array(volumes, type=pa.int64()),
    })
    pq.write_table(table, path)


def main() -> None:
    demo_mode = "--demo" in sys.argv or len(sys.argv) == 1

    if demo_mode:
        data_path = "/tmp/ohlcv_optimize_demo.parquet"
        print("Generating synthetic demo data (1,000 bars)...")
        make_demo_parquet(data_path, n_bars=1000)
    else:
        data_path = sys.argv[1]

    sys.path.insert(0, str(Path(__file__).parent.parent.parent))
    from core_engine import Backtest, Optimizer

    print(f"Loading: {data_path}")
    bt = Backtest(
        data=data_path,
        asset_id=1,
        initial_cash=100_000.0,
        commission_bps=1,
        slippage_bps=1,
    )
    print(f"Loaded {bt.event_count:,} bars\n")

    opt = Optimizer(bt)

    # Grid search: 4 × 4 = 16 combinations
    params = {
        "fast": [5.0, 10.0, 15.0, 20.0],
        "slow": [30.0, 50.0, 75.0, 100.0],
    }
    n_combos = len(params["fast"]) * len(params["slow"])
    print(f"Running grid search: {n_combos} parameter combinations (parallel)...")

    t0 = time.perf_counter()
    results = opt.grid_search(
        strategy_class=SMACross,
        params=params,
        rank_by="sharpe_ratio",
    )
    elapsed_s = time.perf_counter() - t0

    print(f"Completed {len(results)} runs in {elapsed_s:.2f}s ({elapsed_s/len(results)*1000:.0f}ms/run avg)\n")
    print("─" * 70)
    print(f"{'Rank':>4}  {'fast':>6}  {'slow':>6}  {'Sharpe':>8}  {'MaxDD':>8}  {'CAGR':>8}  {'WinRate':>8}")
    print("─" * 70)

    for rank, r in enumerate(results[:10], 1):
        p = r["params"]
        print(
            f"{rank:>4}  {int(p['fast']):>6}  {int(p['slow']):>6}  "
            f"{r['sharpe_ratio']:>8.3f}  {r['max_drawdown']*100:>8.2f}%  "
            f"{r['cagr']*100:>7.2f}%  {r['win_rate']*100:>7.1f}%"
        )

    print("─" * 70)
    if results:
        best = results[0]
        print(f"\nBest: fast={int(best['params']['fast'])}, slow={int(best['params']['slow'])} "
              f"→ Sharpe={best['sharpe_ratio']:.3f}, CAGR={best['cagr']*100:.2f}%")


if __name__ == "__main__":
    main()
