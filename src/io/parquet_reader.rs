use std::path::Path;

use arrow2::array::Array;
use arrow2::io::parquet::read as parquet_read;
use thiserror::Error;

use crate::models::event::{Bar, Event};
use crate::models::types::{AssetId, SCALE_FACTOR};

#[derive(Debug, Error)]
pub enum ParquetReaderError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Arrow2 error: {0}")]
    Arrow(#[from] arrow2::error::Error),
    #[error("Missing column: {0}")]
    MissingColumn(&'static str),
    #[error("Unexpected column type for: {0}")]
    UnexpectedType(&'static str),
}

/// Load OHLCV bars from a Parquet file into a chronologically sorted `Vec<Event>`.
///
/// Expected schema columns (case-sensitive):
///   timestamp (u64 / i64 nanoseconds), open (f64), high (f64), low (f64),
///   close (f64), volume (u64 / i64).
///
/// If asset_id is not a column, the caller supplies a constant `asset_id`.
pub fn load_bars(path: &Path, asset_id: AssetId) -> Result<Vec<Event>, ParquetReaderError> {
    let mut reader = std::fs::File::open(path)?;
    let metadata = parquet_read::read_metadata(&mut reader)?;
    let schema = parquet_read::infer_schema(&metadata)?;

    // We only need these columns — Arrow2 lets us project specifically.
    let projection: Vec<usize> = ["timestamp", "open", "high", "low", "close", "volume"]
        .iter()
        .map(|name| {
            schema
                .fields
                .iter()
                .position(|f| f.name == *name)
                .unwrap_or(usize::MAX)
        })
        .collect();

    // Validate all columns are present before reading any data.
    let col_names = ["timestamp", "open", "high", "low", "close", "volume"];
    for (idx, name) in projection.iter().zip(col_names.iter()) {
        if *idx == usize::MAX {
            return Err(ParquetReaderError::MissingColumn(name));
        }
    }

    let mut events: Vec<Event> = Vec::new();

    // Read row-group by row-group to keep memory footprint small.
    for rg_meta in metadata.row_groups.iter() {
        let chunks = parquet_read::read_columns_many(
            &mut reader,
            rg_meta,
            schema.fields.clone(),
            None, // no row limit per chunk
            None,
            None,
        )?;

        // Deserialize all columns in this row group.
        let arrays = parquet_read::RowGroupDeserializer::new(chunks, rg_meta.num_rows(), None);

        for chunk in arrays {
            let chunk = chunk?;
            let cols = chunk.columns();

            // Helper: extract i64 array
            macro_rules! col_i64 {
                ($idx:expr, $name:expr) => {
                    cols[$idx]
                        .as_any()
                        .downcast_ref::<arrow2::array::Int64Array>()
                        .ok_or(ParquetReaderError::UnexpectedType($name))?
                };
            }
            // Helper: extract f64 array
            macro_rules! col_f64 {
                ($idx:expr, $name:expr) => {
                    cols[$idx]
                        .as_any()
                        .downcast_ref::<arrow2::array::Float64Array>()
                        .ok_or(ParquetReaderError::UnexpectedType($name))?
                };
            }

            let timestamps = col_i64!(projection[0], "timestamp");
            let opens = col_f64!(projection[1], "open");
            let highs = col_f64!(projection[2], "high");
            let lows = col_f64!(projection[3], "low");
            let closes = col_f64!(projection[4], "close");
            let volumes = col_i64!(projection[5], "volume");

            let row_count = timestamps.len();

            // Pre-allocate to avoid repeated reallocs.
            events.reserve(row_count);

            for i in 0..row_count {
                // Skip rows with any null value.
                if timestamps.is_null(i)
                    || opens.is_null(i)
                    || highs.is_null(i)
                    || lows.is_null(i)
                    || closes.is_null(i)
                    || volumes.is_null(i)
                {
                    continue;
                }

                let bar = Bar {
                    timestamp: timestamps.value(i) as u64,
                    asset_id,
                    // f64 → scaled i64.  Only for ingestion — never in hot-path math.
                    open: (opens.value(i) * SCALE_FACTOR as f64).round() as i64,
                    high: (highs.value(i) * SCALE_FACTOR as f64).round() as i64,
                    low: (lows.value(i) * SCALE_FACTOR as f64).round() as i64,
                    close: (closes.value(i) * SCALE_FACTOR as f64).round() as i64,
                    volume: volumes.value(i) as u64,
                };
                events.push(Event::Bar(bar));
            }
        }
    }

    // Ensure chronological order across row groups (most Parquet files already are).
    events.sort_unstable_by_key(|e| e.timestamp());

    Ok(events)
}

/// Load OHLCV bars from **multiple** Parquet files, each tagged with its `asset_id`,
/// and merge them into a single chronologically-sorted `Vec<Event>`.
///
/// Used for multi-asset backtesting: pass one `(path, asset_id)` pair per instrument.
/// The merged stream is sorted by timestamp so the event loop processes all assets
/// at the same point in time together.
///
/// Performance note: loading is sequential (I/O-bound); the merge-sort is
/// O(N·M·log(N·M)) which is negligible for the typical N ≤ 20 assets case.
pub fn load_bars_multi<P: AsRef<Path>>(
    sources: &[(P, AssetId)],
) -> Result<Vec<Event>, ParquetReaderError> {
    let mut all_events: Vec<Event> = Vec::new();

    for (path, asset_id) in sources {
        let asset_events = load_bars(path.as_ref(), *asset_id)?;
        all_events.extend(asset_events);
    }

    // sort_unstable_by_key is faster than stable sort and correct —
    // equal-timestamp ties within the same bar-batch don't affect strategy correctness
    // because the event loop groups them all before calling on_bars().
    all_events.sort_unstable_by_key(|e| e.timestamp());

    Ok(all_events)
}
