"""A user-defined `NumberSymbol` subclass is a number, as SymPy's own
constants are: term order, `is_number`, coefficients and printing match
SymPy."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def _const(m, metaclass=None):
    numbers = importlib.import_module(m.__name__ + ".core.numbers")
    singleton = importlib.import_module(m.__name__ + ".core.singleton")
    mlib = importlib.import_module("mpmath.libmp")
    metaclass = metaclass or singleton.Singleton

    class Kappa(numbers.NumberSymbol, metaclass=metaclass):
        is_real = True
        is_positive = True
        is_number = True
        __slots__ = ()

        def _as_mpf_val(self, prec):
            return mlib.from_float(2.5, prec)

        def _sympystr(self, printer, *args):
            return "kappa"

    return Kappa()


def _hbar(m):
    return importlib.import_module(m.__name__ + ".physics.quantum.constants").hbar


CASES = {
    "add_order": lambda m, k: [
        12 * m.Symbol("m") * m.Symbol("x") ** 2 / k - 2,
        k + 1,
        3 - k,
    ],
    "ordered_terms": lambda m, k: (m.Symbol("x") + k + 2).as_ordered_terms(),
    "is_number": lambda m, k: [
        (2 * k).is_number,
        (k + m.Symbol("x")).is_number,
        k.is_number,
    ],
    "coeff": lambda m, k: [
        (k * m.Symbol("x")).as_coeff_Mul(),
        (k + m.Symbol("x")).as_independent(m.Symbol("x")),
    ],
    "free": lambda m, k: [
        sorted(map(str, (k * m.Symbol("y")).free_symbols)),
        k.free_symbols,
    ],
    "diff": lambda m, k: [
        (k * m.Symbol("x") ** 2).diff(m.Symbol("x")),
        m.diff(k, m.Symbol("x")),
    ],
    "poly": lambda m, k: [m.Poly(k * m.Symbol("x") + 1, m.Symbol("x")).all_coeffs()],
    "evalf": lambda m, k: [m.N(3 * k), m.N(k / 4 + 1)],
    "powers": lambda m, k: [k**2 / 2, m.sqrt(k * m.Symbol("m")), 1 / k],
}


def _make(m, const):
    if const == "user":
        return _const(m)
    if const == "user_plain":  # an ordinary metaclass
        return _const(m, type)
    return _hbar(m)


@pytest.mark.parametrize("const", ["user", "user_plain", "hbar"])
@pytest.mark.parametrize("case", sorted(CASES))
def test_number_symbol_subclass_matches_sympy(case, const):
    def run(m):
        k = _make(m, const)
        return str(CASES[case](m, k))

    assert run(sympy_bela) == run(sympy)
