"""The matched benchmark uses independent children and never hides test failures."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import importlib.util
import json
import random
from types import SimpleNamespace

import pytest
import sympy_bela._random as native_random
from sympy.core import random as oracle_random


@pytest.fixture
def runner(monkeypatch):
    root = Path(__file__).resolve().parents[4]
    monkeypatch.syspath_prepend(str(root / "just"))
    spec = importlib.util.spec_from_file_location(
        "matched_bench", root / "just/benchmarks/bench_sympy_test.py"
    )
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


@pytest.mark.parametrize("seed", [None, 37])
def test_fresh_children_alternate_engines_and_preserve_samples(
    runner, monkeypatch, tmp_path, seed
):
    output = tmp_path / "timings.json"
    monkeypatch.setattr(
        sys,
        "argv",
        [
            "bench",
            "example.py",
            "test_example",
            "--samples",
            "2",
            "--warm",
            "2",
            "--output",
            str(output),
            *([] if seed is None else ["--seed", str(seed)]),
        ],
    )
    engines = []

    def execute(cmd, **kwargs):
        engine = cmd[cmd.index("--child") + 1]
        ground = kwargs["env"].get("SYMPY_GROUND_TYPES") if engine == "sympy" else None
        engines.append(f"sympy-{ground}" if ground else engine)
        assert kwargs["env"]["PYTHONHASHSEED"] == "0"
        assert kwargs["check"] is True
        assert cmd[cmd.index("--warm") + 1] == "2"
        if seed is None:
            assert "--seed" not in cmd
        else:
            assert cmd[cmd.index("--seed") + 1] == str(seed)
        return SimpleNamespace(
            stdout='MATCHED_TIMES {"cold": 0.01, "warm": [0.001, 0.002], "cpu": {"cold": 0.008, "warm": [0.0008, 0.0016]}}\n',
            stderr="",
        )

    monkeypatch.setattr(runner.slots, "run", execute)
    runner.main()
    # SymPy is timed with both ground types; each sample reverses the order.
    order = ["sympy-python", "sympy-flint", "sympy_bela"]
    assert engines == [*order, *reversed(order)]
    data = json.loads(output.read_text())
    assert data["seed"] == seed
    assert {len(rows) for rows in data["results"].values()} == {2}
    assert set(data["results"]) == set(order)
    assert data["results"]["sympy_bela"][0]["warm"] == [0.001, 0.002]
    assert data["results"]["sympy_bela"][0]["cpu"] == {
        "cold": 0.008,
        "warm": [0.0008, 0.0016],
    }


@pytest.mark.parametrize("seed", [None, 37])
def test_child_records_cpu_and_wall_for_every_invocation(
    runner, monkeypatch, capsys, seed
):
    calls = []
    seeds = []
    monkeypatch.setattr(
        runner, "seed_generators", lambda engine, value: seeds.append((engine, value))
    )
    suite = SimpleNamespace(run_test=lambda fn, framework: fn())
    suite.child = lambda file, only: suite.run_test(lambda: calls.append(1), None)
    monkeypatch.setitem(sys.modules, "sympy_suite", suite)
    wall = iter([0, 2, 3, 7])
    cpu = iter([1, 2, 3, 5])
    monkeypatch.setattr(runner, "perf_counter", lambda: next(wall))
    monkeypatch.setattr(runner, "process_time", lambda: next(cpu))
    runner.child(
        SimpleNamespace(
            child="sympy_bela", file="example.py", test="test_example", warm=1, seed=seed
        )
    )
    payload = capsys.readouterr().out.removeprefix("MATCHED_TIMES ")
    assert json.loads(payload) == {
        "cold": 2,
        "warm": [4],
        "cpu": {"cold": 1, "warm": [2]},
    }
    assert calls == [1, 1]
    assert seeds == ([] if seed is None else [("sympy_bela", 37), ("sympy_bela", 38)])


def test_missing_or_failed_test_is_not_a_timing(runner, monkeypatch):
    monkeypatch.setattr(sys, "argv", ["bench", "example.py", "test_missing"])
    monkeypatch.setattr(
        runner.slots,
        "run",
        lambda *a, **kw: SimpleNamespace(
            stdout='RESULTS {"test_missing": "fail"}', stderr=""
        ),
    )
    with pytest.raises(RuntimeError, match="benchmark failed"):
        runner.main()


def test_same_seed_produces_same_corpus_without_leaking_rng_state(runner):
    # Optional matched-benchmark seeds align data, not just PYTHONHASHSEED.
    ambient = random.getstate()
    oracle_state = oracle_random.rng.getstate()
    assumptions_state = oracle_random._assumptions_rng.getstate()
    native_state = native_random.rng.getstate()
    try:
        corpora = []
        for engine, rng in [("sympy", oracle_random.rng), ("sympy_bela", native_random.rng)]:
            runner.seed_generators(engine, 37)
            corpora.append(
                (
                    [rng.choice("abcdef") for _ in range(100)],
                    [random.randrange(1000) for _ in range(100)],
                )
            )
        assert corpora[0] == corpora[1]
    finally:
        random.setstate(ambient)
        oracle_random.rng.setstate(oracle_state)
        oracle_random._assumptions_rng.setstate(assumptions_state)
        native_random.rng.setstate(native_state)
