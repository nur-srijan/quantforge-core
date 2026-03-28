use crate::matching::engine::MatchingEngine;
use crate::models::event::Bar;
use crate::portfolio::account::Portfolio;

/// Trait that all user strategies must implement.
///
/// The engine calls `on_bar` once per Bar event, after price updates and
/// fills from the previous tick have been applied to the portfolio.
/// The strategy may inspect `portfolio` and submit/cancel orders via `engine`.
pub trait Strategy {
    fn on_bar(&mut self, bar: &Bar, portfolio: &Portfolio, engine: &mut MatchingEngine);
}
