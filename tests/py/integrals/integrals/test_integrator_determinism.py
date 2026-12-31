"""Integration's result and work do not depend on Python's hash seed."""

import json
import os
import subprocess
import sys
from pathlib import Path

import pytest

CASES = [
    pytest.param(
        "(((sqrt(2)*x + 1)*exp(x) + sqrt(2)*x + x)*"
        "exp(sqrt(2)*log(exp(x) + x)))/(exp(x) + x)",
        None,
        id="fricas-integ-75",
    ),
    pytest.param(
        "((8*x + 16)*log(x)**2 + (8*x**2 + 18*x + 4)*log(x) + "
        "2*x**3 + 5*x**2 + 2*x)/(a*exp(3*log(x) + x) + x)",
        None,
        id="fricas-integ-280",
    ),
    # The ansatz doesn't solve this one: do not build its opaque columns when
    # the constant column is already too large. A later method solves it.
    pytest.param("atan(x + sqrt(1 - x**2))", 8_700_000_000, id="rubi-charlwood-11"),
]

COUNTERS = Path(__file__).resolve().parents[4] / "just" / "benchmarks"
CHILD = """\
import json, sys
sys.path.insert(0, sys.argv[1])
from speed_counters import reader, stamp, delta
import sympy_bela
sympy_bela.install_as_sympy()
from sympy import Symbol, integrate, sympify
x = Symbol('x')
f = sympify(sys.argv[2])
read = reader()
start = stamp(read)
result = integrate(f, x)
instructions = delta(start, read)['instructions']
print(json.dumps([str(result), instructions]))
"""


@pytest.mark.slow
@pytest.mark.parametrize("source,budget", CASES)
def test_integration_has_seed_independent_result_and_work(source, budget):
    runs = [
        json.loads(
            subprocess.run(
                [sys.executable, "-c", CHILD, str(COUNTERS), source],
                env=dict(os.environ, PYTHONHASHSEED=seed, BELA_THREADS="1"),
                capture_output=True,
                text=True,
                check=True,
                # Only for a process that hangs: a busy machine may let one wait.
                timeout=120,
            ).stdout
        )
        for seed in ("0", "1", "2", "3")
    ]
    assert len({output for output, _ in runs}) == 1, runs
    # A/A replays establish the counter's sub-percent floor. Compare retired
    # instructions, not wall time (which varies with scheduling). On hosts
    # without the counter the subprocess completion and output still matter.
    if sys.platform == "darwin":
        instructions = [count for _, count in runs]
        assert max(instructions) <= 1.01 * min(instructions), runs
        if budget is not None:
            assert max(instructions) <= budget, runs
