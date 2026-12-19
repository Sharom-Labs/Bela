"""Speed on heavy work: absolute-time headline, slower table, long escalation."""

from __future__ import annotations

import sys
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[4]
sys.path[:0] = [str(ROOT), str(ROOT / "just")]

from just.realworld import _long, _report, _run, _speed  # noqa: E402


@pytest.mark.parametrize("completed", [True, False])
def test_run_memory_does_not_count_peaks_outside_completed_cells(completed):
    events = [
        {"event": "startup", "peak_footprint_bytes": 20},
        {"event": "cell", "index": 0, "window_base_footprint_bytes": 8,
         "window_peak_footprint_bytes": 12, "window_peak_growth_bytes": 4},
        {"event": "cell", "index": 1, "window_base_footprint_bytes": 10,
         "window_peak_footprint_bytes": 15, "window_peak_growth_bytes": 5},
        {"event": "done"} if completed else {"event": "cell-start", "index": 2},
    ]
    run = {"events": events, "status": "exited" if completed else "timeout",
           "returncode": 0 if completed else -9, "process_wall_ns": 0,
           "max_footprint_polled": 20, "load_before": None, "load_after": None}
    got = _run.metrics(run)
    assert got["peak_footprint_bytes"] == 20  # process cap data remains available
    assert got["cell_peak_growth_bytes"] == [4, 5]
    assert got["window_peak_growth_bytes"] == (7 if completed else None)
    assert got["running_cell"] == (None if completed else 2)


def t(key, s, a, klass="identical", s_bound=False, a_bound=False, measured="screen"):
    return {"id": key, "source": "stack", "class": klass, "measured": measured,
            "sympy_s": s, "bela_s": a, "sympy_bound": s_bound, "bela_bound": a_bound,
            "sympy_instructions": None if s_bound else s * 1e9,
            "bela_instructions": None if a_bound else a * 1e9}


def test_long_items_dominate_the_headline_not_the_geomean():
    times = {
        "hour": t("hour", 3600.0, 1800.0),
        "short": t("short", 6.0, 12.0),
        "wrong": t("wrong", 50.0, 1.0, klass="different"),
    }
    h = _speed.headline(times)
    assert h["items"] == 2 and h["not_comparable"] == 1
    assert h["speedup"] == pytest.approx(3606 / 1812)
    assert h["saved_hours"] == pytest.approx(1794 / 3600)
    assert h["geomean"] == pytest.approx(1.0)  # 2x and 0.5x: the per-item view hides the hour


def test_paired_headline_uses_cas_not_program_time_without_hardware_counters():
    samples = [
        {"attempt": 0, "engine": engine, "repeat": repeat, "completed": True,
         "program": {"wall_ns": program * 10**9, "instructions": None},
         "startup": {"instructions": None}, "peak_footprint_bytes": None,
         "cas": {"wall_ns": cas * 10**9, "instructions": None}}
        for engine, program, cas in (("sympy", 10, 5), ("sympy_bela", 20, 1))
        for repeat in (0, 1)
    ]
    paired = _report.item_speed(samples)
    row = _speed.from_paired("mixed", paired, "identical", "stack")
    assert (row["sympy_program_s"], row["bela_program_s"]) == (10, 20)
    assert _speed.headline({"mixed": row})["speedup"] == 5
    assert _speed.headline({"mixed": row})["speedup_instructions"] is None


def test_one_engine_unfinished_gives_bounds_only_when_outputs_agreed():
    times = {
        "won": t("won", 1800.0, 100.0, klass="sympy-error", s_bound=True),
        "crash": t("crash", 1800.0, 0.1, klass="different", s_bound=True),
        "lost": t("lost", 10.0, 300.0, klass="bela-error", a_bound=True),
        "neither": t("neither", 300.0, 300.0, klass="both-fail", s_bound=True, a_bound=True),
    }
    h = _speed.headline(times)
    assert h["bela_finished_only"] == 1 and h["saved_at_least_hours"] == pytest.approx(1700 / 3600)
    assert h["sympy_finished_only"] == 1 and h["lost_at_least_hours"] == pytest.approx(290 / 3600)
    assert h["neither_finished"] == 1 and h["items"] == 0


def test_slower_needs_more_than_a_second_and_five_percent_ranked_by_loss():
    rows = [
        {**t("noise", 10.0, 10.9), "cell": None},  # 0.9 s
        {**t("small", 100.0, 104.0), "cell": None},  # 4 s but 4%
        {**t("real", 100.0, 106.0), "cell": None},
        {**t("cell", 2.0, 3.5), "cell": 3},
        {**t("hang", 1.0, 60.0, a_bound=True), "cell": 7},
        {**t("unknown", 60.0, 90.0, s_bound=True), "cell": None},  # SymPy unfinished: no claim
    ]
    got = _speed.slower(rows)
    assert [r["id"] for r in got] == ["hang", "real", "cell"]
    assert got[0]["lost_s"] == pytest.approx(59.0)


