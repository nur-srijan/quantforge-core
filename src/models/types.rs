/// Strongly-typed identifier for a tradeable asset.
pub type AssetId = u32;

/// Price scaled by SCALE_FACTOR (10^8) to avoid f64 precision issues.
/// Example: $1.23456789 is stored as 123_456_789_i64.
pub type Price = i64;

/// Quantity also scaled by SCALE_FACTOR for fractional asset support.
pub type Quantity = i64;

/// Nanosecond-precision Unix timestamp.
pub type Timestamp = u64;

/// The fixed-point scale factor used throughout the engine.
/// All Price and Quantity values must be interpreted relative to this.
pub const SCALE_FACTOR: i64 = 100_000_000; // 10^8
