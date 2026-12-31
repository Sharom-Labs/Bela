"""Do not expand candidate log terms which completeness will discard."""

import subprocess
import sys

import mpmath


def test_reported_cubic_integral_finishes():
    # In a process of its own, because the time without the fix was unbounded.
    code = """
import sympy_bela.sympy as s
x = s.Symbol('x')
f = (1-x+x**2)/((x**3+x**2+x+1)*(x**3+2*x**2+2*x-1)*(3*x-3))
r = s.integrate(f, x)
assert not r.has(s.Integral, s.RootSum)
for a, b in [(2, 3), (-5, -2)]:
    print(s.N(r.subs(x, b) - r.subs(x, a), 30))
"""
    completed = subprocess.run(
        [sys.executable, "-c", code],
        check=True,
        capture_output=True,
        text=True,
        timeout=20,
    )

    def f(x):
        return (1 - x + x**2) / (
            (x**3 + x**2 + x + 1) * (x**3 + 2 * x**2 + 2 * x - 1) * (3 * x - 3)
        )

    values = [
        mpmath.mpmathify(line.replace("*I", "j").replace(" ", ""))
        for line in completed.stdout.split("\n")
        if line
    ]
    with mpmath.workdps(25):
        for value, limits in zip(values, [(2, 3), (-5, -2)], strict=True):
            assert abs(value - mpmath.quad(f, limits)) < 1e-15
