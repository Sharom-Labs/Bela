"""Infrastructure checks: reference caching must never hide a regression."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import json
import os
import subprocess
from concurrent.futures import ThreadPoolExecutor

import pytest
from reference_cache import (
    SEEDS,
    UNSTABLE,
    ReferenceCache,
    digest,
    fresh_sympy,
    reference_identity,
)
from reference_outcome import expected_outcome

IDENTITY = {"hash_seed": "0", "schema": 1, "helper": "v1"}


def make(tmp_path, mode="cached", **changes):
    return ReferenceCache(tmp_path, mode, {**IDENTITY, **changes})


def unexpected():
    raise AssertionError("reference should not run on a cache hit")


def test_warm_hit_and_bela_still_runs(tmp_path):
    cache = make(tmp_path)
    assert cache.expected(["x", "plain"], lambda: "answer") == "answer"
    warm = make(tmp_path)
    expected = warm.expected(["x", "plain"], unexpected)
    assert expected == "answer"
    # The cache doesn't handle equality or store a passing test result.
    got = warm.measure("sympy_bela", ["x", "plain"], lambda: "WRONG")
    with pytest.raises(AssertionError):
        assert got == expected
    assert [e["engine"] for e in warm.events] == ["cache-hit", "sympy_bela"]


@pytest.mark.parametrize("mode", ["live", "refresh"])
def test_bypass(tmp_path, mode):
    make(tmp_path).expected("case", lambda: "old")
    assert make(tmp_path, mode).expected("case", lambda: "new") == "new"
    want = "old" if mode == "live" else "new"
    assert make(tmp_path).expected("case", unexpected) == want


@pytest.mark.parametrize(
    "field", ["helper", "sympy", "mpmath", "python", "hash_seed", "schema"]
)
def test_invalidation(tmp_path, field):
    make(tmp_path).expected("case", lambda: "old")
    value = "42" if field == "hash_seed" else "changed"
    assert make(tmp_path, **{field: value}).expected("case", lambda: "new") == "new"


def test_case_options_are_part_of_key(tmp_path):
    make(tmp_path).expected(["x", "plain"], lambda: "old")
    assert make(tmp_path).expected(["x", "hints"], lambda: "new") == "new"


@pytest.mark.parametrize("bad", ["not JSON", "[]", "{}", '{"key": null}', "checksum"])
def test_corrupt_entry_recomputed(tmp_path, bad):
    cache = make(tmp_path)
    cache.expected("case", lambda: "old")
    path = next(tmp_path.glob("*.json"))
    if bad == "checksum":
        # Well-formed, but the value no longer matches its checksum.
        entry = json.loads(path.read_text())
        entry["value"] = "corrupted"
        bad = json.dumps(entry)
    path.write_text(bad)
    assert cache.expected("case", lambda: "new") == "new"


def test_exceptions_and_error_outcomes_not_cached(tmp_path):
    cache = make(tmp_path)
    with pytest.raises(AssertionError):
        cache.expected("case", unexpected)
    assert not list(tmp_path.glob("*.json"))
    assert cache.expected("case", lambda: "ERR ValueError") == "ERR ValueError"
    assert not list(tmp_path.glob("*.json"))
    assert cache.expected("case", lambda: "valid") == "valid"


def test_compared_oracle_error_outcome_is_cached(tmp_path, monkeypatch):
    # A test that compares SymPy's exception name opts in explicitly.
    assert (
        expected_outcome(make(tmp_path), "case", lambda: "ERR ValueError")
        == "ERR ValueError"
    )
    assert expected_outcome(make(tmp_path), "case", unexpected) == "ERR ValueError"
    assert expected_outcome(make(tmp_path), "ok", lambda: "Integer(1)") == "Integer(1)"
    assert expected_outcome(make(tmp_path), "ok", unexpected) == "Integer(1)"
    # The default path still leaves the same error uncached.
    calls = []
    assert make(tmp_path).expected("case", lambda: calls.append(1) or "ERR ValueError")
    assert calls == [1]
    # A wrong native answer still fails on the hit.
    with pytest.raises(AssertionError):
        assert "ERR TypeError" == expected_outcome(make(tmp_path), "case", unexpected)
    # A crashed or hung oracle raises and is never stored.
    with pytest.raises(subprocess.TimeoutExpired):
        expected_outcome(
            make(tmp_path),
            "hang",
            lambda: (_ for _ in ()).throw(subprocess.TimeoutExpired("sympy", 1)),
        )
    assert expected_outcome(make(tmp_path), "hang", lambda: "ERR Hang") == "ERR Hang"
    # RecursionError depends on the limit, which keys the entry.
    monkeypatch.setattr(sys, "getrecursionlimit", lambda: 123)
    assert (
        expected_outcome(make(tmp_path), "case", lambda: "ERR RecursionError")
        == "ERR RecursionError"
    )


@pytest.mark.parametrize("seed", [None, "random", "", "-1", "4294967296"])
def test_requires_fixed_startup_seed(tmp_path, seed):
    with pytest.raises(ValueError, match="PYTHONHASHSEED"):
        make(tmp_path, hash_seed=seed)
    make(tmp_path, "live", hash_seed=seed)


def test_source_changes_invalidate_identity(tmp_path, monkeypatch):
    monkeypatch.setenv("PYTHONHASHSEED", "0")
    source = tmp_path / "helper.py"
    source.write_text("first")
    before = reference_identity(source)
    source.write_text("second")
    assert before != reference_identity(source)


def test_processes_share_one_reference_computation(tmp_path):
    script = """
