"""
CLI integration tests.

Tests the `core-engine run` command via subprocess so the full entry-point
path is exercised. Validates output structure and optional CSV export.
"""

import subprocess
import sys
from pathlib import Path

import pytest
import pyarrow as pa
import pyarrow.parquet as pq


EXAMPLES_DIR = Path(__file__).parent.parent / "examples"
CONFIG_PATH  = EXAMPLES_DIR / "config.yaml"


def _write_tiny_parquet(path: Path, n: int = 60) -> None:
    """Write a tiny n-bar Parquet file to `path` (spanning 2+ days)."""
    NS_PER_DAY = 24 * 3600 * 1_000_000_000
    ts = sorted(i * (2 * NS_PER_DAY // n) for i in range(n))
    prices = [100.0 + i * 0.5 for i in range(n)]
    table = pa.table({
        "timestamp": pa.array(ts, type=pa.int64()),
        "open":   pa.array(prices, type=pa.float64()),
        "high":   pa.array([p + 0.5 for p in prices], type=pa.float64()),
        "low":    pa.array([p - 0.5 for p in prices], type=pa.float64()),
        "close":  pa.array(prices, type=pa.float64()),
        "volume": pa.array([1000] * n, type=pa.int64()),
    })
    pq.write_table(table, str(path))


@pytest.fixture(scope="module")
def tiny_config(tmp_path_factory):
    """Write a tiny Parquet + minimal YAML config and return the config path."""
    import yaml

    tmp = tmp_path_factory.mktemp("cli_test")
    parquet_path = tmp / "tiny.parquet"
    _write_tiny_parquet(parquet_path)

    cfg = {
        "data_path":      str(parquet_path),
        "asset_id":       1,
        "initial_cash":   50_000.0,
        "commission_bps": 1,
        "slippage_bps":   1,
        "strategy": {
            "class": "python.examples.sma_cross.MovingAverageCross",
            "args":  {"asset_id": 1, "fast": 5, "slow": 10},
        },
        "export": {
            "equity_csv": str(tmp / "eq.csv"),
        },
    }
    config_path = tmp / "test_config.yaml"
    config_path.write_text(yaml.dump(cfg))
    return config_path, tmp


class TestCliRun:
    def test_cli_exits_zero(self, tiny_config):
        config_path, _ = tiny_config
        proc = subprocess.run(
            [sys.executable, "-m", "core_engine.cli", "run", str(config_path)],
            capture_output=True,
            text=True,
            cwd=str(Path(__file__).parent.parent.parent),  # core_engine/
        )
        assert proc.returncode == 0, f"CLI failed:\n{proc.stderr}"

    def test_cli_output_contains_bars_processed(self, tiny_config):
        config_path, _ = tiny_config
        proc = subprocess.run(
            [sys.executable, "-m", "core_engine.cli", "run", str(config_path)],
            capture_output=True,
            text=True,
            cwd=str(Path(__file__).parent.parent.parent),
        )
        assert "Bars processed" in proc.stdout

    def test_cli_output_contains_sharpe(self, tiny_config):
        config_path, _ = tiny_config
        proc = subprocess.run(
            [sys.executable, "-m", "core_engine.cli", "run", str(config_path)],
            capture_output=True,
            text=True,
            cwd=str(Path(__file__).parent.parent.parent),
        )
        assert "Sharpe" in proc.stdout

    def test_cli_exports_equity_csv(self, tiny_config):
        config_path, tmp = tiny_config
        subprocess.run(
            [sys.executable, "-m", "core_engine.cli", "run", str(config_path)],
            capture_output=True,
            cwd=str(Path(__file__).parent.parent.parent),
        )
        eq_csv = tmp / "eq.csv"
        assert eq_csv.exists(), "equity_csv was not created"
        lines = eq_csv.read_text().splitlines()
        assert len(lines) > 1, "equity CSV has no data rows"

    def test_cli_missing_config_exits_nonzero(self, tmp_path):
        proc = subprocess.run(
            [sys.executable, "-m", "core_engine.cli", "run", str(tmp_path / "nope.yaml")],
            capture_output=True,
            text=True,
        )
        assert proc.returncode != 0
