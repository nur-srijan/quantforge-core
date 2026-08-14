"""
core-engine CLI — Run and optimize backtests from a YAML configuration file.

Usage:
    core-engine run config.yaml
    core-engine optimize config.yaml

Run configuration schema (YAML):
    data_path:      path to the Parquet file
    asset_id:       integer asset identifier (default: 1)
    initial_cash:   starting portfolio value in USD (default: 100000.0)
    commission_bps: commission in basis points (default: 1)
    slippage_bps:   slippage in basis points (default: 1)
    strategy:
        class:  fully-qualified Python class path, e.g. "mymodule.MyStrategy"
        args:   dict of keyword arguments passed to the strategy constructor
    export:         (optional)
        equity_csv:      path to write equity curve CSV
        trades_parquet:  path to write roundtrip trades Parquet

Optimize configuration schema (adds an `optimize` section):
    optimize:
        method:   "grid" or "random" (default: "grid")
        rank_by:  metric to sort by (default: "sharpe_ratio")
        top_n:    number of results to display (default: 10)
        n_trials: for random search, number of trials (default: 50)
        params:
            fast: [5, 10, 15, 20]
            slow: [30, 50, 100]
"""

from __future__ import annotations

import argparse
import importlib
import os
import sys
import time
from pathlib import Path


# ── ANSI colour helpers ────────────────────────────────────────────────────────

def _supports_colour() -> bool:
    return hasattr(sys.stdout, "isatty") and sys.stdout.isatty()

_USE_COLOUR = _supports_colour()

def _c(text: str, code: str) -> str:
    return f"\033[{code}m{text}\033[0m" if _USE_COLOUR else text

def green(t: str)   -> str: return _c(t, "92")
def cyan(t: str)    -> str: return _c(t, "96")
def yellow(t: str)  -> str: return _c(t, "93")
def red(t: str)     -> str: return _c(t, "91")
def bold(t: str)    -> str: return _c(t, "1")
def dim(t: str)     -> str: return _c(t, "2")
def magenta(t: str) -> str: return _c(t, "95")


# ── Dynamic class loader ───────────────────────────────────────────────────────

def _load_class(class_path: str):
    """
    Dynamically import and return a class by its fully-qualified dotted path.

    Example:
        _load_class("python.examples.sma_cross.MovingAverageCross")
    """
    # Ensure the cwd is on sys.path so local modules can be imported.
    cwd = os.getcwd()
    if cwd not in sys.path:
        sys.path.insert(0, cwd)

    module_path, class_name = class_path.rsplit(".", 1)
    try:
        module = importlib.import_module(module_path)
    except ModuleNotFoundError as e:
        print(red(f"✗ Cannot import module '{module_path}': {e}"))
        print(dim("  Make sure the module is importable from the current directory."))
        sys.exit(1)

    try:
        cls = getattr(module, class_name)
    except AttributeError:
        print(red(f"✗ Class '{class_name}' not found in module '{module_path}'"))
        sys.exit(1)

    return cls


# ── Pretty result printer ──────────────────────────────────────────────────────

def _print_results(result, elapsed_ms: float) -> None:
    width = 58
    line  = "─" * width

    pnl_col  = green if result.pnl >= 0 else red
    cagr_str = f"{result.cagr * 100:.2f}%" if result.cagr != 0.0 else "n/a (< 1 day)"
    pf_val   = result.profit_factor
    pf_str   = f"{pf_val:.3f}" if pf_val != float("inf") else "∞ (no losses)"

    print()
    print(bold(cyan("  ┌" + "─" * (width - 2) + "┐")))
    print(bold(cyan(f"  │{'  QuantForge Backtest Results':^{width-2}}│")))
    print(bold(cyan("  └" + "─" * (width - 2) + "┘")))
    print()

    def row(label: str, value: str, value_fn=str) -> None:
        print(f"  {dim(label + ':'):<28} {value_fn(value)}")

    row("Bars processed",    f"{result.bars_processed:>14,}")
    row("Total fills",       f"{result.total_trades:>14,}")
    row("Roundtrip trades",  f"{result.total_roundtrips:>14,}")
    print(f"  {dim(line)}")
    row("Initial equity",    f"${result.final_equity - result.pnl:>13,.2f}")
    row("Final equity",      f"${result.final_equity:>13,.2f}")
    row("PnL",               f"{'+' if result.pnl >= 0 else ''}{result.pnl:>13,.2f}", pnl_col)
    print(f"  {dim(line)}")
    row("Sharpe ratio",      f"{result.sharpe_ratio:>14.3f}")
    row("Max drawdown",      f"{result.max_drawdown*100:>13.2f}%", red if result.max_drawdown < -0.1 else str)
    row("CAGR",              f"{result.cagr*100:>13.2f}%" if result.cagr != 0.0 else f"{'n/a':>14}")
    row("Win rate",          f"{result.win_rate*100:>13.1f}%")
    row("Profit factor",     f"{pf_str:>14}")
    print(f"  {dim(line)}")
    row("Backtest time",     f"{elapsed_ms:>11.1f} ms")
    print()


