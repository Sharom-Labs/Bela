"""Capped native benchmark budgets retain their recorded calibration units."""

import importlib.util
from pathlib import Path

spec = importlib.util.spec_from_file_location(
    "bench_native_calls",
    Path(__file__).resolve().parents[4] / "just/benchmarks/bench_native_calls.py",
)
bench = importlib.util.module_from_spec(spec)
spec.loader.exec_module(bench)


def test_existing_budgets_keep_full_count_calibration():
    result = bench.budget_units(
        {
            "calibration: empty Python call": 300,
            "calibration: capped Python call": 450,
            "ZZ.add(2, 3)": 600,
            "x.equals(y)": 1200,
        }
    )
    assert result["ZZ.add(2, 3)"] == 2
    assert result["x.equals(y)"] == 4


def test_capped_budgets_match_subset_and_full_runs():
    subset = {
        "calibration: empty Python call": 450,
        "calibration: capped Python call": 450,
        "special: f_polys()": 45000,
        "bridge: M.lll()": 90000,
        "ring-gcd: heugcd(f, g)": 135000,
    }
    full = dict(subset, **{"calibration: empty Python call": 300})
    for name in ("special: f_polys()", "bridge: M.lll()", "ring-gcd: heugcd(f, g)"):
        assert bench.budget_units(full)[name] == bench.budget_units(subset)[name]
