use core_engine::engine::config::EngineConfig;
use core_engine::engine::event_loop::run;
use core_engine::io::parquet_reader::load_bars;
use core_engine::math::fixed_point::to_f64;
use core_engine::strategy::moving_average::MovingAverageCross;
use std::path::PathBuf;
use std::time::Instant;

fn main() {
    let path = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("benches/data/ohlcv_1m.parquet")
        });

    println!("Loading bars from: {}", path.display());

    let t0 = Instant::now();
    let events = load_bars(&path, 1).expect("Failed to load Parquet file");
    let load_ms = t0.elapsed().as_millis();

    println!(
        "Loaded {:>12} bars in {}ms",
        events.len(),
        load_ms
    );

    let config = EngineConfig::default();
    let strategy = MovingAverageCross::new(1, 10, 30);

    let t1 = Instant::now();
    let result = run(&events, strategy, config);
    let run_ms = t1.elapsed().as_millis();

    println!("---");
    println!("Bars processed : {:>12}", result.bars_processed);
    println!("Total trades   : {:>12}", result.total_trades);
    println!("Final equity   : {:>12.4}", to_f64(result.final_equity));
    println!(
        "PnL            : {:>+12.4}",
        to_f64(result.pnl)
    );
    println!("Backtest time  : {}ms", run_ms);

    // Deliverable check: total load + run < 1000ms for 1M bars
    if load_ms + run_ms < 1000 {
        println!("\n✅ Under 1 second total ({} ms)", load_ms + run_ms);
    } else {
        println!("\n⚠️  Over 1 second ({} ms) — profile and optimise", load_ms + run_ms);
    }
}