# ── Export helpers ─────────────────────────────────────────────────────────────

def _export(result, export_cfg: dict) -> None:
    if not export_cfg:
        return

    equity_csv = export_cfg.get("equity_csv")
    trades_pq  = export_cfg.get("trades_parquet")

    if equity_csv:
        df = result.equity_df()
        out = Path(equity_csv)
        out.parent.mkdir(parents=True, exist_ok=True)
        df.to_csv(out, index=False)
        print(green(f"  ✓ Equity curve → {out}  ({len(df):,} rows)"))

    if trades_pq:
        try:
            import pyarrow.parquet as pq
            import pyarrow as pa
            df = result.trades_df()
            out = Path(trades_pq)
            out.parent.mkdir(parents=True, exist_ok=True)
            pq.write_table(pa.Table.from_pandas(df), str(out))
            print(green(f"  ✓ Trade log     → {out}  ({len(df):,} roundtrips)"))
        except ImportError:
            print(yellow("  ⚠ pyarrow not installed; skipping Parquet export."))


# ── run command ────────────────────────────────────────────────────────────────

def cmd_run(args) -> None:
    import yaml  # imported lazily — not needed for `--help`

    config_path = Path(args.config)
    if not config_path.exists():
        print(red(f"✗ Config file not found: {config_path}"))
        sys.exit(1)

    with config_path.open() as f:
        cfg = yaml.safe_load(f)

    # ── Load strategy ──
    strategy_cfg = cfg.get("strategy", {})
    strategy_class_path = strategy_cfg.get("class")
    if not strategy_class_path:
        print(red("✗ config.yaml must contain a 'strategy.class' key"))
        sys.exit(1)

    strategy_cls  = _load_class(strategy_class_path)
    strategy_args = strategy_cfg.get("args", {}) or {}
    strategy      = strategy_cls(**strategy_args)

    print(bold(f"\n  Loading: {cfg.get('data_path', '?')}"))

    # ── Import lazily to keep --help fast ──
    from core_engine import Backtest

    bt = Backtest(
        data          = cfg.get("data_path", ""),
        asset_id      = int(cfg.get("asset_id", 1)),
        initial_cash  = float(cfg.get("initial_cash", 100_000.0)),
        commission_bps= int(cfg.get("commission_bps", 1)),
        slippage_bps  = int(cfg.get("slippage_bps", 1)),
    )

    t0 = time.perf_counter()
    result = bt.run(strategy=strategy)
    elapsed_ms = (time.perf_counter() - t0) * 1000

    _print_results(result, elapsed_ms)
    _export(result, cfg.get("export", {}))


# ── optimize command ───────────────────────────────────────────────────────────

