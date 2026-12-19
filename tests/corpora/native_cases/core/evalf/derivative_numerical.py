"""Numerical derivative values and sampled symbolic derivative checks."""

from _native_case_types import E, T

CASES = [
    ("test_derivative_numerically", [E(f), E("x")], {})
    for f in ("sin(x)", "x**3", "exp(x)", "cos(x)")
]
CASES += [
    ("Derivative.doit_numerically", [E(f"Derivative({f}, x)"), E(point)], {})
    for f in ("sin(x)", "x**3", "exp(x)")
    for point in ("1", "1+I")
]
CASES += [
    ("Derivative.doit_numerically", [E("Derivative(sin(x), x, x)"), 1], {}),
    ("Derivative.doit_numerically", [E("Derivative(x*y, x)"), 1], {}),
    ("Derivative.doit_numerically", [E("Derivative(sin(x), x)"), T("1")], {}),
    ("Derivative.doit_numerically", [E("Derivative(sin(x), x)"), E("x")], {}),
]
