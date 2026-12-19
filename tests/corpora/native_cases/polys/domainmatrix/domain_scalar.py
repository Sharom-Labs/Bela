"""DomainScalar construction into exact owned domain elements."""

from _native_case_types import E, K

CASES = [
    ("DomainScalar.from_sympy", [K("DomainScalar"), E(expr)], {})
    for expr in ["0", "1/2", "x+1", "x/2+1", "sqrt(2)", "1/(x+1)"]
]
