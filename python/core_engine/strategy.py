"""
Strategy base class — abstract interface for user-defined strategies.

Subclass this and implement `on_bar` (single-asset) or `on_bars` (multi-asset).
The engine will call `on_bars` once per timestamp-batch (all bars at the same
timestamp), after all pending orders from the previous batch have been filled.

## Single-asset example

    from core_engine import Strategy, PyBar, PyPortfolio, PyOrderRequest

    class BuyAndHold(Strategy):
        def __init__(self):
            self.bought = False

        def on_bar(self, bar: PyBar, portfolio: PyPortfolio, orders: PyOrderRequest) -> None:
            if not self.bought:
                orders.buy(asset_id=bar.asset_id, qty=1.0)
                self.bought = True

## Multi-asset example (pairs trade)

    class PairsTrade(Strategy):
        def on_bars(self, bars: list, portfolio: PyPortfolio, orders: PyOrderRequest) -> None:
            # bars contains one bar per asset at this timestamp
            prices = {bar.asset_id: bar.close for bar in bars}
            spread = prices.get(1, 0) - prices.get(2, 0)
            if spread > threshold:
                orders.sell(asset_id=1, qty=1.0)
                orders.buy(asset_id=2, qty=1.0)
"""

from abc import ABC, abstractmethod
from typing import TYPE_CHECKING

if TYPE_CHECKING:
    from ._core import PyBar, PyOrderRequest, PyPortfolio


class Strategy(ABC):
    """Abstract base class for all user strategies."""

    def on_bar(
        self,
        bar: "PyBar",
        portfolio: "PyPortfolio",
        orders: "PyOrderRequest",
    ) -> None:
        """
        Called once per OHLCV bar (single-asset mode).

        Override this for single-asset strategies. In multi-asset mode, prefer
        overriding `on_bars` instead to see all assets at the same timestamp.

        Args:
            bar:       The current bar (OHLCV + timestamp + asset_id).
            portfolio: Read-only snapshot of the current portfolio state.
            orders:    Order submission handle — call .buy(), .sell(), .buy_limit(), etc.
        """
        # Default no-op — override in single-asset strategies.

    def on_bars(
        self,
        bars: "list[PyBar]",
        portfolio: "PyPortfolio",
        orders: "PyOrderRequest",
    ) -> None:
        """
        Called once per timestamp-batch with all bars at that timestamp.

        Override this for multi-asset strategies. The default implementation
        calls `on_bar` for each bar individually, so single-asset strategies
        continue working without any changes.

        Args:
            bars:      All bars at the current timestamp (one per asset).
            portfolio: Read-only snapshot of the current portfolio state.
            orders:    Order submission handle — call .buy(), .sell(), etc.
        """
        for bar in bars:
            self.on_bar(bar, portfolio, orders)
