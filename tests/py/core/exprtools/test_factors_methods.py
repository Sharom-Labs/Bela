"""``Factors``: arithmetic, normal, div, gcd and lcm, and ``_gcd_terms`` over
a generator, against SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from relational_display import assert_relational_display
from sympy.core.exprtools import Factors as Reference
from sympy_bela.sympy.core.exprtools import Factors


def test_factors_shared_methods_and_slots():
    x, y = sympy_bela.symbols("x y")
    f, g = Factors(x**3 / y), Factors(x * y)
    assert str(f.mul(g)) == "Factors({x: 4})"
    assert f * g == f.mul(g)
    assert f / g == f.quo(g)
    assert f % g == f.rem(g)
    assert divmod(f, g) == f.div(g)
    assert f**3 == f.pow(3)
    assert f.pow(True) == f
    assert f.pow(False).is_one
    assert f.gcd(0) == f
    assert isinstance(f.normal(g), tuple)
    assert isinstance(f.mul(g), Factors)
    assert str(f.mul(g).as_expr()) == "x**4"


@pytest.mark.parametrize("name", ["mul", "normal", "div", "quo", "rem", "gcd", "lcm"])
def test_factors_zero_and_symbolic_exponents(name):
    for left in [{}, {"0": "1"}, {"x": "a", "y": "-2"}]:
        for right in [{}, {"0": "1"}, {"x": "a + 1", "z": "3"}]:

            def result(lib, cls, left=left, right=right):
                f = cls({lib.sympify(k): lib.sympify(v) for k, v in left.items()})
                g = cls({lib.sympify(k): lib.sympify(v) for k, v in right.items()})
                try:
                    return str(getattr(f, name)(g))
                except (TypeError, ValueError, ZeroDivisionError) as e:
                    return type(e).__name__, str(e)

            assert_relational_display(result(sympy_bela, Factors), result(sympy, Reference))


def test_gcd_terms_of_a_generator_matches_sympy():
    from sympy.core.exprtools import _gcd_terms as expected_gcd_terms
    from sympy_bela.sympy.core.exprtools import _gcd_terms

    def terms():
        for value in (0, 2, 4):
            yield sympy_bela.Integer(value)

    assert tuple(map(str, _gcd_terms(terms()))) == tuple(
        map(str, expected_gcd_terms(list(map(sympy.Integer, [0, 2, 4]))))
    )