def cmd_optimize(args) -> None:
    import yaml

    config_path = Path(args.config)
    if not config_path.exists():
        print(red(f"✗ Config file not found: {config_path}"))
        sys.exit(1)

    with config_path.open() as f:
        cfg = yaml.safe_load(f)

    opt_cfg = cfg.get("optimize")
    if not opt_cfg:
        print(red("✗ config.yaml must contain an 'optimize' section for the optimize command"))
        sys.exit(1)

    strategy_cfg = cfg.get("strategy", {})
    strategy_class_path = strategy_cfg.get("class")
    if not strategy_class_path:
        print(red("✗ config.yaml must contain a 'strategy.class' key"))
        sys.exit(1)

    strategy_cls = _load_class(strategy_class_path)

    params  = opt_cfg.get("params", {})
    method  = opt_cfg.get("method", "grid")
    rank_by = opt_cfg.get("rank_by", "sharpe_ratio")
    top_n   = int(opt_cfg.get("top_n", 10))
    n_trials= int(opt_cfg.get("n_trials", 50))

    if not params:
        print(red("✗ optimize.params must be a non-empty dict"))
        sys.exit(1)

    # Count total combinations
    from math import prod
    n_combos = prod(len(v) for v in params.values())
    method_label = f"Grid search ({n_combos} combos)" if method == "grid" else f"Random search ({n_trials} trials)"

    print()
    print(bold(cyan(f"  QuantForge Parameter Optimization")))
    print(f"  {dim('Method:')} {method_label}")
    print(f"  {dim('Rank by:')} {rank_by}")
    print(f"  {dim('Params:')} {', '.join(f'{k}={v}' for k,v in params.items())}")
    print()

    from core_engine import Backtest, Optimizer

    bt = Backtest(
        data          = cfg.get("data_path", ""),
        asset_id      = int(cfg.get("asset_id", 1)),
        initial_cash  = float(cfg.get("initial_cash", 100_000.0)),
        commission_bps= int(cfg.get("commission_bps", 1)),
        slippage_bps  = int(cfg.get("slippage_bps", 1)),
    )

    opt = Optimizer(bt)

    t0 = time.perf_counter()
    if method == "random":
        results = opt.random_search(
            strategy_class=strategy_cls,
            params=params,
            n_trials=n_trials,
            rank_by=rank_by,
        )
    else:
        results = opt.grid_search(
            strategy_class=strategy_cls,
            params=params,
            rank_by=rank_by,
        )
    elapsed_s = time.perf_counter() - t0

    # Display top-N results as a ranked table
    shown = results[:top_n]
    width = 70
    print(bold(cyan("  ┌" + "─" * (width - 2) + "┐")))
    print(bold(cyan(f"  │{'  Optimization Results — Top ' + str(len(shown)):^{width-2}}│")))
    print(bold(cyan("  └" + "─" * (width - 2) + "┘")))
    print()

    # Header
    param_names = list(params.keys())
    header_params = "  ".join(f"{n:>8}" for n in param_names)
    print(f"  {dim('Rank')}  {dim(header_params)}  {dim('Sharpe'):>8}  {dim('MaxDD'):>8}  {dim('CAGR'):>8}  {dim('WinRate'):>8}  {dim('PnL'):>12}")
    print(f"  {'─'*width}")

    for rank, r in enumerate(shown, 1):
        p = r["params"]
        param_vals = "  ".join(f"{p.get(n, 0):>8.1f}" for n in param_names)
        sharpe = r["sharpe_ratio"]
        dd     = r["max_drawdown"] * 100
        cagr   = r["cagr"] * 100
        wr     = r["win_rate"] * 100
        pnl    = r["pnl"]

        sharpe_col = green if sharpe > 1.0 else (yellow if sharpe > 0 else red)
        pnl_col    = green if pnl >= 0 else red

        line = (
            f"  {rank:>4}  {param_vals}  "
            f"{sharpe_col(f'{sharpe:>8.3f}')}  "
            f"{f'{dd:>8.2f}%'}  "
            f"{f'{cagr:>7.2f}%'}  "
            f"{f'{wr:>7.1f}%'}  "
            f"{pnl_col(f'{pnl:>12,.2f}')}"
        )
        print(line)

    print()
    print(f"  {dim(f'Total time: {elapsed_s:.1f}s  |  {len(results)} runs completed')}")
    print()

    # Show best params clearly
    if shown:
        best = shown[0]
        print(bold(green("  ✓ Best parameters:")))
        for k, v in best["params"].items():
            print(f"    {dim(k+':')} {v}")
        print()


# ── Entry point ────────────────────────────────────────────────────────────────

def main() -> None:
    parser = argparse.ArgumentParser(
        prog="core-engine",
        description="QuantForge — High-Speed Backtesting Engine",
    )
    sub = parser.add_subparsers(dest="command", required=True)

    run_p = sub.add_parser("run", help="Run a backtest from a YAML config file")
    run_p.add_argument("config", help="Path to config.yaml")

    opt_p = sub.add_parser("optimize", help="Run parameter optimization from a YAML config file")
    opt_p.add_argument("config", help="Path to config.yaml")

    args = parser.parse_args()

    if args.command == "run":
        cmd_run(args)
    elif args.command == "optimize":
        cmd_optimize(args)


if __name__ == "__main__":
    main()
