"""Primitive-element conversion uses the engine without Python polynomial calls."""

import pytest
from sympy_bela.sympy import CRootOf, Poly, QQ, symbols
from sympy_bela.sympy.polys.constructor import construct_domain
from sympy_bela.sympy.polys.polyerrors import CoercionFailed
from compat_imports import import_compat
from hypothesis import given
from hypothesis import strategies as st


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
def test_primitive_algebraic_numbers_and_one_pass_input(library):
    lib = import_compat(library)
    x = lib.Symbol("x")
    a = lib.AlgebraicNumber(lib.sqrt(2), [2, 3])
    p, coeffs, reps = lib.primitive_element(iter([a]), x, ex=True, polys=True)
    assert str(p) == "Poly(x**2 - 6*x + 1, x, domain='QQ')"
    assert coeffs == [1]
    assert str(reps) == "[[MPQ(1,1), MPQ(0,1)]]"


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
def test_primitive_empty_iterator_differs_from_empty_list(library):
    lib = import_compat(library)
    with pytest.raises(ValueError, match="empty extension"):
        lib.primitive_element([])
    with pytest.raises(IndexError, match="list index out of range"):
        lib.primitive_element(iter([]))


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
def test_primitive_requires_an_iterable_and_strict_sympify(library):
    lib = import_compat(library)
    with pytest.raises(TypeError):
        lib.primitive_element(lib.sqrt(2))
    with pytest.raises(lib.SympifyError):
        lib.primitive_element(["sqrt(2)"])


@pytest.mark.slow
@pytest.mark.parametrize("constant", [1, 3])
def test_rootof_coefficients_coerce_into_their_primitive_field(constant):
    x, y = symbols("x y")
    cubic = x**3 + x + constant
    r, s = (CRootOf(cubic, i) for i in (0, 1))
    field = QQ.algebraic_field(r + 2 * s)
    assert construct_domain([r, s], extension=True) == (
        field,
        [field.from_sympy(r), field.from_sympy(s)],
    )
    assert Poly(r * y + s, y, extension=True) == Poly(r * y + s, y, domain=field)

    # r+s is minus the third root by Vieta. Since the roots are not all
    # real, the cubic is not Galois and one root cannot generate the others.
    smaller = QQ.algebraic_field(r + s)
    assert smaller.ext.minpoly.degree() == 3
    for root in (r, s):
        with pytest.raises(CoercionFailed):
            smaller.from_sympy(root)


@pytest.mark.slow
@given(
    constant=st.sampled_from([1, 3, 4, 5]),
    pair=st.sampled_from([(0, 1), (0, 2), (1, 2)]),
)
def test_rootof_primitive_field_embeddings_preserve_minimal_polynomial(constant, pair):
    x = symbols("x")
    cubic = x**3 + x + constant
    roots = [CRootOf(cubic, i) for i in pair]
    field = QQ.algebraic_field(*roots)
    a, b = map(field.from_sympy, roots)
    assert a != b
    for image in (a, b):
        assert image**3 + image + field(constant) == field.zero
