//! Serialize the roundtrip trade log to an Arrow IPC stream (in-memory bytes).
//!
//! Schema:
//!   asset_id   (UInt32)
//!   entry_side (Utf8 — "Buy" | "Sell")
//!   entry_ts   (UInt64)
//!   exit_ts    (UInt64)
//!   qty        (Float64)
//!   entry_price(Float64)
//!   exit_price (Float64)
//!   pnl        (Float64)

use arrow2::array::{Float64Array, UInt32Array, UInt64Array, Utf8Array};
use arrow2::chunk::Chunk;
use arrow2::datatypes::{DataType, Field, Schema};
use arrow2::error::Error as ArrowError;
use arrow2::io::ipc::write::{StreamWriter, WriteOptions};

use crate::math::fixed_point::to_f64;
use crate::metrics::roundtrip::RoundtripTrade;
use crate::models::order::Side;

/// Serialise roundtrip trades to an Arrow IPC stream.
pub fn trades_to_ipc(roundtrips: &[RoundtripTrade]) -> Result<Vec<u8>, ArrowError> {
    let schema = Schema::from(vec![
        Field::new("asset_id",    DataType::UInt32,  false),
        Field::new("entry_side",  DataType::Utf8,    false),
        Field::new("entry_ts",    DataType::UInt64,  false),
        Field::new("exit_ts",     DataType::UInt64,  false),
        Field::new("qty",         DataType::Float64, false),
        Field::new("entry_price", DataType::Float64, false),
        Field::new("exit_price",  DataType::Float64, false),
        Field::new("pnl",         DataType::Float64, false),
    ]);

    let n = roundtrips.len();

    let mut asset_ids    = Vec::<u32>::with_capacity(n);
    let mut entry_tss    = Vec::<u64>::with_capacity(n);
    let mut exit_tss     = Vec::<u64>::with_capacity(n);
    let mut qtys         = Vec::<f64>::with_capacity(n);
    let mut entry_prices = Vec::<f64>::with_capacity(n);
    let mut exit_prices  = Vec::<f64>::with_capacity(n);
    let mut pnls         = Vec::<f64>::with_capacity(n);

    for rt in roundtrips {
        asset_ids.push(rt.asset_id);
        entry_tss.push(rt.entry_ts);
        exit_tss.push(rt.exit_ts);
        qtys.push(to_f64(rt.qty));
        entry_prices.push(to_f64(rt.entry_price));
        exit_prices.push(to_f64(rt.exit_price));
        pnls.push(rt.pnl_f64());
    }

    let entry_sides_owned: Vec<Option<String>> = roundtrips
        .iter()
        .map(|rt| Some(match rt.entry_side { Side::Buy => "Buy".to_owned(), Side::Sell => "Sell".to_owned() }))
        .collect();

    let chunk = Chunk::new(vec![
        Box::new(UInt32Array::from_vec(asset_ids))  as _,
        Box::new(Utf8Array::<i32>::from(entry_sides_owned.as_slice())) as _,
        Box::new(UInt64Array::from_vec(entry_tss))  as _,
        Box::new(UInt64Array::from_vec(exit_tss))   as _,
        Box::new(Float64Array::from_vec(qtys))       as _,
        Box::new(Float64Array::from_vec(entry_prices)) as _,
        Box::new(Float64Array::from_vec(exit_prices)) as _,
        Box::new(Float64Array::from_vec(pnls))       as _,
    ]);

    let mut buf = Vec::with_capacity(n * 64 + 512);
    let options  = WriteOptions { compression: None };
    let mut writer = StreamWriter::new(&mut buf, options);
    writer.start(&schema, None)?;
    writer.write(&chunk, None)?;
    writer.finish()?;

    Ok(buf)
}
