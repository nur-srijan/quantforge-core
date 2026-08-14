"""
Pairs trade strategy — multi-asset example for Sprint 5.

Demonstrates the `on_bars` API: the strategy sees **all** assets at the same
timestamp before submitting any orders.

Strategy logic (simplified statistical arbitrage):
  - Track the price spread between asset 1 (e.g. AAPL) and asset 2 (e.g. SPY).
  - Compute a rolling mean and std of the spread.
  - If spread > mean + z_entry * std  → sell asset 1, buy asset 2 (spread will narrow)
  - If spread < mean - z_entry * std  → buy asset 1, sell asset 2
  - Exit when spread reverts to mean ± z_exit * std.

Usage:
    python python/examples/pairs_trade.py asset1.parquet asset2.parquet

    # Or run with synthetic data (no file arguments needed for testing)
    python python/examples/pairs_trade.py --demo
"""

from __future__ import annotations

import math
import sys
import time
from collections import deque
from pathlib import Path


class PairsTrade:
    """
    Simple z-score pairs trade strategy using on_bars.

    Args:
        asset_id_1: ID of the first asset (long leg when spread is low).
        asset_id_2: ID of the second asset (short leg when spread is low).
        window:     Rolling window for spread mean/std calculation.
        z_entry:    Z-score threshold to enter a trade.
        z_exit:     Z-score threshold to exit (should be < z_entry).
        qty:        Number of units per leg.
    """

    def __init__(
        self,
        asset_id_1: int = 1,
        asset_id_2: int = 2,
        window: int = 60,
        z_entry: float = 2.0,
        z_exit: float = 0.5,
        qty: float = 1.0,
    ) -> None:
        self.asset_id_1 = asset_id_1
        self.asset_id_2 = asset_id_2
        self.window = window
        self.z_entry = z_entry
        self.z_exit = z_exit
        self.qty = qty

        self._spreads: deque[float] = deque(maxlen=window)
        # Position state: 1 = long spread (long 1, short 2), -1 = short spread, 0 = flat
        self._position: int = 0

    def on_bars(self, bars, portfolio, orders) -> None:
        """Called once per timestamp-batch with all bars at that timestamp."""
        # Build price map: asset_id → close price
        prices = {bar.asset_id: bar.close for bar in bars}

        p1 = prices.get(self.asset_id_1)
        p2 = prices.get(self.asset_id_2)

        if p1 is None or p2 is None:
            return  # Not all assets present at this timestamp — skip

        spread = p1 - p2
        self._spreads.append(spread)

        if len(self._spreads) < self.window:
            return  # Not enough history yet

        mean = sum(self._spreads) / len(self._spreads)
        variance = sum((s - mean) ** 2 for s in self._spreads) / len(self._spreads)
        std = math.sqrt(variance) if variance > 1e-10 else 0.0

        if std < 1e-10:
            return  # Constant spread — no signal

        z = (spread - mean) / std

        if self._position == 0:
            # No position — look for entry
            if z > self.z_entry:
                # Spread is high → sell 1, buy 2 (expect spread to fall)
                orders.sell(asset_id=self.asset_id_1, qty=self.qty)
                orders.buy(asset_id=self.asset_id_2, qty=self.qty)
                self._position = -1
            elif z < -self.z_entry:
                # Spread is low → buy 1, sell 2 (expect spread to rise)
                orders.buy(asset_id=self.asset_id_1, qty=self.qty)
                orders.sell(asset_id=self.asset_id_2, qty=self.qty)
                self._position = 1

        elif self._position == 1:
            # Long spread — exit when spread reverts toward mean
            if z > -self.z_exit:
                orders.sell(asset_id=self.asset_id_1, qty=self.qty)
                orders.buy(asset_id=self.asset_id_2, qty=self.qty)
                self._position = 0

        elif self._position == -1:
            # Short spread — exit when spread reverts toward mean
            if z < self.z_exit:
                orders.buy(asset_id=self.asset_id_1, qty=self.qty)
                orders.sell(asset_id=self.asset_id_2, qty=self.qty)
                self._position = 0


def make_demo_parquet(path: str, asset_id: int, n_bars: int = 500, seed_price: float = 100.0) -> None:
    """Generate a synthetic OHLCV Parquet file for demo purposes."""
    try:
        import pyarrow as pa
        import pyarrow.parquet as pq
    except ImportError:
        print("pyarrow required for demo data generation")
        sys.exit(1)

    import random
    rng = random.Random(42 + asset_id)
    price = seed_price
    timestamps, opens, highs, lows, closes, volumes = [], [], [], [], [], []

    for i in range(n_bars):
        price *= 1.0 + rng.gauss(0, 0.01)
        price = max(price, 1.0)
        timestamps.append(i * 60_000_000_000)  # 1-minute bars in ns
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
        # Generate synthetic data for demo
        path1 = "/tmp/asset1.parquet"
        path2 = "/tmp/asset2.parquet"
        print("Generating synthetic demo data...")
        make_demo_parquet(path1, asset_id=1, n_bars=500, seed_price=100.0)
        make_demo_parquet(path2, asset_id=2, n_bars=500, seed_price=102.0)
    else:
        path1 = sys.argv[1]
        path2 = sys.argv[2] if len(sys.argv) > 2 else sys.argv[1]

    sys.path.insert(0, str(Path(__file__).parent.parent.parent))
    from core_engine import Backtest

    print(f"Loading: {path1} (asset_id=1), {path2} (asset_id=2)")

    bt = Backtest(
        data=[(path1, 1), (path2, 2)],
        initial_cash=100_000.0,
        commission_bps=1,
        slippage_bps=1,
    )

    strategy = PairsTrade(
        asset_id_1=1,
        asset_id_2=2,
        window=30,
        z_entry=1.5,
        z_exit=0.3,
        qty=1.0,
    )

    t0 = time.perf_counter()
    result = bt.run(strategy=strategy)
    elapsed_ms = (time.perf_counter() - t0) * 1000

    print("─" * 50)
    print(f"Bars processed : {result.bars_processed:>12,}")
    print(f"Total trades   : {result.total_trades:>12,}")
    print(f"Roundtrips     : {result.total_roundtrips:>12,}")
    print(f"Final equity   : {result.final_equity:>12,.4f}")
    print(f"PnL            : {result.pnl:>+12,.4f}")
    print(f"Sharpe ratio   : {result.sharpe_ratio:>12.3f}")
    print(f"Max drawdown   : {result.max_drawdown*100:>11.2f}%")
    print(f"CAGR           : {result.cagr*100:>11.2f}%")
    print(f"Win rate       : {result.win_rate*100:>11.1f}%")
    print(f"Backtest time  : {elapsed_ms:.1f} ms")
    print("─" * 50)


if __name__ == "__main__":
    main()
