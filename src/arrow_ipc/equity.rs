//! Serialize the equity curve to an Arrow IPC stream (in-memory bytes).
//!
//! Schema: `timestamp` (UInt64), `equity` (Float64)
//!
//! The resulting bytes can be consumed in Python with zero copy:
//!   ```python
//!   import pyarrow as pa
//!   reader = pa.ipc.open_stream(bytes_from_rust)
//!   table = reader.read_all()
//!   df = table.to_pandas()
//!   ```

use arrow2::array::{Float64Array, UInt64Array};
use arrow2::chunk::Chunk;
use arrow2::datatypes::{DataType, Field, Schema};
use arrow2::error::Error as ArrowError;
use arrow2::io::ipc::write::{StreamWriter, WriteOptions};

use crate::math::fixed_point::to_f64;
use crate::models::types::Price;

/// Serialise `(timestamp_ns, equity_scaled)` pairs to an Arrow IPC stream.
///
/// Returns a `Vec<u8>` containing the full IPC byte stream header + data.
/// The caller (Python binding) hands this buffer directly to PyArrow.
pub fn equity_to_ipc(equity_curve: &[(u64, Price)]) -> Result<Vec<u8>, ArrowError> {
    let schema = Schema::from(vec![
        Field::new("timestamp", DataType::UInt64, false),
        Field::new("equity",    DataType::Float64, false),
    ]);

    // Build typed arrays from the equity curve — two parallel vecs.
    let n = equity_curve.len();
    let mut timestamps = Vec::<u64>::with_capacity(n);
    let mut equities   = Vec::<f64>::with_capacity(n);

    for &(ts, eq) in equity_curve {
        timestamps.push(ts);
        equities.push(to_f64(eq));
    }

    let ts_array  = UInt64Array::from_vec(timestamps);
    let eq_array  = Float64Array::from_vec(equities);
    let chunk     = Chunk::new(vec![
        Box::new(ts_array) as _,
        Box::new(eq_array) as _,
    ]);

    // Write IPC stream to an in-memory buffer.
    let mut buf = Vec::with_capacity(n * 16 + 256); // rough estimate: 2×8-byte cols + header
    let options  = WriteOptions { compression: None };
    let mut writer = StreamWriter::new(&mut buf, options);
    writer.start(&schema, None)?;
    writer.write(&chunk, None)?;
    writer.finish()?;

    Ok(buf)
}
