"""Continuous fuzz seed 150 case 256: a Groebner basis of a system with an
infinite coefficient (#114)."""

import pytest


@pytest.mark.parametrize("const", ["oo", "-oo", "zoo", "nan"])
def test_a_nonfinite_constant_generates_the_unit_ideal(const):
    import sympy_bela.sympy as sympy_bela

    x, y, e = sympy_bela.symbols("x y e")
    c = sympy_bela.sympify(const)
    for system in ([c, e], [c], [c, x + y]):
        assert list(sympy_bela.groebner(system, x, y)) == [1]


def test_reduction_by_a_nonfinite_coefficient_is_declined():
    import sympy_bela.sympy as sympy_bela

    x, y = sympy_bela.symbols("x y")
    # EX arithmetic would turn x + 1/oo into x: decline instead of a wrong basis.
    with pytest.raises(sympy_bela.polys.polyerrors.CoercionFailed):
        sympy_bela.groebner([sympy_bela.oo * x + 1, y], x, y)


def test_finite_systems_are_unchanged(stored_sympy_reference):
    import sympy_bela.sympy as sympy_bela

    def reference():
        import sympy

        x, y = sympy.symbols("x y")
        return str(sympy.groebner([x**2 + y, x * y - 1], x, y))

    x, y = sympy_bela.symbols("x y")
    assert str(sympy_bela.groebner([x**2 + y, x * y - 1], x, y)) == stored_sympy_reference(
        "str(groebner([x**2 + y, x*y - 1], x, y))", {}, reference
    )