def test_long_times_supersede_paired_and_screening():
    screen = {"x": t("x", 30.0, 30.0, s_bound=True, a_bound=True)}
    paired = {"x": t("x", 20.0, 10.0, measured="paired")}
    record = {"id": "x", "source": "stack", "class": "identical", "limit_s": 1800.0,
              "sympy": {"finished": True, "wall_s": 900.0, "bound_s": None, "cas_s": 730.0},
              "sympy_bela": {"finished": True, "wall_s": 300.0, "bound_s": None, "cas_s": 200.0}}
    merged = _speed.merge(screen, paired, {"x": _speed.from_long(record)})
    assert merged["x"]["sympy_s"] == 730.0 and merged["x"]["measured"] == "long (1800 s)"
    assert merged["x"]["sympy_program_s"] == 900.0
    assert merged["x"]["bela_program_s"] == 300.0


def _r(status, limit, wall=None):
    return {"status": status, "finished": wall is not None, "limit_s": limit, "wall_s": wall,
            "bound_s": None if wall is not None else limit, "instructions": None,
            "retry": status == "timeout"}


def test_escalation_reruns_only_unfinished_engines_bela_first():
    state = {
        "slow-sympy": {"sympy": _r("timeout", 300), "sympy_bela": _r("exited", 300, 20.0)},
        "slow-bela": {"sympy": _r("exited", 300, 20.0), "sympy_bela": _r("timeout", 300)},
        "oom": {"sympy": _r("memory", 300), "sympy_bela": _r("exited", 300, 5.0)},
        "done": {"sympy": _r("exited", 1800, 900.0), "sympy_bela": _r("exited", 1800, 400.0)},
    }
    keys = ["slow-sympy", "slow-bela", "oom", "done", "fresh"]
    assert _long.step_order(state, keys, 1800) == ["slow-bela", "fresh", "slow-sympy"]
    assert not _long.needs(state, "slow-bela", "sympy", 1800)
    assert not _long.needs(state, "slow-bela", "sympy_bela", 300)  # resumed step: already run
    assert _long.ratio(state["slow-bela"]["sympy"], state["slow-bela"]["sympy_bela"]) == (None, "unknown")


def test_long_timeout_only_bounds_cas_from_completed_cells():
    killed = _long.result({"completed": False, "status": "timeout",
                           "program": {"wall_ns": None},
                           "cell_cas": [{"wall_ns": 80_000_000_000}, None]}, 300)
    finished = {**_r("exited", 300, 20.0), "cas_s": 10.0}
    assert _long.ratio(finished, killed) == (8.0, "at least")
    assert _long.ratio(killed, finished) == (1 / 8, "at most")


def test_later_steps_spend_no_sympy_time_where_bela_finished():
    state = {
        "our-win": {"sympy": _r("timeout", 300), "sympy_bela": _r("exited", 300, 20.0)},
        "our-hang": {"sympy": _r("exited", 300, 20.0), "sympy_bela": _r("timeout", 300)},
        "both-slow": {"sympy": _r("timeout", 300), "sympy_bela": _r("timeout", 300)},
        "bela-oom": {"sympy": _r("timeout", 300), "sympy_bela": _r("memory", 300)},
    }
    keys = list(state)
    only = _long.bela_only_at(1, "later")
    assert only and not _long.bela_only_at(0, "later")
    assert _long.step_order(state, keys, 1800, only) == ["our-hang", "both-slow"]
    assert _long.wanted(state, "both-slow", "sympy", 1800, only)  # kept for an exact ratio
    assert not _long.wanted(state, "our-win", "sympy", 1800, only)
    assert not _long.wanted(state, "bela-oom", "sympy", 1800, only)
    never = _long.bela_only_at(1, "never")
    assert _long.step_order(state, keys, 1800, never) == ["our-hang", "both-slow", "our-win", "bela-oom"]


def test_report_warns_for_stale_measured_build_not_current_checkout(tmp_path, monkeypatch):
    import json
    import subprocess

    from just.realworld import _env

    def git(*args, **kwargs):
        return subprocess.check_output(["git", *args], cwd=tmp_path, text=True, **kwargs).strip()

    git("init", "--quiet", "--initial-branch=main")
    history = "".join(
        f"commit refs/heads/main\ncommitter Test <test@example.invalid> {n + 1} +0000\ndata 3\n{n:02}\n\n"
        for n in range(22)
    )
    git("fast-import", "--quiet", input=history)
    monkeypatch.setattr(_env, "ROOT", tmp_path)
    builds = [git("rev-parse", f"main~{age}") for age in (20, 21)]
    dirs = [tmp_path / name for name in ("screen", "paired")]
    for directory, commit in zip(dirs, builds):
        directory.mkdir()
        (directory / "manifest.jsonl").write_text(json.dumps({
            "event": "manifest", "versions": {"bela_source_commit": commit},
        }) + "\n", encoding="utf-8")
    _report.write(dirs[0], dirs[1:])
    report = (dirs[0] / "report.md").read_text(encoding="utf-8")
    assert f"bela build `{builds[0]}` (20 commits behind local `main`)" in report
    assert f"WARNING: Stale bela build `{builds[1]}` — 21 commits behind local `main`" in report
    assert report.index("WARNING") < report.index("## Speed")
    summary = json.loads((dirs[0] / "summary.json").read_text(encoding="utf-8"))
    assert {row["commit"]: row["stale"] for row in summary["bela_builds"]} == dict(zip(builds, (False, True)))
