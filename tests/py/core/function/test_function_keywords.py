"""`Function(name, **kwargs)`: keywords that aren't assumptions become
class attributes (`is_real=True`, `fdiff=...`, `eval=...`) of a class of
its own, still an undefined function, as in SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def _results(m):
    x = m.Symbol("x")
    f = m.Function("f")
    f2 = m.Function("f", is_real=True)
    g = m.Function("g", eval=classmethod(lambda cls, a: 2 if a == 1 else None))
    return [
        f2(x).is_complex,
        f2(x) == f(x),
        m.srepr(f2(x)),
        g(1),
        str(g(x)),
        m.srepr(g(x)),
    ]


def test_function_keywords_as_sympy():
    assert _results(sympy_bela) == _results(sympy)


@pytest.mark.parametrize("m", [sympy_bela, sympy])
def test_is_undefined_function(m):
    from importlib import import_module

    function = import_module(m.__name__ + ".core.function")
    f2 = m.Function("f", is_real=True)
    assert isinstance(f2, function.UndefinedFunction)
    assert isinstance(f2(m.Symbol("x")), function.AppliedUndef)


@pytest.mark.parametrize(
    "keywords",
    [{"continuous": True}, {"smooth": 2}, {"sympy_bela": {"continuous": True, "tags": [1]}}],
)
def test_matching_function_keywords_share_symbolic_identity(keywords):
    from copy import deepcopy

    x = sympy_bela.Symbol("x")
    f = sympy_bela.Function("f", **keywords)
    g = sympy_bela.Function("f", **deepcopy(keywords))
    assert f == g
    assert {f: 1}[g] == 1
    assert f(x) - g(x) == 0


def test_function_metadata_order_is_irrelevant_but_values_and_signature_matter():
    x = sympy_bela.Symbol("x")
    f = sympy_bela.Function("f", nargs=1, smooth=2, sympy_bela={"x": 1, "y": 2})
    g = sympy_bela.Function("f", sympy_bela={"y": 2, "x": 1}, smooth=2, nargs=(1,))
    assert f == g
    assert hash(f(x)) == hash(g(x))
    assert f != sympy_bela.Function("f", nargs=1, smooth=3, sympy_bela={"x": 1, "y": 2})
    assert f != sympy_bela.Function("f", nargs=1, smooth=2, sympy_bela={"x": 2, "y": 1})
    assert f != sympy_bela.Function("f", nargs=2, smooth=2, sympy_bela={"x": 1, "y": 2})
    assert f != sympy_bela.Function("f", nargs=1)
