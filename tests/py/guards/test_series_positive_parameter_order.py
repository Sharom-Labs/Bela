"""A positive exponent need not meet a positive truncation order."""

import pytest
import sympy_bela.sympy as sr


@pytest.mark.parametrize("entry", ["function", "method"])
def test_retains_exact_monomial_when_order_is_not_proved(entry):
    m = sr
    x = m.Symbol("x")
    p = m.Symbol("p", integer=True, positive=True)
    q = m.Symbol("q", positive=True)

    def series(e, n):
        if entry == "method":
            return e.series(x, 0, n)
        return m.series(e, x, 0, n)

    assert series(x**p, 2) == x**p
    assert series(2 * x**p, 2).subs(p, 1) == 2 * x
    assert series(x**q, 1).subs(q, m.S.Half) == m.sqrt(x)
    assert series(x**p, 1) == m.O(x, x)
    assert series(x ** (p + 1), 2) == m.O(x**2, x)
    assert series(x ** (p + 1), 3) == x ** (p + 1)
    assert series(x ** (p + 1) + m.sin(x), 2) == x + m.O(x**2, x)
    r = series(x**p + m.sin(x), 2)
    assert r.getO() == m.O(x**2, x)
    for value in (1, 2, 4):
        # A retained exact term can be above the cutoff once specialized.
        # Compare the Taylor polynomial after truncating both paths.
        truncate_after = series(r.removeO().subs(p, value), 2).removeO()
        specialize_first = series((x**p + m.sin(x)).subs(p, value), 2).removeO()
        assert truncate_after == specialize_first
        assert r.removeO().subs(p, value) == x**value + x
    assert series(m.sin(x), 2) == x + m.O(x**2, x)


def test_refuses_to_truncate_a_nested_undecided_monomial():
    x = sr.Symbol("x")
    p = sr.Symbol("p", integer=True, positive=True)
    with pytest.raises(NotImplementedError, match="nested positive symbolic power"):
        sr.series(sr.sin(x**p), x, 0, 2)
