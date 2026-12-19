"""Do not expand candidate log terms which completeness will discard."""

import hashlib
import subprocess
import sys

import sympy


def test_reported_cubic_integral_finishes_with_complete_master_form():
    code = """
import sympy_bela.sympy as s
x = s.Symbol('x')
f = (1-x+x**2)/((x**3+x**2+x+1)*(x**3+2*x**2+2*x-1)*(3*x-3))
r = s.integrate(f, x)
print(s.srepr(r))
"""
    completed = subprocess.run(
        [sys.executable, "-c", code],
        check=True,
        capture_output=True,
        text=True,
        timeout=20,
    )
    # Independently computed with pinned master33ba475. Reconstruct using
    # 1.14's constructors solely to keep our target's Add/Mul printer order;
    # no expand/simplify/algebraic normalization or numerical comparison.
    # The digest pins the entire ~20KB,883-operation expression, not just a
    # sample value. Reported >30min in scaling.md, this also exceeded our
    # bounded20s pre-fix probe while building a term completeness discards.
    canonical = sympy.srepr(sympy.sympify(completed.stdout.strip()))
    assert hashlib.sha256(canonical.encode()).hexdigest() == (
        "671463e0f47bf28b25a15c9193b01789f85bc05a340aaaf921cebd36087f7a5e"
    )
