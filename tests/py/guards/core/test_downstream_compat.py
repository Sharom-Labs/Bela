"""Downstream-library compatibility reductions that are not subclassing:
private helpers and attributes downstream code reads, the install_as_sympy
alias, and foreign expression-like objects."""

import subprocess
import sys

import pytest
import sympy_bela.sympy as s


def test_printer_coefficient_sign():
    from sympy_bela.sympy.core.function import _coeff_isneg

    matrix = s.MatrixSymbol("A", 2, 2)
    assert _coeff_isneg(-s.sqrt(2) * matrix) is True
    assert _coeff_isneg(s.sqrt(2) * matrix) is False
    assert _coeff_isneg(-3 * s.pi) is True
    assert _coeff_isneg(-s.oo) is True
    assert _coeff_isneg(s.Symbol("negative", negative=True)) is False


def test_dense_array_contains_undefined_function_class():
    f = s.Function("f")
    x = s.Symbol("x")
    arr = s.ImmutableDenseNDimArray([f, f(x)])
    assert arr[0] is f
    assert arr[1] == f(x)
    assert arr.free_symbols == {x}


def test_core_greek_alphabet():
    from sympy_bela.sympy.core.alphabets import greeks

    assert greeks == (
        "alpha",
        "beta",
        "gamma",
        "delta",
        "epsilon",
        "zeta",
        "eta",
        "theta",
        "iota",
        "kappa",
        "lambda",
        "mu",
        "nu",
        "xi",
        "omicron",
        "pi",
        "rho",
        "sigma",
        "tau",
        "upsilon",
        "phi",
        "chi",
        "psi",
        "omega",
    )


def test_symbol_sort_key_can_clear_cache():
    t = s.Symbol("theta")
    key = t.sort_key()
    t.sort_key.cache_clear()
    assert t.sort_key() == key


def test_atoms_match_undefined_function_class():
    from sympy_bela.sympy.core.function import AppliedUndef, UndefinedFunction

    f = s.Function("f")
    applied = f(s.Symbol("x"))
    expr = s.Tuple(f, applied)
    assert expr.atoms(UndefinedFunction) == {f}
    assert expr.atoms(AppliedUndef) == {applied}


def test_optional_dependency_loader_on_fresh_import():
    subprocess.run(
        [
            sys.executable,
            "-c",
            (
                "import sympy_bela.sympy as s; import decimal; "
                "assert s.external.import_module('decimal') is decimal"
            ),
        ],
        check=True,
    )


def test_strict_alias_has_function_and_class_docstrings():
    subprocess.run(
        [
            sys.executable,
            "-c",
            """
from sympy_bela import install_as_sympy
install_as_sympy()
import sympy as s
assert 'Expression representing addition' in s.Add.__doc__
assert 'cosine' in s.cos.__doc__
""",
        ],
        check=True,
    )


def test_strict_alias_submodule_does_not_hide_root_function():
    subprocess.run(
        [
            sys.executable,
            "-c",
            """
from sympy_bela import install_as_sympy
install_as_sympy()
import sympy as s
simplify = s.simplify
from sympy.simplify.fu import TR6
assert s.simplify is simplify
assert s.simplify(s.S.Zero) == 0
""",
        ],
        check=True,
    )


def test_strict_alias_keeps_core_sympify_callable_for_matrix_assignment():
    subprocess.run(
        [
            sys.executable,
            "-c",
            """
from sympy_bela import install_as_sympy
install_as_sympy()
import sympy as s
from sympy.core.sympify import converter
assert isinstance(converter, dict)
assert s.core.sympify(1) is s.S.One
matrix = s.zeros(1)
matrix[0, 0] = 3
assert matrix[0, 0] == 3
""",
        ],
        check=True,
    )


@pytest.mark.parametrize("change", ["mutate", "rebind"])
def test_string_printing_respects_changed_abbrev_default(monkeypatch, change):
    from sympy_bela.sympy.physics.units import radian, second
    from sympy_bela.sympy.printing.str import StrPrinter, sstr, sstrrepr

    ratio = radian / second
    assert sstr(ratio) == sstrrepr(ratio) == "radian/second"
    with monkeypatch.context() as patch:
        if change == "mutate":
            patch.setitem(StrPrinter._default_settings, "abbrev", True)
        else:
            patch.setattr(
                StrPrinter,
                "_default_settings",
                dict(StrPrinter._default_settings, abbrev=True),
            )
        assert sstr(ratio, order=None) == "rad/s"
        assert str(ratio) == "rad/s"
        assert sstr(ratio) == sstrrepr(ratio) == "rad/s"
        assert (
            sstr(ratio, abbrev=False)
            == sstrrepr(ratio, abbrev=False)
            == "radian/second"
        )
    assert sstr(ratio) == sstrrepr(ratio) == "radian/second"


def test_factor_rebuilds_foreign_expression_like_object():
    from sympy_bela.sympy import S, factor, symbols

    x = symbols("x")

    class Wrapper:
        def __init__(self, inner):
            self.inner = inner

        def __getattr__(self, name):
            return getattr(self.inner, name)

    expr = Wrapper((x**2 - 1) / x)
    assert factor(expr) == (x - S.One) * (x + S.One) / x


def test_poly_coefficients_use_rational_protocol():
    from sympy_bela.sympy import Poly, Rational, symbols, sympify

    class Wrapped:
        __sympy__ = is_Rational = is_commutative = True

        def __init__(self, p, q=1):
            self.p, self.q = p, q
            self.is_Integer = q == 1

    x = symbols("x")
    coeffs = [Wrapped(3), Wrapped(1, 2)]
    assert Poly(sympify(coeffs), x) == Poly(3 * x + Rational(1, 2), x)
