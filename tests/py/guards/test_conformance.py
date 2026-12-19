"""Pure helpers of just/coverage/conformance.py (no SymPy runs, no children)."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3]))
sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "just"))


from just.coverage import _conformance_measures as measures
from just.coverage import _conformance_report as report
from just.coverage import _conformance_speed as speed


def test_select_samples_per_module_deterministically():
    pairs = [(f"core/tests/test_{i}.py", "test_x") for i in range(10)]
    pairs += [("sets/tests/test_sets.py", f"test_{i}") for i in range(3)]
    full = speed.select(pairs)
    assert sum(map(len, full.values())) == 13
    one = speed.select(pairs, sample=2, seed=1)
    assert one == speed.select(pairs, sample=2, seed=1)
    assert sum(len(v) for k, v in one.items() if k.startswith("core/")) == 2
    picked = one["sets/tests/test_sets.py"]
    assert len(picked) == 2 and picked == sorted(picked)
    assert set(speed.select(pairs, modules=["sets"])) == {"sets/tests/test_sets.py"}


def test_combine_pairs_only_tests_passing_and_timed_on_both_engines():
    runs = {
        "sympy": (
            {
                "test_a": {"cpu": [0.4, 0.2], "wall": [0.5, 0.3]},
                "test_b": {"cpu": [1], "wall": [1]},
            },
            {"test_a": "pass", "test_b": "pass", "test_c": "pass"},
        ),
        "sympy_bela": (
            {"test_a": {"cpu": [0.1], "wall": [0.1]}},
            {"test_a": "pass", "test_b": "fail: boom"},
        ),
    }
    rows, excluded = speed.combine(
        "core/tests/test_x.py", ["test_a", "test_b", "test_c"], runs
    )
    assert [r["test"] for r in rows] == ["test_a"]
    assert rows[0]["speedup"] == 2.0  # min CPU: 0.2 / 0.1
    assert rows[0]["module"] == "core" and rows[0]["sympy"]["repeats"] == 2
    reasons = {x["test"]: x["reason"] for x in excluded}
    assert reasons["test_b"] == "sympy_bela: fail: boom"
    assert reasons["test_c"] == (
        "sympy: passed but not timed; sympy_bela: not run (child crashed or timed out)"
    )


def test_speed_report_compares_fastest_passing_sympy_backend():
    # A failed FLINT trial must not discard a valid Python comparison. When
    # both pass, the report must use the faster peer, not the first one run.
    def measured(a, b=None):
        times = {"test_a": a, "test_b": b}
        return (
            {name: {"cpu": [t], "wall": [t]} for name, t in times.items() if t},
            {name: "pass" if t else "fail: boom" for name, t in times.items()},
        )

    runs = {
        "sympy-python": measured(0.8, 0.4),
        "sympy-flint": measured(0.2),
        "sympy_bela": measured(0.1, 0.1),
    }
    rows, excluded = speed.combine("core/tests/test_x.py", ["test_a", "test_b"], runs)
    assert not excluded
    assert [(r["fastest_sympy"], r["speedup"]) for r in rows] == [
        ("sympy-flint", 2.0),
        ("sympy-python", 4.0),
    ]
    assert rows[1]["unpaired"] == ["sympy-flint: fail: boom"]


def test_parse_child_and_summary_statistics():
    out = 'noise\nSPEED {"test": "test_a", "cpu": [0.1], "wall": [0.2]}\nRESULTS {"test_a": "pass"}\n'
    timed, results = speed.parse_child(out)
    assert timed == {"test_a": {"cpu": [0.1], "wall": [0.2]}} and results == {
        "test_a": "pass"
    }

    def row(s, name):
        return {
            "file": "f",
            "test": name,
            "module": "m",
            "speedup": s,
            "sympy": {"cpu": s * 0.01},
            "sympy_bela": {"cpu": 0.01},
        }

    rows = [row(4.0, "a"), row(1.0, "b"), row(0.25, "c")]
    s = speed.summarize(rows)
    assert s["n"] == 3 and s["median"] == 1.0 and s["slower"] == 1
    assert abs(s["geomean"] - 1.0) < 1e-12
    assert [r["test"] for r in speed.slowest(rows)] == ["c"]
    assert speed.slowest(rows, min_cpu=1.0) == []


def test_tests_by_module_ignores_undefined_names():
    defined = {
        "core/tests/test_a.py": {"test_x", "test_y"},
        "sets/tests/test_s.py": {"test_z"},
    }
    passing = [
        "core/tests/test_a.py::test_x",
        "core/tests/test_a.py::test_gone",
        "core/tests/test_a.py::test_x",
    ]
    assert measures.tests_by_module(passing, defined) == {
        "core": [1, 2],
        "sets": [0, 1],
    }


def test_record_table_and_compare(tmp_path):
    correctness = {"tests": {"core": [1, 2], "sets": [3, 4]}, "api": {"core": [5, 10]}}
    speed_total = {"n": 2, "median": 2.0, "geomean": 2.0, "total": 3.0, "slower": 0}
    rec = report.build_record(
        {"commit": "abc"}, correctness, {"core": speed_total}, speed_total
    )
    assert rec["totals"]["tests"] == [4, 6]
    assert rec["modules"]["sets"]["speed"] is None
    assert rec["modules"]["core"]["api"] == [5, 10]
    history = tmp_path / "h.jsonl"
    assert report.last_record(history) is None
    report.append_record(history, rec)
    better = report.build_record(
        {"commit": "def"}, {"tests": {"core": [2, 2], "sets": [3, 4]}}, {}, None
    )
    report.append_record(history, better)
    assert report.last_record(history)["commit"] == "def"
    lines = report.table(better, rec)
    core = next(line for line in lines if line.startswith("core"))
    assert "100.0 (+50.0)" in core
    assert lines[-1].startswith("TOTAL")
