"""The timing report: absolute rankings, cached SymPy references, and ratios only from matched slowdown-sweep timings."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import importlib.util
import json


def test_ratio_ranking_is_separate_from_absolute_ranking(tmp_path, monkeypatch, capsys):
    path = Path(__file__).resolve().parents[4] / "just/testing/test_report.py"
    spec = importlib.util.spec_from_file_location("ratio_report", path)
    report = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(report)
    file = "core/tests/test_example.py"
    guard = tmp_path / "tests" / "py" / "sympy_suite_passing.txt"
    guard.parent.mkdir(parents=True)
    guard.write_text(
        f"{file}::test_long\n{file}::test_relative\n{file}::test_unknown\n"
    )
    ours = tmp_path / "ours.json"
    ours.write_text(
        json.dumps({file: {"test_long": 10, "test_relative": 0.1, "test_unknown": 20}})
    )
    cache = tmp_path / "cache.json"
    cache.write_text(
        json.dumps({"1": {f"{file}::test_long": 2, f"{file}::test_relative": 0.001}})
    )
    monkeypatch.setattr(report, "ROOT", tmp_path)
    monkeypatch.setattr(report, "OURS", ours)
    monkeypatch.setattr(report, "CACHE", cache)
    monkeypatch.setattr(report, "sympy_info", lambda: ("1", tmp_path))

    def no_reference_execution(*args, **kwargs):
        raise AssertionError("ordinary reports must not execute reference timings")

    monkeypatch.setattr(report.subprocess, "run", no_reference_execution)
    before = cache.read_bytes()
    monkeypatch.setattr(sys, "argv", ["test_report.py", "--top", "1"])
    report.main()
    out = capsys.readouterr().out
    assert "test_unknown" in out and "test_relative" not in out
    assert "—" in out and "nans" not in out
    # No ratio against the unmatched cached baselines (100x here) is printed:
    # matched ratios come only from `just slowdown-sweep`.
    assert "Highest" not in out and "100.0x" not in out
    assert "just slowdown-sweep" in out
    assert "--fill-baseline" in out
    assert cache.read_bytes() == before

    sweep = tmp_path / "target" / "slowdown_sweep.json"
    sweep.parent.mkdir()
    row = {"cold": 0.2, "modules": 0, "min": 0.2, "median": 0.2, "repeats": 3}
    slower = {"sympy_bela": row, "sympy": {**row, "min": 0.1}}
    sweep.write_text(json.dumps({f"{file}::test_relative": slower}))
    monkeypatch.setattr(sys, "argv", ["test_report.py", "--top", "3"])
    report.main()
    out = capsys.readouterr().out
    assert "100.0x" not in out
    matched = [line for line in out.splitlines() if line.endswith("::test_relative")]
    assert len(matched) == 2 and all("2.00x" in line for line in matched)
    assert "per-call" in matched[1]


def test_fill_measures_only_missing_baselines_and_reuses_them(tmp_path, monkeypatch):
    from types import SimpleNamespace

    path = Path(__file__).resolve().parents[4] / "just/testing/test_report.py"
    spec = importlib.util.spec_from_file_location("fill_report", path)
    report = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(report)
    file = "core/tests/test_example.py"
    guard = tmp_path / "tests/py/sympy_suite_passing.txt"
    guard.parent.mkdir(parents=True)
    guard.write_text(f"{file}::test_old\n{file}::test_new\n")
    ours = tmp_path / "ours.json"
    ours.write_text(json.dumps({file: {"test_old": 2, "test_new": 4}}))
    cache = tmp_path / "cache.json"
    monkeypatch.setattr(report, "ROOT", tmp_path)
    monkeypatch.setattr(report, "OURS", ours)
    monkeypatch.setattr(report, "CACHE", cache)
    monkeypatch.setattr(report, "sympy_info", lambda: ("1", tmp_path))
    monkeypatch.setattr(sys, "argv", ["test_report.py", "--fill-baseline"])
    calls = []

    def measure(cmd, **kwargs):
        names = cmd[5:]
        calls.append(names)
        return SimpleNamespace(
            stdout="".join("TIMING " + json.dumps([name, 1.0]) + "\n" for name in names)
        )

    monkeypatch.setattr(report.subprocess, "run", measure)
    # Cold cache: every missing function is measured once.
    report.main()
    assert calls == [["test_old", "test_new"]]
    # Warm cache: no reference execution at all.
    report.main()
    assert len(calls) == 1
    # Partial cache: only the newly missing entry is measured.
    data = json.loads(cache.read_text())
    del data["1"][f"{file}::test_new"]
    cache.write_text(json.dumps(data))
    report.main()
    assert calls == [["test_old", "test_new"], ["test_new"]]
    assert json.loads(cache.read_text())["1"] == {
        f"{file}::test_old": 1.0,
        f"{file}::test_new": 1.0,
    }


def test_targeted_fill_only_runs_requested_missing_test(tmp_path, monkeypatch):
    from types import SimpleNamespace

    path = Path(__file__).resolve().parents[4] / "just/testing/test_report.py"
    spec = importlib.util.spec_from_file_location("targeted_report", path)
    report = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(report)
    file = "crypto/tests/test_crypto.py"
    wanted = f"{file}::test_rsa_crt_extreme"
    guard = tmp_path / "tests/py/sympy_suite_passing.txt"
    guard.parent.mkdir(parents=True)
    guard.write_text(f"{wanted}\n{file}::test_other\n")
    ours = tmp_path / "ours.json"
    ours.write_text(json.dumps({file: {"test_rsa_crt_extreme": 0.68, "test_other": 1}}))
    cache = tmp_path / "cache.json"
    monkeypatch.setattr(report, "ROOT", tmp_path)
    monkeypatch.setattr(report, "OURS", ours)
    monkeypatch.setattr(report, "CACHE", cache)
    monkeypatch.setattr(report, "sympy_info", lambda: ("1", tmp_path))
    monkeypatch.setattr(sys, "argv", ["test_report.py", "--fill-baseline-for", wanted])
    calls = []

    def measure(cmd, **kwargs):
        calls.append(cmd[5:])
        return SimpleNamespace(stdout='TIMING ["test_rsa_crt_extreme", 0.65]\n')

    monkeypatch.setattr(report.subprocess, "run", measure)
    report.main()
    report.main()
    assert calls == [["test_rsa_crt_extreme"]]
    assert json.loads(cache.read_text()) == {"1": {wanted: 0.65}}


def test_reference_timer_runs_real_sympy_and_keeps_assertions(tmp_path):
    import subprocess

    root = Path(__file__).resolve().parents[4]
    spec = importlib.util.spec_from_file_location(
        "real_reference_report", root / "just/testing/test_report.py"
    )
    report = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(report)
    marker = tmp_path / "executed.txt"
    source = tmp_path / "test_reference.py"
    source.write_text(
        "from pathlib import Path\nimport sympy\n"
        "def test_pass():\n"
        "    assert sympy.Integer.__module__ == 'sympy.core.numbers'\n"
        "    assert sympy.sqrt(9) == 3\n"
        f"    Path({str(marker)!r}).write_text('real test executed')\n"
        "def test_fail():\n"
        "    assert False, 'assertions must not be disabled'\n"
    )
    result = subprocess.run(
        [
            sys.executable,
            "-c",
            report.SYMPY_TIMER,
            str(root / "bench"),
            str(source),
            "test_pass",
            "test_fail",
        ],
        capture_output=True,
        text=True,
        check=True,
        timeout=30,
    )
    assert marker.read_text() == "real test executed"
    timings = [
        json.loads(line[7:])
        for line in result.stdout.splitlines()
        if line.startswith("TIMING ")
    ]
    assert len(timings) == 1 and timings[0][0] == "test_pass" and timings[0][1] > 0
    assert 'UNAVAILABLE ["test_fail", "AssertionError"' in result.stdout


def test_missing_baselines_are_seeded_from_other_checkouts(
    tmp_path, monkeypatch, capsys
):
    """A fresh worktree reports ratios from baselines other checkouts timed,
    without running SymPy and without replacing its own entries."""
    path = Path(__file__).resolve().parents[4] / "just/testing/test_report.py"
    spec = importlib.util.spec_from_file_location("seed_report", path)
    report = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(report)
    file = "core/tests/test_example.py"
    main, linked = tmp_path / "main", tmp_path / "linked"
    common = main / ".git"
    (common / "worktrees" / "linked").mkdir(parents=True)
    (common / "worktrees" / "linked" / "gitdir").write_text(f"{linked / '.git'}\n")
    (common / "worktrees" / "linked" / "commondir").write_text("../..\n")
    linked.mkdir()
    (linked / ".git").write_text(f"gitdir: {common / 'worktrees' / 'linked'}\n")
    (main / "target").mkdir()
    (main / "target" / "sympy_times.json").write_text(
        json.dumps(
            {
                "1": {f"{file}::test_a": 0.5, f"{file}::test_b": 9.0, "bad": -1},
                "2": {f"{file}::test_c": 1.0},
            }
        )
    )
    guard = linked / "tests" / "py" / "sympy_suite_passing.txt"
    guard.parent.mkdir(parents=True)
    guard.write_text(f"{file}::test_a\n{file}::test_b\n{file}::test_c\n")
    ours = linked / "ours.json"
    ours.write_text(json.dumps({file: {"test_a": 1.0, "test_b": 2.0, "test_c": 3.0}}))
    cache = linked / "target" / "sympy_times.json"
    cache.parent.mkdir()
    cache.write_text(json.dumps({"1": {f"{file}::test_b": 4.0}}))
    assert report.other_checkouts(linked) == [main.resolve()]
    monkeypatch.setattr(report, "ROOT", linked)
    monkeypatch.setattr(report, "OURS", ours)
    monkeypatch.setattr(report, "CACHE", cache)
    monkeypatch.setattr(report, "sympy_info", lambda: ("1", tmp_path))

    def no_reference_execution(*args, **kwargs):
        raise AssertionError("seeding must not execute reference timings")

    monkeypatch.setattr(report.subprocess, "run", no_reference_execution)
    monkeypatch.setattr(sys, "argv", ["test_report.py"])
    report.main()
    out = capsys.readouterr().out
    assert f"   1.00s    0.50s        —  {file}::test_a" in out
    assert json.loads(cache.read_text()) == {
        "1": {f"{file}::test_b": 4.0, f"{file}::test_a": 0.5}
    }


def test_timing_report_does_not_label_unguarded_work_as_guarded(
    tmp_path, monkeypatch, capsys
):
    report_spec = importlib.util.spec_from_file_location(
        "guard_report",
        Path(__file__).resolve().parents[4] / "just/testing/test_report.py",
    )
    report = importlib.util.module_from_spec(report_spec)
    report_spec.loader.exec_module(report)
    guard = tmp_path / "tests" / "py" / "sympy_suite_passing.txt"
    guard.parent.mkdir(parents=True)
    guard.write_text("core/tests/test_example.py::test_guarded\n")
    ours = tmp_path / "ours.json"
    ours.write_text(
        json.dumps(
            {
                "core/tests/test_example.py": {
                    "test_guarded": 1.0,
                    "test_unguarded": 100.0,
                }
            }
        )
    )
    cache = tmp_path / "cache.json"
    cache.write_text(
        json.dumps({"1": {"core/tests/test_example.py::test_guarded": 2.0}})
    )
    monkeypatch.setattr(report, "ROOT", tmp_path)
    monkeypatch.setattr(report, "OURS", ours)
    monkeypatch.setattr(report, "CACHE", cache)
    monkeypatch.setattr(report, "sympy_info", lambda: ("1", tmp_path))
    monkeypatch.setattr(sys, "argv", ["test_report.py"])
    report.main()
    output = capsys.readouterr().out
    assert "test_guarded" in output
    assert "test_unguarded" not in output
    assert "Slowest 1 guarded" in output
