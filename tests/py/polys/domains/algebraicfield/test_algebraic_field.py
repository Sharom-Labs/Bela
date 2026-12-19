"""AlgebraicField construction, conversion and printing match SymPy."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from compat_imports import import_compat


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
def test_convert_keeps_standalone_anp_and_ring_scalar_multiplication(library):
    lib = import_compat(library)
    cls = importlib.import_module(library + ".polys.polyclasses").ANP
    ring = importlib.import_module(library + ".polys.rings").ring
    field = lib.QQ.algebraic_field(lib.sqrt(2))
    coefficient = cls([lib.QQ(1)], [lib.QQ(1), lib.QQ(0), lib.QQ(-2)], lib.QQ)
    assert field.convert(coefficient) is coefficient
    parent, x = ring("x", field)
    assert parent.domain_new(coefficient) is coefficient
    assert coefficient * x == x


def test_algebraic_field_conversion_has_real_algebraic_number_state():
    observations = []
    for lib in (sympy, sympy_bela):
        field = lib.QQ.algebraic_field(lib.sqrt(2))
        value = field.to_alg_num(field.from_sympy(1 + lib.sqrt(2)))
        observations.append(
            (str(value), str(value.as_expr()), [str(c) for c in value.coeffs()])
        )
        assert isinstance(value, lib.AlgebraicNumber)
    assert observations[0] == observations[1]


@pytest.mark.parametrize("polynomial", ["x**2 - 2", "x**2 + 1", "x**3 - 2"])
@pytest.mark.parametrize("alias", [None, "alpha"])
def test_alg_field_from_poly_matches_sympy(polynomial, alias, stored_sympy_reference):
    def observe(lib):
        field = lib.QQ.alg_field_from_poly(lib.Poly(polynomial), alias=alias)
        return str(field), str(field.ext.minpoly), str(field.to_sympy(field([1, 1])))

    actual = observe(sympy_bela)
    if alias is None and polynomial == "x**3 - 2":
        expected = tuple(
            stored_sympy_reference(
                "QQ.alg_field_from_poly: field, minimal polynomial and converted element strings",
                {"polynomial": polynomial, "alias": alias, "element": [1, 1]},
                lambda: observe(sympy),
            )
        )
    else:
        expected = observe(sympy)
    assert actual == expected


@pytest.mark.parametrize(
    "source", ["-1/x**Rational(1,3)", "-(x-1)/x**Rational(1,3)", "-1/y**Rational(1,3)"]
)
@pytest.mark.parametrize("existing", [False, True])
def test_parameterized_extension_canonical_sign_error(source, existing):
    def outcome(lib):
        field = lib.QQ.algebraic_field(lib.sqrt(2)) if existing else lib.QQ
        try:
            field.algebraic_field(lib.sympify(source))
        except TypeError as error:
            return type(error).__name__, str(error)
        raise AssertionError("a symbolic parameter is not an algebraic number over QQ")

    assert outcome(sympy_bela) == outcome(sympy)
