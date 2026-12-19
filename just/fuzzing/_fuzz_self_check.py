"""Inline mathematical self-checks: stdlib-only scheduling/reporting helpers.

The existing fuzz worker imports _fuzz_self_check_math, never a new referee
process. A timeout or an unsupported property is not a finding. Only an Arb
ball excluding the claimed value is. Certificates are independent of the
differential allowlist and remain findings even when both libraries agree.
"""

from __future__ import annotations

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import hashlib
import json

VALUE_OPS = {
    "simplify",
    "expand",
    "factor",
    "together",
    "cancel",
    "apart",
    "trigsimp",
    "powsimp",
    "radsimp",
    "nsimplify",
    "rewrite",
}
ANTIDERIVATIVES = {"integrate", "manualintegrate", "heurisch", "risch_integrate"}
SOLVERS = {"solve", "solveset", "nonlinsolve", "roots"}
OPS = (
    VALUE_OPS | ANTIDERIVATIVES | SOLVERS | {"limit", "series", "nseries", "evalf", "N"}
)


def candidate(case):
    return case.get("kind") != "table-c" and supports(case.get("op", ""))


def supports(op):
    return op.removeprefix("@").rsplit(".", 1)[-1] in OPS


def wrong(check):
    return isinstance(check, dict) and any(
        check.get(side, {}).get("status") == "wrong" for side in ("sympy_bela", "sympy")
    )


def run(case, outputs, budget=1.0):
    try:
        from just.fuzzing._fuzz_self_check_math import check
    except ImportError:
        return {"status": "unavailable", "reason": "self-check needs python-flint"}
    return check(case, outputs, budget=budget)


def finding(run):
    """An ordinary backlog-format entry, but never an equality regression."""
    from just.fuzzing._fuzz_report import module

    check, case = run.get("self_check"), run["case"]
    if not wrong(check):
        return None
    minimal = {k: case[k] for k in ("desc", "kind", "op", "arg")}
    digest = hashlib.sha256(json.dumps(minimal, sort_keys=True).encode()).hexdigest()[
        :16
    ]
    return {
        "signature": f"self-check|{case['op']}|{check['family']}|{digest}",
        "severity": "wrong-result",
        "flags": ["self-check"],
        "module": module(case, run["sympy"], run["sympy_bela"]),
        "op": case["op"],
        "minimal": minimal,
        "original": case,
        "sympy": run["sympy"],
        "sympy_bela": run["sympy_bela"],
        "self_check": check,
        "sympy_bug_candidate": check.get("sympy", {}).get("status") == "wrong",
        "sympy_has_same_failure": (
            True
            if all(
                check.get(s, {}).get("status") == "wrong" for s in ("sympy", "sympy_bela")
            )
            else False
            if any(
                check.get(s, {}).get("status") == "passed" for s in ("sympy", "sympy_bela")
            )
            else None
        ),
        "occurrences": 1,
        "shrink_tries": 0,
        "test": (
            f"def test_self_check_{digest}():\n"
            "    import sympy_bela\n"
            "    from just.fuzzing._fuzz_ops import outcome\n"
            "    from just.fuzzing._fuzz_self_check import run\n"
            f"    case = {minimal!r}\n"
            "    observed = outcome(case, sympy_bela)\n"
            "    certificate = run(case, {'sympy_bela': observed}, budget=5)\n"
            "    assert certificate['sympy_bela']['status'] == 'passed'\n"
        ),
    }
