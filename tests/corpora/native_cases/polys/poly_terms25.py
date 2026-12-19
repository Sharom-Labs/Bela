"""Term wrappers reuse existing ordered monomial/term queries."""

from _native_case_types import P, T

CASES = [
    (name, [poly], kwargs)
    for name in ("Poly.LM", "Poly.LT", "Poly.EM", "Poly.ET")
    for poly in (P("4*x**2 + 2*x*y**2 + x*y + 3*y"), P("x**3 - 2*x + 7"))
    for kwargs in (
        {},
        {"order": T("lex")},
        {"order": T("grlex")},
        {"order": T("grevlex")},
    )
]
