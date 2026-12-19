"""Relations use exact scalar values and retain undetermined symbol domains."""

import pytest
import sympy as oracle
import sympy_bela.sympy as actual


@pytest.mark.parametrize(
    "assumptions",
    [
        {},
        {"real": True},
        {"complex": True},
        {"finite": True},
        {"imaginary": False},
        {"extended_real": True},
        {"hermitian": True},
        {"real": True, "imaginary": False},
        {"integer": True},
        {"integer": False},
        {"rational": True},
        {"rational": False},
        {"irrational": True},
        {"algebraic": True},
        {"positive": True},
        {"negative": True},
        {"nonnegative": True},
        {"nonpositive": True},
        {"nonzero": True},
        {"zero": True},
        {"even": True},
        {"odd": True},
        {"real": False},
        {"finite": False},
        {"infinite": True},
        {"commutative": False},
    ],
)
def test_domain_relations_match_oracle_in_both_directions(assumptions):
    left = actual.Symbol("domain_x", **assumptions)
    right = oracle.Symbol("domain_x", **assumptions)
    for numerator, denominator in [(-3, 1), (0, 1), (2, 1), (-1, 3), (1, 2)]:
        a = actual.Rational(numerator, denominator)
        b = oracle.Rational(numerator, denominator)
        for op in ("Eq", "Ne"):
            for reverse in (False, True):
                value = getattr(actual, op)(*((a, left) if reverse else (left, a)))
                expected = getattr(oracle, op)(*((b, right) if reverse else (right, b)))
                assert str(value) == str(expected), (
                    assumptions,
                    numerator,
                    denominator,
                    op,
                    reverse,
                )


def test_exact_scalar_ordering_and_equality():
    values = [(-(2**200), 1), (-3, 2), (0, 1), (2, 3), (7, 1), (2**300 + 1, 7)]
    for n, d in values:
        for m, e in values:
            left, right = actual.Rational(n, d), actual.Rational(m, e)
            x, y = oracle.Rational(n, d), oracle.Rational(m, e)
            for op in ("Eq", "Ne", "Ge", "Gt", "Le", "Lt"):
                assert bool(getattr(actual, op)(left, right)) == bool(
                    getattr(oracle, op)(x, y)
                )


def test_raw_relations_and_float_special_paths():
    for engine in (actual, oracle):
        for op in ("Eq", "Ne", "Ge", "Gt", "Le", "Lt"):
            constructor = getattr(engine, op)
            raw = constructor(engine.Integer(1), engine.Integer(2), evaluate=False)
            assert raw.func is constructor
            assert raw.args == (engine.Integer(1), engine.Integer(2))
        assert (
            engine.Eq(engine.Tuple(engine.nan), engine.Tuple(engine.nan))
            is engine.false
        )
    for left, right in [("0.5", (1, 2)), ("1.5", (2, 1)), ("-2.0", (-3, 1))]:
        for op in ("Eq", "Ne", "Ge", "Gt", "Le", "Lt"):
            value = getattr(actual, op)(actual.Float(left), actual.Rational(*right))
            expected = getattr(oracle, op)(oracle.Float(left), oracle.Rational(*right))
            assert bool(value) == bool(expected)


def test_symbol_subclasses_and_dummies_keep_their_semantics():
    for engine in (actual, oracle):

        class CustomSymbol(engine.Symbol):
            pass

        x = CustomSymbol("custom_x", real=True)
        assert str(engine.Eq(x, engine.Rational(1, 2))) == "Eq(custom_x, 1/2)"
        dummy = engine.Dummy("d", real=True)
        assert engine.Eq(dummy, 2).func is engine.Eq


def test_unevaluated_equality_integrate():
    def result(lib):
        x = lib.Symbol("x")
        e = lib.Eq(x, x * x, evaluate=False)
        return str(e.integrate((x, 0, 2)))

    assert result(actual) == result(oracle)
