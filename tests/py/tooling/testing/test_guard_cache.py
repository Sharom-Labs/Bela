"""Guard caching detects input edits and does not preserve failures."""

import json
from pathlib import Path

import guard_cache
import guard_runs
import pytest


@pytest.fixture
def cache(monkeypatch, tmp_path):
    paths = [tmp_path / name for name in ("native.so", "runner.py", "passing.txt")]
    for path in paths:
        path.write_bytes(b"initial")
    monkeypatch.setattr(guard_cache, "ROOT", tmp_path)
    monkeypatch.setattr(guard_cache, "_inputs", lambda _: paths)
    monkeypatch.setattr(guard_cache.importlib.metadata, "distributions", list)
    monkeypatch.delenv("BELA_GUARD_PROFILE_DIR", raising=False)
    monkeypatch.setattr(guard_runs, "suite_passing", lambda: ["file::test_x"])
    monkeypatch.delenv(guard_runs.PRESTART, raising=False)
    return paths


def suite(compute, *, mode="cached", slow=False):
    return guard_runs.obtain("suite", {"slow": slow}, compute, mode=mode)


def test_fingerprint_uses_contents_and_run_options(cache):
    count = 0

    def compute():
        nonlocal count
        count += 1
        return {"file": {"test_x": "pass"}, "run": count}

    assert suite(compute)["run"] == 1
    assert suite(compute)["run"] == 1
    for index, path in enumerate(cache, 2):
        path.write_bytes(b"changed")
        assert suite(compute)["run"] == index
    assert suite(compute, slow=True)["run"] == 5


def test_only_complete_successes_are_cached(cache):
    missing = {"file": {}}
    failed = {"file": {"test_x": "fail"}}
    passed = {"file": {"test_x": "pass"}}
    assert suite(lambda: missing) == missing
    assert suite(lambda: failed) == failed
    assert suite(lambda: passed) == passed
    assert suite(lambda: failed, mode="live") == failed
    assert suite(lambda: failed, mode="refresh") == failed
    assert suite(lambda: missing) == missing


def test_prestarted_results_share_the_cache(cache, tmp_path, monkeypatch):
    directory = Path(tmp_path) / "prestarted"
    params = {"slow": False}
    passed = {"file": {"test_x": "pass"}}
    guard_runs.run_prestarted("suite", directory, params, lambda: passed, mode="cached")
    dont_compute = lambda: pytest.fail("recomputed a cache hit")
    assert suite(dont_compute) == passed
    monkeypatch.setenv(guard_runs.PRESTART, str(directory))
    assert suite(dont_compute) == passed


def test_documented_failure_is_cached_but_wrong_outcomes_are_not(cache, monkeypatch):
    node = "file::test_x"
    fingerprint = "fail: AssertionError:  [line 10: assert result == old_answer]"
    page = "docs/known-differences/corrected-series.md"
    monkeypatch.setattr(
        guard_runs,
        "suite_differences",
        lambda: {node: (fingerprint, page, "correct jet")},
    )
    for result in ("pass", "fail: TypeError: unexpected operand", "skip"):
        unexpected = {"file": {"test_x": result}}
        assert suite(lambda value=unexpected: value) == unexpected
        assert guard_runs.guard_failure(node, result, guard_runs.suite_differences())
    documented = {"file": {"test_x": fingerprint}}
    assert suite(lambda: documented) == documented
    assert suite(lambda: pytest.fail("recomputed documented outcome")) == documented


@pytest.mark.parametrize("status", ["fail", "pass", "error"])
def test_documented_doctest_difference_requires_the_recorded_output(status):
    node = "sympy.module.example"
    fingerprint = {"status": "fail", "index": 2, "outcome": "fail", "got": "correct"}
    differences = {node: (fingerprint, "docs/known-differences/example.md", "correct value")}
    actual = {"status": status, "first_failure": fingerprint}
    assert (
        guard_runs.guard_failure(node, actual, differences, doctest=True) is None
    ) == (status == "fail")
    unrelated = {"status": "fail", "first_failure": {**fingerprint, "got": "incorrect"}}
    assert guard_runs.guard_failure(node, unrelated, differences, doctest=True)


def test_source_requote_preserves_the_failure_and_checks_the_new_line(
    tmp_path, monkeypatch
):
    monkeypatch.setattr(guard_runs, "GUARDS", tmp_path)
    node = "some/tests.py::test_root"
    bug = "docs/known-differences/undecided-root.md"
    ledger = tmp_path / "sympy_suite_differences.txt"
    old = "fail: AssertionError:  [line 10: line from the installed file]"
    new = "fail: AssertionError:  [line 10: assert result == expected]"

    def write_requote(old_source):
        correction = {
            "old_source": old_source,
            "new_source": "assert result == expected",
        }
        ledger.write_text(
            f"{node}\t{bug}\t{json.dumps(old)}\tReason.\n"
            f"{node}\t{bug}\t{json.dumps(correction)}\tReason.\n",
            encoding="utf-8",
        )

    write_requote("line from the installed file")
    differences = guard_runs.suite_differences()
    assert guard_runs.guard_failure(node, new, differences) is None
    for unexpected in (
        old,
        new.replace("10:", "11:"),
        new.replace("AssertionError", "TypeError"),
    ):
        assert guard_runs.guard_failure(node, unexpected, differences)

    write_requote("wrong prior line")
    with pytest.raises(ValueError, match="invalid source requote"):
        guard_runs.suite_differences()


def test_resolved_difference_requires_pass(tmp_path, monkeypatch):
    monkeypatch.setattr(guard_runs, "GUARDS", tmp_path)
    node = "some/tests.py::test_root"
    bug = "docs/known-differences/undecided-root.md"
    path = tmp_path / "sympy_suite_differences.txt"
    failure = "fail: NotImplementedError: undecided root"
    path.write_text(
        f'{node}\t{bug}\t"{failure}"\tNo supported result.\n'
        f'{node}\t{bug}\t"pass"\tThe conditional root now passes.\n',
        encoding="utf-8",
    )
    differences = guard_runs.suite_differences()
    assert guard_runs.guard_failure(node, "pass", differences) is None
    assert guard_runs.guard_failure(node, failure, differences)
