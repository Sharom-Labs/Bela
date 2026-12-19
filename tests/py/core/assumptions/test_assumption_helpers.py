"""`sympy.core.assumptions`' helpers (`assumptions`, `common_assumptions`,
`failing_assumptions`, `check_assumptions`) and `Symbol._sanitize`
agree with SymPy's."""

from importlib import import_module

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def _a(m):
    return import_module(m.__name__ + ".core.assumptions")


def _results(m):
    a = _a(m)
    x = m.Symbol("x", positive=True)
    y = m.Symbol("y")
    i = m.Symbol("i", integer=True)
    return [
        a.assumptions(m.Symbol("x"), {"commutative": True}),
        a.assumptions(m.Symbol("x"), ["integer"]),
        a.assumptions(m.Symbol("x")),
        a.assumptions(3 + m.I),
        a.assumptions(m.pi),
        a.assumptions(x + 1, ["positive", "real", "zero"]),
        a.common_assumptions([0, 1, 2]),
        a.common_assumptions([0, 1, 2], ["positive", "integer"]),
        a.common_assumptions([0, 1, 2], []),
        a.common_assumptions([], ["integer"]),
        a.failing_assumptions(6 * x + y, **x.assumptions0),
        a.check_assumptions(1, 0),
        a.check_assumptions(1, x),
        a.check_assumptions(-1, 1),
        a.check_assumptions(i, 1),
        a.check_assumptions(m.Dummy(integer=False), integer=True),
        a.check_assumptions(m.Dummy(integer=False), integer=None),
        sorted(a._assume_defined),
    ]


def test_helpers_as_sympy():
    assert _results(sympy_bela) == _results(sympy)


@pytest.mark.parametrize("m", [sympy_bela, sympy])
def test_sanitize(m):
    a = _a(m)
    with pytest.raises(ValueError):
        a.check_assumptions(2, m.Symbol("x"), positive=True)
    d = {"real": 1, "positive": 0, "zero": None}
    m.Symbol._sanitize(d)
    assert d == {"real": True, "positive": False}


@pytest.mark.parametrize("m", [sympy, sympy_bela])
def test_failing_assumptions_of_a_non_basic_holder(m):
    a = _a(m)
    marker = object()

    class Missing(AttributeError):
        pass

    class Holder:
        is_integer = marker

        def _sympy_(self):
            return self

        def __getattr__(self, name):
            raise Missing(name)

    value = Holder()
    assert a.failing_assumptions(value, integer=marker) == {}
    assert a.failing_assumptions(value, integer=True)["integer"] is marker
    assert a.failing_assumptions(value, real=True) == {"real": None}
    assert a.failing_assumptions(2, integer=1) == {"integer": True}


@pytest.mark.parametrize("m", [sympy, sympy_bela])
def test_check_assumptions_rejects_against_with_assume(m):
    class Holder:
        def _sympy_(self):
            return m.Integer(1)

    with pytest.raises(ValueError, match="Expecting `against` or `assume`, not both"):
        _a(m).check_assumptions(Holder(), against=2, integer=True)


@pytest.mark.parametrize("m", [sympy, sympy_bela])
def test_positive_dummy_shifted_cube_is_positive(m):
    pos = m.Dummy(positive=True)
    assert ((pos + 2) ** 3 - m.S.Half).is_positive is True
