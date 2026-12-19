"""Raw coefficient values must retain their public polynomial/field carriers."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("field", [False, True])
@pytest.mark.parametrize("exponent", [17, 2**64 + 1, 2**128 + 1])
def test_constructed_wide_coefficient_elements(field, exponent):
    def run(M):
        from importlib import import_module

        construct_domain = import_module(
            M.__name__ + ".polys.constructor"
        ).construct_domain
        elements = import_module(
            M.__name__ + (".polys.fields" if field else ".polys.rings")
        )
        element_type = elements.FracElement if field else elements.PolyElement
        x = M.Symbol("x")
        domain, values = construct_domain([x**exponent, x], field=field)
        assert all(isinstance(value, element_type) for value in values)
        assert all(domain.of_type(value) for value in values)
        a, b = values
        return (
            str(domain),
            tuple(str(value) for value in values),
            tuple(str(value.parent()) for value in values),
            tuple(M.srepr(domain.to_sympy(value)) for value in values),
            tuple(M.srepr(value.as_expr()) for value in values),
            M.srepr(domain.to_sympy(a + b)),
            M.srepr(domain.to_sympy(a * b)),
            M.srepr(domain.to_sympy((a + b) - b)),
            M.srepr((-a).as_expr()),
            a.copy() == a,
            hash(a.copy()) == hash(a),
        )

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("exponent", [17, 2**64 + 1, 2**128 + 1])
def test_raw_charpoly_coefficient_elements(exponent):
    def run(M):
        x, t = M.symbols("x t")
        polynomial = M.Matrix([[0, 1, x**exponent], [1, 0, 1], [1, x, 0]]).charpoly(t)
        coefficients = polynomial.rep.to_list()
        return str(polynomial.domain), tuple(
            M.srepr(polynomial.domain.to_sympy(value)) for value in coefficients
        )

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("exponent", [17, 2**64 + 1, 2**128 + 1])
@pytest.mark.parametrize("complex_ground", [False, True])
@pytest.mark.parametrize("form", ["1/(x**N+x)", "x**N/(x+1)", "(x**N+1)/x"])
def test_wide_fraction_denominators_and_public_carriers(exponent, complex_ground, form):
    def run(M):
        from importlib import import_module

        construct_domain = import_module(
            M.__name__ + ".polys.constructor"
        ).construct_domain
        x = M.Symbol("x")
        expression = eval(form, {"x": x, "N": exponent})
        if complex_ground:
            expression *= M.Float("0.125", 60) * M.I
        domain, values = construct_domain([expression, x], field=True)
        a, b = values
        return (
            str(domain),
            str(a),
            M.srepr(a.as_expr()),
            # Source addition with a huge multi-term denominator can spend
            # unbounded time in GCD. Keep the exact live oracle at ordinary
            # degrees; the large additions have a separate identity test.
            M.srepr(domain.to_sympy(a + b)) if exponent == 17 else None,
            M.srepr(domain.to_sympy(a * b)),
            M.srepr(domain.to_sympy(a / b)),
            M.srepr((-a).as_expr()),
            a.copy() == a,
            hash(a.copy()) == hash(a),
            a.numer.is_generator,
            a.numer.is_ground,
            a.numer.is_monomial,
            a.denom.is_generator,
            a.denom.is_ground,
            a.denom.is_monomial,
        )

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("exponent", [2**64 + 1, 2**128 + 1])
@pytest.mark.parametrize("complex_ground", [False, True])
@pytest.mark.parametrize("form", ["1/(x**N+x)", "x**N/(x+1)", "(x**N+1)/x"])
def test_huge_fraction_addition_has_exact_cross_product(exponent, complex_ground, form):
    # Unlike the finite projections above, these source additions do not
    # provide a bounded live oracle. Check the rational identity explicitly;
    # the engine tests also certify coprimality and reject false certificates.
    from sympy_bela.sympy.polys.constructor import construct_domain

    x = sympy_bela.Symbol("x")
    expression = eval(form, {"x": x, "N": exponent})
    if complex_ground:
        expression *= sympy_bela.Float("0.125", 60) * sympy_bela.I
    domain, (a, b) = construct_domain([expression, x], field=True)
    result = a + b
    assert domain.of_type(result)
    numerator, denominator = sympy_bela.fraction(result.as_expr())
    original_numerator, original_denominator = sympy_bela.fraction(a.as_expr())
    difference = sympy_bela.expand(
        numerator * original_denominator
        - (original_numerator + x * original_denominator) * denominator
    )
    assert difference.is_zero is True
