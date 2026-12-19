"""`Poly` from a list or dict of coefficients, as SymPy's `_from_list` and
`_from_dict`: the coefficients make up the domain (a generator among them
is a coefficient), and the `domain` option converts them."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

CASES = {
    "list_ints": lambda m, x, y: m.Poly([1, 2, 3], x),
    "list_gen": lambda m, x, y: m.Poly([x, 1], x),
    "list_other": lambda m, x, y: m.Poly([y, 1], x),
    "list_rational": lambda m, x, y: m.Poly([m.Rational(1, 2), 1], x),
    "list_float": lambda m, x, y: m.Poly([1.5, 2], x),
    "list_zeros": lambda m, x, y: m.Poly([0, 0, 1, 0], x),
    "list_empty": lambda m, x, y: m.Poly([], x),
    "list_tuple": lambda m, x, y: m.Poly((1, 2), x),
    "list_domain": lambda m, x, y: m.Poly([1, 2], x, domain="QQ"),
    "list_field": lambda m, x, y: m.Poly([1, 2], x, field=True),
    "list_bad_domain": lambda m, x, y: m.Poly([m.Rational(1, 2)], x, domain="ZZ"),
    "list_two_gens": lambda m, x, y: m.Poly([1, 2], x, y),
    "list_no_gens": lambda m, x, y: m.Poly([1, 2]),
    "dict_gen": lambda m, x, y: m.Poly({(1,): x, (0,): 1}, x),
    "dict_int_keys": lambda m, x, y: m.Poly({1: x, 0: 3}, x),
    "dict_multi": lambda m, x, y: m.Poly({(1, 0): 2, (0, 2): y, (0, 0): 1}, x, y),
    "dict_zero": lambda m, x, y: m.Poly({(2,): 0, (1,): 1}, x),
    "dict_no_gens": lambda m, x, y: m.Poly({(1,): 1}),
    "from_list": lambda m, x, y: m.Poly.from_list([x, 2], x),
    "from_dict": lambda m, x, y: m.Poly.from_dict({(1,): y}, x),
    "list_sqrt": lambda m, x, y: m.Poly([m.sqrt(2), 1], x),
}


def _run(m, case):
    x, y = m.symbols("x y")
    try:
        p = CASES[case](m, x, y)
        return repr(p), str(p.domain)
    except Exception as e:  # noqa: BLE001
        return type(e).__name__, str(e)


@pytest.mark.parametrize("case", sorted(CASES))
def test_poly_from_coeffs_matches_sympy(case):
    assert _run(sympy_bela, case) == _run(sympy, case)
