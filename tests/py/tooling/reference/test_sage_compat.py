"""Transport and report tests; the actual Sage run is deliberately opt-in."""

import runpy
import sys
from pathlib import Path

RUNNER = Path(__file__).resolve().parents[4] / "just/reference/sage_compat.py"
runner = runpy.run_path(str(RUNNER))
run_probe = runner["run_probe"]


def _mock_child(source):
    return [sys.executable, "-c", source]


def test_success_preserves_the_selected_provider():
    cmd = _mock_child('print(\'BELA_SAGE_RESULT {"status":"pass"}\')')
    for lane in ("sage-default", "real-sympy", "sympy_bela"):
        row = run_probe(cmd, lane, "integrate-polynomial", 10)
        assert row["status"] == "pass"
        assert row["lane"] == lane
        assert row["wall_seconds"] > 0


def test_timeout_and_bad_protocol_are_failures():
    for cmd, timeout, kind in (
        (_mock_child("import time; time.sleep(60)"), 0.3, "Timeout"),
        (_mock_child("print('BELA_SAGE_RESULT not json')"), 10, "ProtocolError"),
        (_mock_child("raise SystemExit(42)"), 10, "ChildProcessError"),
    ):
        row = run_probe(cmd, "real-sympy", "integrate-polynomial", timeout)
        assert row["status"] == "fail"
        assert row["error_type"] == kind


def test_report_keeps_failure_rows_and_returns_nonzero(tmp_path):
    import json

    output = tmp_path / "nested" / "report.json"
    code = runner["main"](
        [
            "--python",
            sys.executable,
            "--python-arg=-c",
            "--python-arg=raise SystemExit(42)",
            "--lane",
            "real-sympy",
            "--lane",
            "sympy_bela",
            "--case",
            "integrate-polynomial",
            "--report",
            str(output),
        ]
    )
    assert code == 1
    data = json.loads(output.read_text(encoding="utf-8"))
    assert [(r["lane"], r["status"]) for r in data["results"]] == [
        ("real-sympy", "fail"),
        ("sympy_bela", "fail"),
    ]
    assert data["summary"]["sympy_bela"]["fail"] == 1
    assert data["comparison_to_real_sympy"] == []


def test_comparison_keeps_shape_carrier_and_unavailable_outcomes_separate():
    rows = [
        {
            "lane": "real-sympy",
            "case": "shape",
            "status": "pass",
            "actual": "a+b",
            "carrier": "sympy.Add",
        },
        {
            "lane": "sympy_bela",
            "case": "shape",
            "status": "pass",
            "actual": "a+b",
            "carrier": "sympy_bela.Add",
        },
        {
            "lane": "sage-default",
            "case": "shape",
            "status": "pass",
            "actual": "b+a",
            "carrier": "sage.Expr",
        },
    ]
    assert [r["outcome"] for r in runner["compare"](rows)] == [
        "identical",
        "representation+carrier",
    ]
