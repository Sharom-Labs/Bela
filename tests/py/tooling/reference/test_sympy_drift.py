"""Comparison helpers of just/reference/sympy_drift.py (SymPy 1.14 vs master drift)."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import importlib.util
import json

import pytest

JUST = Path(__file__).resolve().parents[4] / "just"


@pytest.fixture(scope="module")
def drift():
    sys.path.insert(0, str(JUST))
    try:
        spec = importlib.util.spec_from_file_location(
            "sympy_drift_tests", JUST / "reference/sympy_drift.py"
        )
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        yield module
    finally:
        sys.path.remove(str(JUST))


def write(path, records):
    path.write_text("".join(json.dumps(r) + "\n" for r in records), encoding="utf-8")


def test_traceback_noise_is_ignored(drift):
    a = 'Traceback (most recent call last):\n  File "/a/venv-114/x.py", line 3\nValueError: bad'
    b = '  File "/b/venv-master/y.py", line 9, in f\n    g()\nValueError: bad'
    assert drift._norm_ws(a) == drift._norm_ws(b) == "ValueError: bad"
    assert drift._norm_ws("<obj at 0x10ab>") == drift._norm_ws("<obj  at 0x99ff>")
    assert drift._norm_ws("x + 1") != drift._norm_ws("x + 2")


def test_test_functions_compare_code_not_position(drift):
    old = "def test_a():\n    assert 1\n\ndef helper():\n    pass\n"
    new = "\n\ndef test_a():\n    assert 1\n\ndef test_b():\n    assert 2\n"
    a, b = drift.test_functions(old), drift.test_functions(new)
    assert set(a) == {"test_a"} and set(b) == {"test_a", "test_b"}
    assert a["test_a"] == b["test_a"]
    assert drift.function_lines(new, "test_b") == (6, 7)


def test_compare_tests_kinds(drift, tmp_path):
    work = tmp_path
    files = {"core/tests/test_x.py": ["test_same", "test_fixed", "test_changed"]}
    (work / "tests-inputs.json").write_text(json.dumps(files), encoding="utf-8")
    res = work / "results"
    res.mkdir()
    f = "core/tests/test_x.py::"
    write(res / "tests.m114.all.0000.jsonl", [
        {"id": f + "test_same", "status": "pass"},
        {"id": f + "test_fixed", "status": "fail", "exc": "AssertionError"},
        {"id": f + "test_changed", "status": "fail", "exc": "AssertionError"},
    ])  # fmt: skip
    write(res / "tests.114.all.0000.jsonl", [
        {"id": f + "test_fixed", "status": "pass"},
        {"id": f + "test_changed", "status": "fail", "exc": "AssertionError"},
    ])  # fmt: skip
    write(res / "tests.mm.all.0000.jsonl", [{"id": f + "test_fixed", "status": "pass"}])
    diffs = {d["id"]: d for d in drift.compare_tests(work, "tests")}
    # Passing on master without a 1.14 rerun counts as unchanged; failing the
    # same way on both versions too.
    assert set(diffs) == {f + "test_fixed"}
    assert (
        diffs[f + "test_fixed"]["kind"]
        == "1.14-test-fails-on-master (master test updated)"
    )


def test_compare_fuzz_kinds(drift, tmp_path):
    work = tmp_path
    items = {
        i: {"id": i, "case": {"op": "srepr"}, "origin": "o", "module": "core"}
        for i in ("same", "value", "msg", "fixed")
    }
    (work / "fuzz-inputs.json").write_text(json.dumps(items), encoding="utf-8")
    res = work / "results"
    res.mkdir()
    write(res / "fuzz.114.all.0000.jsonl", [
        {"id": "same", "out": ["ok", "x"]},
        {"id": "value", "out": ["ok", "Add(x, y)"]},
        {"id": "msg", "out": ["err", "ValueError", "a"]},
        {"id": "fixed", "out": ["err", "TypeError", "boom"]},
    ])  # fmt: skip
    write(res / "fuzz.master.all.0000.jsonl", [
        {"id": "same", "out": ["ok", "x"]},
        {"id": "value", "out": ["ok", "Add(y, x)"]},
        {"id": "msg", "out": ["err", "ValueError", "b"]},
        {"id": "fixed", "out": ["ok", "0"]},
    ])  # fmt: skip
    write(res / "fuzz-same.all.0000.jsonl", [{"id": "value", "same": True}])
    kinds = {d["id"]: d["kind"] for d in drift.compare_fuzz(work)}
    assert kinds == {
        "value": "srepr-changed-same-value",
        "msg": "error-message-changed",
        "fixed": "err->ok",
    }
