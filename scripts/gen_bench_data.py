#!../../venv/bin/python3
"""
Generate a 1M-row synthetic OHLCV Parquet file for benchmarking.
Usage: python scripts/gen_bench_data.py
Requires: pandas, pyarrow (pip install pandas pyarrow)
"""

import os
import numpy as np
import pandas as pd

ROWS = 1_000_000
OUT = os.path.join(os.path.dirname(__file__), "../benches/data/ohlcv_1m.parquet")

np.random.seed(42)
start_ns = 1_700_000_000_000_000_000  # ~2023-11-14 in nanoseconds
timestamps = np.arange(
    start_ns, start_ns + ROWS * 60_000_000_000, 60_000_000_000, dtype=np.int64
)
closes = 10_000 + np.cumsum(np.random.randn(ROWS) * 5).astype(np.float64)
opens = closes + np.random.randn(ROWS) * 2
highs = np.maximum(opens, closes) + np.abs(np.random.randn(ROWS) * 3)
lows = np.minimum(opens, closes) - np.abs(np.random.randn(ROWS) * 3)
volumes = np.random.randint(100, 10_000, size=ROWS, dtype=np.int64)

df = pd.DataFrame(
    {
        "timestamp": timestamps,
        "open": opens,
        "high": highs,
        "low": lows,
        "close": closes,
        "volume": volumes,
    }
)

os.makedirs(os.path.dirname(OUT), exist_ok=True)
df.to_parquet(OUT, index=False, engine="pyarrow", compression="snappy")
print(f"Written {ROWS:,} rows → {OUT}")
print(f"File size: {os.path.getsize(OUT) / 1024 / 1024:.1f} MB")
