"""Numeric work in upstream tests must not be published as CAS work."""

import sys
from pathlib import Path
from types import ModuleType

ROOT = Path(__file__).resolve().parents[4]
sys.path[:0] = [str(ROOT), str(ROOT / "just/slow_review")]

import _test_attribution


def test_numeric_boundaries_leave_symbolic_work_and_hide_mixed_peak(monkeypatch):
    with monkeypatch.context() as patch:
        _exercise_numeric_boundaries(patch)


def _exercise_numeric_boundaries(monkeypatch):
    elapsed = 0

    def advance(amount):
        nonlocal elapsed
        elapsed += amount

    mpmath = ModuleType("mpmath")

    def quad(f):
        advance(13)
        return f(3)

    mpmath.quad = quad
    monkeypatch.setitem(sys.modules, "mpmath", mpmath)
    sympy = ModuleType("sympy")

    def lambdify(*_):
        advance(2)  # building the evaluator remains CAS work
        ns = {"advance": advance}
        exec(  # noqa: S102 - fixture simulates generated source
            compile(
                "def f(x):\n    advance(17)\n    return x*x\n",
                "<lambdifygenerated-test>",
                "exec",
            ),
            ns,
        )
        return ns["f"]

    sympy.lambdify = lambdify
    monkeypatch.setitem(sys.modules, "sympy", sympy)
    module = ModuleType("workload")

    def symbolic_helper():
        # A CAS algorithm can itself call a numeric kernel; keep this cost.
        return mpmath.quad(lambda x: x + 1)

    module.symbolic_helper = symbolic_helper
    exec(  # noqa: S102 - fixture needs the upstream module's globals
        "from sympy import lambdify as compile_expr\n"
        "from mpmath import quad as integrate\n"
        "def workload():\n"
        "    assert symbolic_helper() == 4\n"
        "    f = compile_expr('x', 'x*x', 'mpmath')\n"
        "    assert f(2) == 4 and integrate(f) == 9\n",
        vars(module),
    )
    attribution = _test_attribution.TestAttribution(
        lambda: (2 * elapsed, 3 * elapsed, None, None),
        module,
        clock=lambda: elapsed,
    )
    with attribution:
        module.workload()
    measurements = attribution.measurements(
        {
            "wall_ns": elapsed,
            "instructions": 2 * elapsed,
            "cycles": 3 * elapsed,
            "window_peak_growth_bytes": 20,
            "window_peak_footprint_bytes": 80,
        }
    )
    assert measurements["body_wall_ns"] == 62
    assert measurements["wall_ns"] == 15
    assert measurements["instructions"] == 30
    assert measurements["excluded_wall_ns"] == 47
    assert measurements["body_window_peak_growth_bytes"] == 20
    assert measurements["window_peak_growth_bytes"] is None
    assert module.integrate is mpmath.quad is quad

    # A following item in the same process uses a fresh attribution window.
    with attribution:
        assert symbolic_helper() == 4
    measurements = attribution.measurements(
        {
            "wall_ns": 13,
            "instructions": 26,
            "cycles": 39,
            "window_peak_growth_bytes": 8,
            "window_peak_footprint_bytes": 68,
        }
    )
    assert measurements["wall_ns"] == 13
    assert measurements["window_peak_growth_bytes"] == 8
