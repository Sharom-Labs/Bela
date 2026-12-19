"""Symbol methods against SymPy: ``as_set`` and ``core.symbol.disambiguate``
(nested expressions, symbol facts, existing suffixes, dummies)."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize(
    "text", ["x", "Symbol('x', real=True)", "Symbol('A',commutative=False)"]
)
def test_symbol_as_set(text):
    assert (
        str(sympy_bela.sympify(text).as_set())
        == str(sympy.sympify(text).as_set())
        == "UniversalSet"
    )


def test_disambiguate_preserves_nested_expressions_and_symbol_facts():
    from sympy.core.symbol import disambiguate as reference
    from sympy_bela.sympy.core.symbol import disambiguate

    x, y = sympy_bela.symbols("x y")
    positive = sympy_bela.Symbol("x", positive=True)
    a = disambiguate(x + y, positive + y)
    p, q = sympy.symbols("x y")
    b = reference(p + q, sympy.Symbol("x", positive=True) + q)
    assert isinstance(a, sympy_bela.Tuple)
    assert str(a) == str(b)
    assert any(v.is_positive is True for v in a.free_symbols)


def test_disambiguate_avoids_existing_suffixes_and_removes_dummy():
    from sympy.core.symbol import disambiguate as reference
    from sympy_bela.sympy.core.symbol import disambiguate

    a = disambiguate(
        sympy_bela.Symbol("x"),
        sympy_bela.Symbol("x", positive=True),
        sympy_bela.Symbol("x_1"),
        sympy_bela.Dummy("x"),
    )
    b = reference(
        sympy.Symbol("x"),
        sympy.Symbol("x", positive=True),
        sympy.Symbol("x_1"),
        sympy.Dummy("x"),
    )
    assert str(a) == str(b)
    assert not a.atoms(sympy_bela.Dummy)


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_symbols_ranges_dummies_and_raw_tuples(lib):
    assert tuple(map(str, lib.symbols("x:3"))) == ("x0", "x1", "x2")
    assert tuple(map(str, lib.symbols("a:c"))) == ("a", "b", "c")
    assert lib.Dummy("x") != lib.Dummy("x")
    marker = object()
    value = lib.Tuple(marker, "raw", sympify=False)
    assert value[0] is marker
    assert value[1] == "raw"
    assert lib.Tuple(1, 2) == (1, 2)
    assert tuple(lib.Tuple(1, 2) * 2) == (1, 2, 1, 2)
