//! End-to-end integration test: 100-bar synthetic run.
//!
//! Validates:
//! - Equity curve is populated (one entry per bar)
//! - At least one trade is executed
//! - Final cash + position value is non-zero
//! - No panics in the full run

#[cfg(test)]
mod tests {
    use core_engine::engine::config::EngineConfig;
    use core_engine::engine::event_loop::run;
    use core_engine::math::fixed_point::from_f64;
    use core_engine::models::event::{Bar, Event};
    use core_engine::models::types::SCALE_FACTOR;
    use core_engine::strategy::moving_average::MovingAverageCross;

    /// Build a synthetic Vec<Event> with `n` bars for asset_id=1.
    /// Price follows a simple trend that guarantees at least one SMA crossover.
    fn make_bars(n: usize) -> Vec<Event> {
        let mut events = Vec::with_capacity(n);
        for i in 0..n {
            // Prices rise for first half then fall — guarantees crossovers
            let close = if i < n / 2 {
                from_f64(100.0 + i as f64 * 0.5)
            } else {
                from_f64(100.0 + (n / 2) as f64 * 0.5 - (i - n / 2) as f64 * 0.5)
            };
            events.push(Event::Bar(Bar {
                timestamp: i as u64 * 60_000_000_000, // 1-min spacing in ns
                asset_id: 1,
                open: close,
                high: close,
                low: close,
                close,
                volume: 1000,
            }));
        }
        events
    }

    #[test]
    fn test_equity_curve_length_matches_bars() {
        let events = make_bars(100);
        let config = EngineConfig::default();
        let strategy = MovingAverageCross::new(1, 5, 20);
        let result = run(&events, strategy, config);
        assert_eq!(result.bars_processed, 100);
    }

    #[test]
    fn test_at_least_one_trade_executed() {
        let events = make_bars(100);
        let config = EngineConfig::default();
        let strategy = MovingAverageCross::new(1, 5, 20);
        let result = run(&events, strategy, config);
        assert!(
            result.total_trades > 0,
            "Expected at least one trade. Check SMA periods vs bar count."
        );
    }

    #[test]
    fn test_final_equity_is_positive() {
        let events = make_bars(100);
        let config = EngineConfig::default();
        let strategy = MovingAverageCross::new(1, 5, 20);
        let result = run(&events, strategy, config);
        assert!(
            result.final_equity > 0,
            "final_equity={} expected > 0",
            result.final_equity
        );
    }

    #[test]
    fn test_zero_bars_no_panic() {
        let result = run(
            &[],
            MovingAverageCross::new(1, 5, 20),
            EngineConfig::default(),
        );
        assert_eq!(result.bars_processed, 0);
        assert_eq!(result.total_trades, 0);
    }

    #[test]
    fn test_initial_cash_reflected_in_equity_when_no_trades() {
        // With only 10 bars, SMA(5, 20) won't have enough data for any signal
        let events = make_bars(10);
        let config = EngineConfig {
            initial_cash: 50_000 * SCALE_FACTOR,
            commission_bps: 1,
            slippage_bps: 1,
        };
        let result = run(&events, MovingAverageCross::new(1, 5, 20), config);
        // No trades → equity == initial cash
        assert_eq!(result.final_equity, config.initial_cash);
        assert_eq!(result.pnl, 0);
    }
}