import os, sys, time
from pathlib import Path
from reference_cache import ReferenceCache
root = Path(sys.argv[1])
cache = ReferenceCache(root, 'cached', {'hash_seed': '0'})
def compute():
    with (root / 'calls.txt').open('a') as f:
        f.write(f'{os.getpid()}\\n')
    time.sleep(0.1)
    return 'answer'
assert cache.expected(['same', 'case'], compute) == 'answer'
"""
    env = dict(
        os.environ,
        PYTHONPATH=str(Path(__file__).resolve().parents[4] / "tests/py/support"),
    )

    def child(_):
        return subprocess.run(
            [sys.executable, "-c", script, str(tmp_path)],
            env=env,
            check=False,
            capture_output=True,
            text=True,
            timeout=30,
        )

    with ThreadPoolExecutor(max_workers=4) as pool:
        results = list(pool.map(child, range(4)))
    for result in results:
        assert result.returncode == 0, result.stderr
    # One process computed it, under both fresh seeds.
    calls = (tmp_path / "calls.txt").read_text().splitlines()
    assert len(calls) == 2 and len(set(calls)) == 1
    assert len(list(tmp_path.glob("*.json"))) == 1
    assert not list(tmp_path.glob("*.tmp"))


def test_key_is_order_independent_for_mapping():
    assert digest({"a": 1, "b": 2}) == digest({"b": 2, "a": 1})


@pytest.mark.parametrize(
    "value", [None, True, 0, 1.5, "s", "=x", ("a", 1), ["a", (None,)], {"k": {1}}]
)
def test_literal_value_round_trips_exactly(tmp_path, value):
    assert make(tmp_path).expected_value("case", lambda: value) == value
    warm = make(tmp_path).expected_value("case", unexpected)
    assert warm == value and type(warm) is type(value)


@pytest.mark.parametrize("value", ["ERR ValueError", float("nan"), object()])
def test_error_or_unreadable_value_is_not_cached(tmp_path, value):
    assert make(tmp_path).expected_value("case", lambda: value) is value
    calls = []
    again = make(tmp_path).expected_value("case", lambda: calls.append(1) or value)
    assert again is value and calls == [1]


def test_file_encoded_error_is_not_cached(tmp_path):
    def error(value):
        return isinstance(value, tuple) and value[:1] == ("error",)

    value = ("error", "ValueError", "bad")
    assert make(tmp_path).expected_value("case", lambda: value, error) is value
    calls = []
    again = make(tmp_path).expected_value(
        "case", lambda: calls.append(1) or value, error
    )
    assert again is value and calls == [1]
    # A non-error value under the same rule is cached as usual.
    assert make(tmp_path).expected_value("ok", lambda: ("list", ["x"]), error)
    assert make(tmp_path).expected_value("ok", unexpected, error) == ("list", ["x"])


def test_reference_computes_in_fresh_sympy_state(tmp_path):
    from sympy.core.cache import cacheit
    from sympy.core.random import _assumptions_rng, rng

    calls = []

    @cacheit
    def memo(n):
        calls.append(n)
        return n

    memo(1)
    rng.seed(123)
    history = rng.getstate(), _assumptions_rng.getstate()
    rng.random(), _assumptions_rng.random()  # earlier tests' draws

    def compute():
        memo(1)  # a stale memo would skip this call
        return f"{rng.random()!r} {_assumptions_rng.random()!r}"

    before = rng.getstate(), _assumptions_rng.getstate()
    first = make(tmp_path, "live").expected("case", compute)
    # Generators are restored for the test's own draws.
    assert (rng.getstate(), _assumptions_rng.getstate()) == before != history
    assert calls == [1, 1]
    # Any history gives the same answer.
    rng.random()
    memo(1)
    assert make(tmp_path, "live").expected("case", compute) == first
    with fresh_sympy(SEEDS[0]):
        assert compute() == first


def test_non_reproducible_reference_is_flagged_not_cached(tmp_path):
    from sympy.core.random import _assumptions_rng

    def shuffled():
        order = [1, 2, 3, 4, 5, 6, 7, 8]
        _assumptions_rng.shuffle(order)
        return str(order)

    cache = make(tmp_path)
    assert cache.expected("case", lambda: "old") == "old"
    stale = next(tmp_path.glob("*.json"))
    refresh = make(tmp_path, "refresh")
    value = refresh.expected("case", shuffled)
    with fresh_sympy(SEEDS[0]):
        assert value == shuffled()
    # The older answer is gone; nothing replaced it.
    assert not stale.exists() and not list(tmp_path.glob("*.json"))
    record = json.loads((tmp_path / UNSTABLE / stale.name).read_text())
    assert record["case"] == "case" and record["values"][0] == value
    assert record["values"][0] != record["values"][1]
    assert [e["engine"] for e in refresh.events] == ["sympy", "sympy", UNSTABLE]
    # Recomputed (and flagged) on every run.
    calls = []
    again = make(tmp_path).expected("case", lambda: calls.append(1) or shuffled())
    assert again == value and calls == [1, 1]
    # Once it is reproducible, it is cached and the flag cleared.
    assert make(tmp_path).expected("case", lambda: "fixed") == "fixed"
    assert not list((tmp_path / UNSTABLE).glob("*.json"))
    assert make(tmp_path).expected("case", unexpected) == "fixed"


def test_seeding_copies_only_valid_missing_entries(tmp_path):
    from just.reference import seed_reference_cache as seeding

    source = tmp_path / "other" / "target" / "reference-cache"
    make(source).expected("copied", lambda: "answer")
    copied = next(source.glob("*.json"))
    make(source).expected("kept", lambda: "theirs")
    kept = next(p for p in source.glob("*.json") if p != copied)
    (source / ("0" * 64 + ".json")).write_text("not JSON")
    # A valid entry filed under another name is not a hit for that name.
    (source / ("1" * 64 + ".json")).write_text(copied.read_text())
    target = tmp_path / "mine"
    target.mkdir()
    (target / kept.name).write_text("mine")
    assert seeding.seed([tmp_path / "other"], target) == 1
    assert sorted(p.name for p in target.iterdir()) == sorted([copied.name, kept.name])
    assert (target / kept.name).read_text() == "mine"
    assert make(target).expected("copied", unexpected) == "answer"
