use criterion::{criterion_group, criterion_main, Criterion};
use core_engine::io::parquet_reader::load_bars;
use std::path::PathBuf;
use std::time::Duration;

fn bench_parquet_load(c: &mut Criterion) {
    // Expects `benches/data/ohlcv_1m.parquet` to exist.
    // Generate it with: python scripts/gen_bench_data.py
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("benches/data/ohlcv_1m.parquet");

    if !path.exists() {
        eprintln!(
            "Benchmark data not found at {:?}. Run `python scripts/gen_bench_data.py` first.",
            path
        );
        return;
    }

    let mut group = c.benchmark_group("parquet_load");
    // Enough time for a single cold-load measurement to be stable.
    group.measurement_time(Duration::from_secs(10));
    group.sample_size(10);

    group.bench_function("load_1m_bars", |b| {
        b.iter(|| {
            let events = load_bars(&path, 1).expect("Parquet load failed");
            criterion::black_box(events);
        })
    });

    group.finish();
}

criterion_group!(benches, bench_parquet_load);
criterion_main!(benches);
