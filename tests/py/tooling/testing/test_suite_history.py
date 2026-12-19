"""A guarded SymPy test's outcome must not depend on the tests run before it
in its child process (the guard splits slow files by last run's times)."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import json
import os
import subprocess

ROOT = Path(__file__).resolve().parents[4]

# SymPy's test_systems.py::test_linodesolve assertion (upstream line 1957).
# Its two integration constants are Dummies numbered consecutively; names
# compare as strings, so Dummy_99 sorts after Dummy_100 and C1/C2 swap
# when the counter crosses a power of ten (in SymPy too).
TARGET = """
from sympy import Dummy, Matrix, symbols
from sympy.solvers.ode.ode import constant_renumber
from sympy.solvers.ode.systems import linodesolve

t, C1, C2 = symbols("t C1 C2")


def test_burn_dummies():
    while Dummy._count < 99:
        Dummy()


def test_linodesolve_constants():
    A1 = Matrix([[1, -1], [1, -1]])
    b1 = Matrix([15*t - 10, -15*t - 5])
    sol1 = [C1 + C2*t + C2 - 10*t**3 + 10*t**2 + t*(15*t**2 - 5*t) - 10*t,
            C1 + C2*t - 10*t**3 - 5*t**2 + t*(15*t**2 - 5*t) - 5*t]
    assert constant_renumber(linodesolve(A1, t, b=b1, type="type2", doit=True),
                             variables=[t]) == sol1
"""


def test_guard_child_restores_dummy_counter_between_tests(tmp_path):
    path = tmp_path / "test_history_target.py"
    path.write_text(TARGET)
    env = dict(os.environ, PYTHONHASHSEED="0")
    p = subprocess.run(
        [sys.executable, str(ROOT / "bench" / "sympy_suite.py"), "--child", str(path)],
        capture_output=True,
        text=True,
        env=env,
        check=False,
        timeout=600,
    )
    line = next(x for x in p.stdout.splitlines() if x.startswith("RESULTS "))
    results = json.loads(line.removeprefix("RESULTS "))
    assert results == {
        "test_burn_dummies": "pass",
        "test_linodesolve_constants": "pass",
    }, p.stderr[-2000:]
