"""Exact independent follow-up of eager autonomous harmonic-oscillator output."""

import json
from pathlib import Path

import pytest
import sympy as s

from just.benchmarks.cas_suite.ode_syntax import Constructor

_ROWS = [
    json.loads(line)
    for line in Path(__file__)
    .with_name("data")
    .joinpath("autonomous_oscillator.jsonl")
    .read_text()
    .splitlines()
]


def _defects(ode, f, rhs, anchor, value, slope):
    (x,) = f.args
    source = ode.xreplace(
        {f: rhs, f.diff(x): rhs.diff(x), f.diff(x, 2): rhs.diff(x, 2)}
    )
    return tuple(
        s.simplify(s.expand_complex(expr))
        for expr in (
            source,
            rhs.subs(x, anchor) - value,
            rhs.diff(x).subs(x, anchor) - slope,
        )
    )


@pytest.mark.parametrize("entry", _ROWS, ids=[entry["case"] for entry in _ROWS])
def test_saved_eager_candidate_matches_the_real_solution_and_rejects_mutations(entry):
    assert s.__version__ == "1.14.0"
    x = s.Symbol("x", real=True)
    f = s.Function("y")(x)
    ode = f.diff(x, 2) + f
    candidate = Constructor(s).candidate(entry["candidate"])
    assert candidate.lhs == f
    rhs = candidate.rhs
    # The saved candidates are sums of entire exponentials in x. The complex
    # presentation does not make their sum nonreal on the real axis.
    value, slope = {"regular": (0, 1), "turning": (1, 0)}[entry["case"]]
    assert s.simplify(s.expand_complex(rhs) - value * s.cos(x) - slope * s.sin(x)) == 0
    assert _defects(ode, f, rhs, 0, value, slope) == (0, 0, 0)
    assert _defects(ode, f, rhs + s.cos(x), 0, value, slope) == (0, 1, 0)
    assert _defects(ode, f, rhs + s.sin(x), 0, value, slope) == (0, 0, 1)
    assert _defects(ode, f, rhs + x**2, 0, value, slope) == (x**2 + 2, 0, 0)
