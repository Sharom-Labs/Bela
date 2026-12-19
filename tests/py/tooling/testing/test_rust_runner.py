"""Rust summaries must use existing harness totals, not invent per-test times."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import importlib.util
import json
from contextlib import contextmanager, nullcontext
from types import SimpleNamespace

import pytest


@pytest.fixture
def runner(monkeypatch):
    path = Path(__file__).resolve().parents[4] / "just/testing/test_rust.py"
    monkeypatch.syspath_prepend(str(path.parent))
    spec = importlib.util.spec_from_file_location("rust_runner", path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    # Never take real machine-wide slots inside a test.
    monkeypatch.setattr(module.slots, "build_allot", lambda *a: nullcontext((2, None)))
    return module


OUTPUT = """    Running tests/bessel.rs (target/debug/deps/bessel-1234)
running 1 test
test bessel_vectors ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 10.72s
    Running unittests src/lib.rs (target/debug/deps/bela_core-abcd)
running 2 tests
test a ... ok
test b ... FAILED
test result: FAILED. 1 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.50s
   Doc-tests bela_core
running 0 tests
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
"""


@pytest.mark.parametrize("project_exists", [True, False])
def test_temporary_uv_environments_normalize_to_stable_cargo_inputs(
    runner, tmp_path, monkeypatch, project_exists
):
    if project_exists:
        (tmp_path / ".venv").mkdir()
    scripts = "Scripts" if runner.os.name == "nt" else "bin"
    project_bin = str(tmp_path / ".venv" / scripts)
    results = []
    monkeypatch.setenv("RUSTFLAGS", "--cfg keep_me")
    for name in ["temporary-one", "temporary-two"]:
        active = tmp_path / name
        monkeypatch.setenv("VIRTUAL_ENV", str(active))
        monkeypatch.setenv(
            "PATH",
            runner.os.pathsep.join([str(active / scripts), project_bin, "/usr/bin"]),
        )
        results.append(runner.rust_environment(tmp_path))
    assert results[0] == results[1]
    assert results[0]["RUSTFLAGS"] == "--cfg keep_me"
    if project_exists:
        assert results[0]["VIRTUAL_ENV"] == str(tmp_path / ".venv")
        assert results[0]["PATH"].split(runner.os.pathsep) == [project_bin, "/usr/bin"]
    else:
        assert "VIRTUAL_ENV" not in results[0]
        assert results[0]["PATH"] == "/usr/bin"


def test_harness_totals_and_failures(runner, capsys):
    timings = runner.Timings()
    for line in OUTPUT.splitlines():
        timings.feed(line)
    assert len(timings.rows) == 2
    assert timings.rows[0]["seconds"] == 10.72
    assert timings.rows[0]["test_names"] == ["bessel_vectors"]
    assert timings.rows[1]["failed"] == 1
    timings.report(1)
    output = capsys.readouterr().out
    assert "bessel_vectors" in output
    assert "bela_core-abcd" not in output
    assert "not individual-test timings" in output
    assert "thousands" in output


def test_no_timings_does_not_reuse_stale_data(runner, capsys):
    timings = runner.Timings()
    timings.feed("error: compilation failed")
    timings.report(30)
    assert not timings.rows
    assert "No completed" in capsys.readouterr().out


@pytest.mark.parametrize("vector_timings", [None, "polys", "mp"])
def test_single_execution_forwards_arguments_and_failure(
    runner, tmp_path, monkeypatch, vector_timings
):
    calls = []
    requests = []

    @contextmanager
    def popen(command, **kwargs):
        calls.append((command, kwargs))
        yield SimpleNamespace(
            pid=123, stdout=iter(OUTPUT.splitlines(keepends=True)), wait=lambda: 7
        )

    @contextmanager
    def build_allot(want, label):
        requests.append(want)
        yield 5, None

    monkeypatch.setattr(runner, "ROOT", tmp_path)
    monkeypatch.setattr(runner.slots, "build_allot", build_allot)
    # The outer test run's own allotment caps the runner's test threads.
    monkeypatch.delenv("RUST_TEST_THREADS", raising=False)
    clock = iter([100.0, 100.0, 100.25, 131.0, 140.0])
    monkeypatch.setattr(runner, "perf_counter", lambda: next(clock))
    monkeypatch.setattr(runner.subprocess, "Popen", popen)
    monkeypatch.setattr(
        sys,
        "argv",
        [
            "test_rust.py",
            *([f"--{vector_timings}-vector-timings"] if vector_timings else []),
            "--",
            "-p",
            "bela-mp",
            "--test",
            "bessel",
        ],
    )
    with pytest.raises(SystemExit) as error:
        runner.main()
    assert error.value.code == 7
    assert requests == [None]
    assert len(calls) == 1
    assert calls[0][0] == ["cargo", "test", "-p", "bela-mp", "--test", "bessel"]
    env = calls[0][1]["env"]
    assert env["CARGO_BUILD_JOBS"] == env["RUST_TEST_THREADS"] == "5"
    if vector_timings:
        assert env[f"BELA_{vector_timings.upper()}_VECTOR_TIMINGS"] == "1"
    result = json.loads((tmp_path / "target" / "rust-test-times.json").read_text())
    assert result["wall_time"]["slot_wait_seconds"] == 0.25


@pytest.mark.parametrize("slot_wait", [0.0, 1.0])
def test_wall_accounting_includes_all_harnesses_and_doctest_overhead(
    runner, capsys, slot_wait
):
    timings = runner.Timings()
    timings.harness_seconds = 29.02
    timings.doctest_seconds = 0.02
    timings.doctest_started = 31.0
    totals = runner.accounting(timings, 0.0, 40.0, slot_wait)
    assert totals["reported_harness_seconds"] == 29.02
    assert totals["doctest_overhead_seconds"] == pytest.approx(8.98)
    assert totals["other_seconds"] == pytest.approx(2.0 - slot_wait)
    parts = (
        totals["reported_harness_seconds"]
        + slot_wait
        + totals["doctest_overhead_seconds"]
        + totals["other_seconds"]
    )
    assert parts == pytest.approx(totals["elapsed_seconds"])
    runner.report_accounting(totals)
    output = capsys.readouterr().out
    assert "all harnesses, not just top 30" in output
    assert "40.00s" in output and "29.02s" in output
    assert "waiting for CPU slots" in output


@pytest.mark.parametrize("include_ignored", [False, True])
def test_skip_doctests_bypasses_cache_and_preserves_examples(
    runner, tmp_path, monkeypatch, capsys, include_ignored
):
    calls = []

    def forbidden_cache(*args, **kwargs):
        raise AssertionError("disabled doctests must not scan cache inputs")

    @contextmanager
    def popen(command, **kwargs):
        calls.append(command)
        yield SimpleNamespace(pid=123, stdout=iter([]), wait=lambda: 0)

    monkeypatch.setattr(runner, "ROOT", tmp_path)
    monkeypatch.setattr(runner, "DoctestCache", forbidden_cache)
    monkeypatch.setattr(runner.subprocess, "Popen", popen)
    argv = ["test_rust.py", "--skip-doctests"]
    if include_ignored:
        argv.append("--include-ignored")
    monkeypatch.setattr(sys, "argv", argv)
    with pytest.raises(SystemExit) as error:
        runner.main()
    assert error.value.code == 0
    assert calls == [
        ["cargo", "test", "--tests"]
        + (["--", "--include-ignored"] if include_ignored else []),
        ["cargo", "build", "--profile", "test", "--examples"],
    ]
    assert "Doctests: disabled" in capsys.readouterr().out
    result = json.loads((tmp_path / "target/rust-test-times.json").read_text())
    assert result["doctests_skipped"] is True
    assert result["doctest_cache_hit"] is False


def test_nightly_failure_retry_includes_ignored_tests(runner, tmp_path, monkeypatch):
    @contextmanager
    def popen(command, **kwargs):
        yield SimpleNamespace(
            pid=123,
            stdout=iter(
                [
                    "test corpus_case ... FAILED\n",
                    "error: test failed, to rerun pass `-p kernel --lib`\n",
                ]
            ),
            wait=lambda: 101,
        )

    published = []
    monkeypatch.setattr(runner, "ROOT", tmp_path)
    monkeypatch.setattr(runner.subprocess, "Popen", popen)
    monkeypatch.setattr(
        runner.gate_record, "publish", lambda *args: published.append(args)
    )
    monkeypatch.setattr(
        sys, "argv", ["test_rust.py", "--skip-doctests", "--include-ignored"]
    )
    with pytest.raises(SystemExit) as error:
        runner.main()
    assert error.value.code == 101
    assert published == [
        (
            "rust",
            [
                {
                    "cargo_args": ["-p", "kernel", "--lib", "--", "--include-ignored"],
                    "tests": ["corpus_case"],
                }
            ],
            101,
        )
    ]


def test_build_only_compiles_the_skip_doctests_run(runner, monkeypatch, tmp_path):
    calls, requests = [], []

    @contextmanager
    def build_allot(want, label):
        requests.append(want)
        yield 6, None

    def run(command, **kwargs):
        calls.append((command, kwargs["env"]))
        return SimpleNamespace(returncode=0)

    monkeypatch.setattr(runner, "ROOT", tmp_path)
    monkeypatch.setattr(runner.slots, "build_allot", build_allot)
    monkeypatch.setattr(runner.subprocess, "run", run)
    monkeypatch.setattr(
        sys, "argv", ["test_rust.py", "--skip-doctests", "--build-only"]
    )
    runner.main()
    assert requests == [None, None]
    assert [command for command, _ in calls] == [
        ["cargo", "test", "--tests", "--no-run"],
        ["cargo", "build", "--profile", "test", "--examples"],
    ]
    assert all(env["CARGO_BUILD_JOBS"] == "6" for _, env in calls)
    assert not (tmp_path / "target" / "rust-test-times.json").exists()
    monkeypatch.setattr(sys, "argv", ["test_rust.py", "--build-only"])
    with pytest.raises(SystemExit):
        runner.main()
