"""
SMA Crossover strategy — Sprint 3 deliverable example.

Mirrors the target API from Mvp_idea.md:

    from core_engine import Backtest, Strategy

    bt = Backtest(data="data/ohlcv_1m.parquet", asset_id=1, initial_cash=100_000.0)
    result = bt.run(strategy=MovingAverageCross(fast=10, slow=30))
    print(result)
"""

import sys
import time
from pathlib import Path

from core_engine import Backtest, Strategy


class MovingAverageCross(Strategy):
    """Simple SMA crossover strategy.

    - Golden cross (fast > slow): submit a market buy for 1 unit.
    - Death cross (fast < slow): submit a market sell for 1 unit.
    """

    def __init__(self, asset_id: int = 1, fast: int = 10, slow: int = 30):
        assert fast < slow, "fast period must be less than slow period"
        self.asset_id = asset_id
        self.fast = fast
        self.slow = slow
        self._closes: list[float] = []
        self._prev_fast_above: bool | None = None

    def on_bar(self, bar, portfolio, orders):
        if bar.asset_id != self.asset_id:
            return

        self._closes.append(bar.close)
        # Keep only what we need — bounded memory
        if len(self._closes) > self.slow + 1:
            self._closes.pop(0)

        if len(self._closes) < self.slow:
            return  # Not enough history yet

        fast_sma = sum(self._closes[-self.fast :]) / self.fast
        slow_sma = sum(self._closes[-self.slow :]) / self.slow
        fast_above = fast_sma > slow_sma

        if self._prev_fast_above is not None:
            if fast_above and not self._prev_fast_above:
                orders.buy(asset_id=self.asset_id, qty=1.0)
            elif not fast_above and self._prev_fast_above:
                orders.sell(asset_id=self.asset_id, qty=1.0)

        self._prev_fast_above = fast_above


def main():
    data_path = sys.argv[1] if len(sys.argv) > 1 else str(
        Path(__file__).parent.parent.parent / "benches" / "data" / "ohlcv_1m.parquet"
    )

    print(f"Loading: {data_path}")
    bt = Backtest(
        data=data_path,
        asset_id=1,
        initial_cash=100_000.0,
        commission_bps=1,
        slippage_bps=1,
    )

    strategy = MovingAverageCross(asset_id=1, fast=10, slow=30)

    t0 = time.perf_counter()
    result = bt.run(strategy=strategy)
    elapsed_ms = (time.perf_counter() - t0) * 1000

    print("─" * 50)
    print(f"Bars processed : {result.bars_processed:>12,}")
    print(f"Total trades   : {result.total_trades:>12,}")
    print(f"Final equity   : {result.final_equity:>12,.4f}")
    print(f"PnL            : {result.pnl:>+12,.4f}")
    print(f"Backtest time  : {elapsed_ms:.1f} ms")
    print("─" * 50)

    curve = result.equity_curve()
    if curve:
        print(f"Equity curve   : {len(curve)} points  "
              f"(first={curve[0][1]:.2f}, last={curve[-1][1]:.2f})")

    trades = result.trades()
    if trades:
        print(f"\nFirst trade    : {trades[0]}")
        print(f"Last trade     : {trades[-1]}")


if __name__ == "__main__":
    main()
