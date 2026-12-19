"""An infinite scalar product cannot equal a finite scalar, even at zero."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def expression_for(s, case):
    x, y = s.symbols("x y")
    if case == "minimal":
        return s.Eq(-s.oo * x, 0)
    if case == "original_boolean":
        p = s.Symbol("p", positive=True)
        return s.Or(
            s.Lt(s.Rational(2, 3) * x, s.sqrt(100)),
            s.And(s.true, s.Ne(p, x / s.Integer(0)), y),
        )
    if case == "original_piecewise":
        finite = s.Float("3.14159", 30) * s.Float("2.0e+10") * s.Rational(2, 3)
        return s.Piecewise((-s.oo, s.Eq(-s.oo * x, finite)), (y, True))
    raise AssertionError(case)


@pytest.mark.parametrize("case", ["minimal", "original_boolean", "original_piecewise"])
def test_complete_simplification_matches_live_reference(case):
    expected = sympy.simplify(expression_for(sympy, case))
    actual = sympy_bela.simplify(expression_for(sympy_bela, case))
    assert sympy_bela.srepr(actual) == sympy.srepr(expected)


@pytest.mark.parametrize("power", [1, 4])
def test_boolean_simplification_uses_the_finite_counterpart_proof(power):
    def run(s):
        x, z = s.symbols("x z")
        p = s.Symbol("p", positive=True)
        return s.srepr(s.simplify_logic(s.And(s.Ne(p**power, -s.oo * x), z)))

    assert run(sympy_bela) == "Symbol('z')"
    if power == 1:
        assert run(sympy) == "Symbol('z')"
    else:
        # 1.14 leaves this true predicate unevaluated. This is incomplete
        # simplification, not a wrong Boolean answer or a new bug waiver.
        x, z = sympy.symbols("x z")
        p = sympy.Symbol("p", positive=True)
        expression = sympy.And(sympy.Ne(p**4, -sympy.oo * x), z)
        assert run(sympy) == sympy.srepr(expression)
        assert (p**4).is_finite is True
        # Abstract the known positive finite scalar. Fourth powers cover
        # every positive real, so the independent-symbol proof is exact.
        finite = sympy.Symbol("finite", positive=True)
        assert sympy.simplify_logic(expression.xreplace({p**4: finite})) == z
        for pv in (sympy.S.One, sympy.Integer(2), sympy.Rational(1, 3)):
            for xv in (
                sympy.S.Zero,
                sympy.S.One,
                -sympy.S.One,
                sympy.I,
                sympy.oo,
                sympy.zoo,
            ):
                assert expression.xreplace({p: pv, x: xv}) == z


@pytest.mark.parametrize("lib", [sympy, sympy_bela], ids=lambda lib: lib.__name__)
@pytest.mark.parametrize("infinity", ["oo", "negative_oo", "zoo"])
def test_finite_counterpart_is_excluded_without_assuming_nonzero_factor(lib, infinity):
    x = lib.Symbol("x")
    inf = -lib.oo if infinity == "negative_oo" else getattr(lib, infinity)
    for finite in (lib.S.Zero, lib.S.One, lib.Rational(1, 3), lib.I):
        assert lib.simplify(lib.Eq(inf * x, finite)) == lib.false
        assert lib.simplify(lib.Ne(finite, inf * x)) == lib.true
        for value in (
            lib.S.Zero,
            lib.S.One,
            -lib.S.One,
            lib.I,
            lib.oo,
            -lib.oo,
            lib.zoo,
        ):
            # Multiplication gives infinity or undefined, never a finite value.
            product = inf * value
            assert product.is_finite is not True
            assert lib.Eq(product, finite) == lib.false
    assert lib.srepr(inf * lib.S.Zero) == lib.srepr(lib.nan)


def test_unknown_counterpart_can_itself_be_infinite():
    x, y = sympy_bela.symbols("x y")
    equality = sympy_bela.Eq(sympy_bela.zoo * x, y)
    assert isinstance(equality, sympy_bela.Equality)
    # A finite-only assumption would incorrectly turn this defined equality
    # into False. No such assumption may be made for unrestricted y.
    assert equality.xreplace({x: sympy_bela.S.One, y: sympy_bela.zoo}) == sympy_bela.true
    assert equality.xreplace({x: sympy_bela.S.One, y: sympy_bela.S.One}) == sympy_bela.false


def test_evaluate_false_keeps_the_requested_tree():
    def run(s):
        x = s.Symbol("x")
        equality = s.Eq(s.oo * x, 0, evaluate=False)
        return s.srepr(equality), s.srepr(s.simplify(equality))

    assert run(sympy_bela) == run(sympy)
