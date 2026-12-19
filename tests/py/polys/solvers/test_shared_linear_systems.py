"""Linear systems to matrices: inferred polynomial domains compose with the
shared low-level solver, and sympy_dict_to_dm builds the augmented SDM."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as s
import sympy_bela.sympy as sympy_bela
from sympy_bela.sympy.polys.solvers import eqs_to_matrix, solve_lin_sys, sympy_eqs_to_ring


def test_inferred_domain_composes_with_solver():
    a, x, y = s.symbols("a x y")
    equations, parent = sympy_eqs_to_ring([x - y, x + a * y], [x, y])
    assert parent.is_PolynomialRing
    assert solve_lin_sys(equations, parent, _raw=False) == {x: 0, y: 0}
    assert len(solve_lin_sys(equations, parent)) == 2


def test_short_rhs_retains_zero_rows_and_last_duplicate_generator():
    x, y = s.symbols("x y")
    matrix = eqs_to_matrix([{x: 2}, {y: 3}], [4], [x, y], s.ZZ)
    assert matrix.shape == (2, 3)
    assert matrix.to_Matrix() == s.Matrix([[2, 0, -4], [0, 0, 0]])
    matrix = eqs_to_matrix([{x: 2}], [4], [x, x], s.ZZ)
    assert matrix.to_Matrix() == s.Matrix([[0, 2, -4]])


def sympy_dict_to_dm(lib):
    """``polys.matrices.linsolve.sympy_dict_to_dm``: linear equations as
    coefficient dictionaries to an augmented SDM."""
    return importlib.import_module(
        f"{lib.__name__}.polys.matrices.linsolve"
    ).sympy_dict_to_dm


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_sparse_shape_compaction_and_explicit_zero(lib):
    f = sympy_dict_to_dm(lib)
    x, y = lib.symbols("x y")
    out = f([{}, {x: 0}, {y: 2}, {}], [0, 0, 3, 0], [x, y])
    assert type(out).__name__ == "SDM"
    assert out.shape == (4, 3)
    assert str(out.domain) == "QQ"
    assert list(out) == [0, 1]
    assert out[0] == {0: out.domain.zero}
    assert out[1] == {1: out.domain(2), 2: out.domain(-3)}


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_duplicate_symbols_and_short_rhs(lib):
    f = sympy_dict_to_dm(lib)
    x = lib.Symbol("x")
    out = f([{x: 1}, {x: lib.sqrt(2)}], [0], [x, x])
    assert out.shape == (2, 3)
    assert list(out[0]) == [1]
    assert str(out.domain) == "QQ<sqrt(2)>"


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_set_equality_before_sympification(lib):
    f = sympy_dict_to_dm(lib)
    x = lib.Symbol("x")
    assert str(f([{x: 1.0}], [1], [x]).domain) == "QQ"
    assert str(f([{x: lib.Float(1)}], [lib.Integer(1)], [x]).domain) == "RR"


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_missing_symbol_key_is_preserved(lib):
    f = sympy_dict_to_dm(lib)
    x, y = lib.symbols("x y")
    with pytest.raises(KeyError) as exc:
        f([{x: 1}], [0], [y])
    assert exc.value.args == (x,)
