"""Wigner, Clebsch-Gordan, Racah and Gaunt coefficients match SymPy."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from compat_imports import import_compat

CASES = [
    ("wigner_3j", (2, 6, 4, 0, 0, 0), {}),
    ("wigner_3j", ("1/2", "1/2", 1, "1/2", "-1/2", 0), {}),
    ("wigner_3j", (3, 2, 1, -1, 1, 0), {}),
    ("wigner_3j", (0, 0.5, 0.5, 0, 0.5, -0.5), {}),
    ("wigner_3j", (2.1, 6, 4, 0, 0, 0), {}),
    ("wigner_3j", ("x", 6, 4, 0, 0, 0), {}),
    ("clebsch_gordan", ("3/2", "1/2", 1, "-1/2", "1/2", 0), {}),
    ("clebsch_gordan", (2, 2, 3, 1, 1, 2), {}),
    ("racah", (3, 3, 3, 3, 3, 3), {}),
    ("racah", (5.5, 7.5, 9.5, 6.5, 8, 9), {}),
    ("racah", (7, 8, 7, 1, 7, 7), {"prec": 4}),
    ("racah", (1, 1, 1, 1, 1, "1/3"), {}),
    ("wigner_6j", (5, 5, 5, 5, 5, 5), {}),
    ("wigner_6j", (3.0, 3, 3.0, 3, 3, 3), {}),
    ("wigner_9j", (3, 3, 2, 3, 3, 2, 3, 3, 2), {}),
    ("wigner_9j", (1, 4, 3, "5/2", 4, "5/2", "5/2", 2, "7/2"), {}),
    ("gaunt", (1, 0, 1, 1, 0, -1), {}),
    ("gaunt", (3, 2, 3, 1, -1, 0), {}),
    ("gaunt", (2, 2, 2, 1, 1, -2), {"prec": 20}),
    ("gaunt", (1, 1, 0, 0, 2, -2), {}),
    ("gaunt", (1.5, 1, 0, 0, 2, -2), {}),
    ("real_gaunt", (2, 2, 2, -2, -2, 0), {}),
    ("real_gaunt", (1, 1, 2, -1, 1, -2), {}),
    ("real_gaunt", (3, 2, 1, 1, -1, -1), {}),
    ("wigner_d_small", ("1/2", "pi/2"), {}),
    ("wigner_d_small", (1, "b"), {}),
    ("wigner_d_small", ("3/2", 0), {}),
    ("wigner_d", (1, "a", "b", "c"), {}),
    ("racah", (2, 2, 2, 2, 2, 2), {}),
]


@pytest.mark.parametrize("index", range(len(CASES)))
def test_wigner_matches_sympy(index):
    name, args, kwargs = CASES[index]

    def run(m):
        w = importlib.import_module(m.__name__ + ".physics.wigner")
        values = [m.S(a) if isinstance(a, str) else a for a in args]
        try:
            return m.srepr(getattr(w, name)(*values, **kwargs))
        except (ValueError, TypeError) as e:
            return type(e).__name__, str(e)

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_actual_wigner_function(lib):
    root = import_compat(lib)
    module = importlib.import_module(f"{lib}.physics.wigner")
    cls = module.Wigner3j
    assert cls(1, 1, 0, 0, 0, 0).doit() == -root.sqrt(3) / 3
    assert (
        cls(root.S.Half, root.S.Half, 0, root.S.Half, -root.S.Half, 0).doit(deep=False)
        == root.sqrt(2) / 2
    )
    symbol = cls(root.Symbol("j"), 1, 0, 0, 0, 0)
    assert symbol.doit() is symbol
    with pytest.raises(ValueError):
        cls(root.Rational(1, 3), 1, 0, 0, 0, 0).doit()


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
def test_wigner3j_is_function_with_class_key(library):
    lib = import_compat(library)
    wigner = importlib.import_module(library + ".physics.wigner")
    assert issubclass(wigner.Wigner3j, lib.Function)
    assert wigner.Wigner3j.class_key() == (4, 0, "Wigner3j")


@pytest.mark.parametrize("half_integer", [False, True])
def test_clebsch_gordan_vanishes_for_large_magnetic_index(half_integer):
    from sympy_bela.sympy.physics.wigner import clebsch_gordan

    if half_integer:
        args = (
            sympy_bela.Rational(3, 2),
            sympy_bela.S.Half,
            -2,
            sympy_bela.Rational(3, 2),
            -sympy_bela.S.Half,
            10**20,
        )
    else:
        args = (3, 1, 1, 3, 1, 5 * 10**19)
    assert clebsch_gordan(*args) == sympy_bela.S.Zero


def test_wigner_3j_checks_magnetic_range_even_when_indices_sum_to_zero():
    from sympy_bela.sympy.physics.wigner import wigner_3j

    m = sympy_bela.Rational(2**65 + 1, 2)
    assert wigner_3j(sympy_bela.S.Half, sympy_bela.S.Half, 1, m, -m, 0) == sympy_bela.S.Zero
