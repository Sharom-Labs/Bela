"""Profiler diagnostics must preserve outcomes and respect native callbacks."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import gzip
import importlib.util
import json

import pytest

ROOT = Path(__file__).resolve().parents[4]


def load(relative):
    spec = importlib.util.spec_from_file_location("guard_diagnostic", ROOT / relative)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


@pytest.mark.parametrize("python", [False, True])
@pytest.mark.parametrize("fail", [False, True])
def test_file_profile_preserves_results_exceptions_and_execution(
    tmp_path, python, fail
):
    helper = load("bench/_suite_profile.py")
    calls = []

    def body():
        calls.append("ran")
        if fail:
            raise ValueError("intentional failure")
        return 42

    def run(fn, framework):
        assert framework == "framework"
        return fn()

    profile = helper.FileProfile(tmp_path, "test/example.py", run, python=python)
    for _ in range(2):
        if fail:
            with pytest.raises(ValueError, match="intentional failure"):
                profile(body, "framework")
        else:
            assert profile(body, "framework") == 42
    profile.finish()
    assert calls == ["ran", "ran"]
    data = json.loads(next(tmp_path.glob("*.json")).read_text())
    assert data["file"] == "test/example.py"
    assert len(data["intervals"]) == 2
    assert all(
        row["start"] <= row["end"] and row["cpu"] >= 0 for row in data["intervals"]
    )
    assert bool(data["stats"]) == python
    if python:
        # Profiling must not remain enabled outside the measured call.
        import sys

        assert sys.getprofile() is None


@pytest.mark.parametrize("unit,delta", [("µs", 1000), ("ns", 1000000)])
def test_native_summary_handles_callbacks_cpu_units_and_test_windows(
    tmp_path, unit, delta
):
    helper = load("just/testing/profile_guard_attribution.py")
    path = tmp_path / "native.json.gz"
    data = {
        "meta": {"startTime": 0, "sampleUnits": {"threadCPUDelta": unit}},
        "libs": [
            {"name": "libpython", "debugName": "libpython"},
            {"name": "_sympy_bela.so", "debugName": "_sympy_bela.so"},
        ],
        "threads": [
            {
                "pid": "123",
                "stringArray": ["0x1", "0x2"],
                "frameTable": {"func": [0, 1], "address": [1, 2]},
                "funcTable": {"resource": [0, 1], "name": [0, 1]},
                "resourceTable": {"lib": [0, 1]},
                # Python -> Rust -> Python callback -> Rust reentry.
                "stackTable": {"frame": [0, 1, 0, 1], "prefix": [None, 0, 1, 2]},
                "samples": {
                    "length": 6,
                    "time": [0, 100, 101, 102, 103, 999],
                    "stack": [1, 1, 2, 3, 0, 1],
                    "threadCPUDelta": [delta] * 6,
                },
            }
        ],
    }
    with gzip.open(path, "wt") as output:
        json.dump(data, output)
    symbols = {
        "string_table": ["_PyEval_EvalFrameDefault", "rust_function"],
        "data": [
            {
                "debug_name": "libpython",
                "symbol_table": [{"symbol": 0}],
                "known_addresses": [[1, 0]],
            },
            {
                "debug_name": "_sympy_bela.so",
                "symbol_table": [{"symbol": 1}],
                "known_addresses": [[2, 0]],
            },
        ],
    }
    path.with_suffix(".syms.json").write_text(json.dumps(symbols))
    child = {"intervals": [{"start": 0.099, "end": 0.104, "cpu": 0.004}]}
    result = helper.native_summary(path, {"123": child})
    assert result["test_window_samples"] == 4
    assert result["cpu_weighted_seconds"] == pytest.approx(
        {
            "bela_native": 0.002,
            "python_execution": 0.002,
        }
    )
    with pytest.raises(RuntimeError, match="1/2 children"):
        helper.native_summary(path, {"123": child, "456": child})
