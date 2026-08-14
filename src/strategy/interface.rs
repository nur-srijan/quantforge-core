use std::collections::HashMap;

use crate::matching::engine::MatchingEngine;
use crate::models::event::Bar;
use crate::models::types::{AssetId, Price};
use crate::portfolio::account::Portfolio;

/// Trait that all user strategies must implement.
///
/// ## Single-asset strategies
/// Override only `on_bar`. The engine calls it once per bar, after all fills
/// from the previous tick have been applied to the portfolio.
///
/// ## Multi-asset strategies
/// Override `on_bars` instead. The engine calls it once per timestamp-batch
/// (a group of bars from different assets at the same bar timestamp), so the
/// strategy sees the full market snapshot before submitting any orders.
///
/// The default implementation of `on_bars` calls `on_bar` for each bar,
/// so single-asset strategies work unchanged in multi-asset runs.
pub trait Strategy {
    /// Called once per OHLCV bar (single-asset mode or fallback for multi-asset).
    ///
    /// The default implementation is a no-op — override this for single-asset strategies.
    /// In multi-asset mode, prefer overriding `on_bars` to see all assets at once.
    fn on_bar(
        &mut self,
        bar: &Bar,
        portfolio: &Portfolio,
        engine: &mut MatchingEngine,
        prices: &HashMap<AssetId, Price>,
    ) {
        let _ = (bar, portfolio, engine, prices); // silence unused warnings
    }

    /// Called once per timestamp-batch: all bars that share the same timestamp.
    ///
    /// Override this for multi-asset strategies. The batch is a contiguous slice
    /// of bars all at the same timestamp (one per asset that has data at that tick).
    ///
    /// The default implementation delegates to `on_bar` for each bar in the batch,
    /// so existing single-asset strategies continue working without any change.
    fn on_bars(
        &mut self,
        bars: &[Bar],
        portfolio: &Portfolio,
        engine: &mut MatchingEngine,
        prices: &HashMap<AssetId, Price>,
    ) {
        for bar in bars {
            self.on_bar(bar, portfolio, engine, prices);
        }
    }
}
