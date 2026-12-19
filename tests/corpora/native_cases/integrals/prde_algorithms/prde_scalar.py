"""Stateless parametric Risch real/imaginary decomposition."""

from _native_case_types import E, P

CASES = [
    ("real_imag", [P("x+1"), P("x+2"), E("x")], {}),
    ("real_imag", [P("x**2+x+1"), P("x**2+2*x+2"), E("x")], {}),
    ("real_imag", [P("x**3+2*x"), P("x**2+1"), E("x")], {}),
]

# Seed 1795140855: as_poly(gen) may return None; as_dict then raises.
CASES += [
    ("real_imag", [P(numerator), P(denominator), E("x**2")], {})
    for numerator, denominator in (
        ("(2**64+1)**2+x+1", "x**2+2*x+2"),
        ("x+1", "x**2+1"),
        ("x**2+1", "x+1"),
    )
]
