"""Stateless Risch helpers; differential-extension state is not projected."""

from _native_case_types import E, P

CASES = [
    ("risch.integer_powers", [[E("x"), E("x/2"), E("x**2+1"), E("2*x/3")]], {}),
    ("risch.integer_powers", [[]], {}),
    ("risch.integer_powers", [[1, 2, E("x"), E("2*x")]], {}),
    ("risch.integer_powers", [], {"exprs": [E("x"), E("x/3")]}),
    ("risch.gcdex_diophantine", [P("x**2+1"), P("x+1"), P("2*x**2+3")], {}),
    ("risch.gcdex_diophantine", [P("x**2-1"), P("x-1"), P("(x-1)*(x+2)")], {}),
    ("risch.as_poly_1t", [E("x**2 + 3/x + 1/x**2"), E("x"), E("z")], {}),
    ("risch.as_poly_1t", [P("x**3+x"), E("x"), E("z")], {}),
    ("risch.as_poly_1t", [E("1/(x+1)"), E("x"), E("z")], {}),
    ("risch.get_case", [P("x"), E("x")], {}),
    ("risch.get_case", [P("1+x**2"), E("x")], {}),
    ("risch.get_case", [P("1+x"), E("x")], {}),
    ("risch.get_case", [P("1+x+x**2"), E("x")], {}),
    ("risch.get_case", [P("y"), E("x")], {}),
    ("risch.get_case", [], {"d": P("x"), "t": E("x")}),
]
