"""Borrowed codecs and forced shared kernels choose the same decomposition."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

CASES = [
    ("Expr", lambda s: s.Symbol("x")),
    ("Expr", lambda s: s.Integer(0)),
    ("Expr", lambda s: s.Integer(3)),
    ("Expr", lambda s: s.Rational(-2, 3)),
    ("Expr", lambda s: s.Float(1.25)),
    ("Expr", lambda s: s.Symbol("x") + 3),
    ("Number", lambda s: s.Integer(0)),
    ("Number", lambda s: s.Integer(3)),
    ("Number", lambda s: s.Rational(-2, 3)),
    ("Number", lambda s: s.Float(0)),
    ("Number", lambda s: s.Float(1.25)),
    ("Number", lambda s: s.oo),
    ("Number", lambda s: -s.oo),
    ("Number", lambda s: s.nan),
    ("Add", lambda s: s.Symbol("x") + s.Symbol("y") + 3),
    ("Add", lambda s: s.Symbol("x") + s.Symbol("y")),
    ("Add", lambda s: s.Float(1.25) + s.Symbol("x")),
    ("Add", lambda s: s.Add(s.Integer(0), s.Symbol("x"), evaluate=False)),
    ("Add", lambda s: s.Add(s.Symbol("x"), s.Integer(2), evaluate=False)),
    (
        "Add",
        lambda s: s.Add(
            s.Add(s.Symbol("x"), 2, evaluate=False), s.Symbol("y"), evaluate=False
        ),
    ),
]


def outcome(call):
    try:
        result = call()
    except Exception as error:  # noqa: BLE001 - exact differential outcome
        return "error", type(error).__name__, str(error)
    return "ok", str(result), type(result).__name__, type(result[1]).__name__


@pytest.mark.parametrize(("owner", "make"), CASES)
def test_fast_and_forced_general_agree_with_declared_reference_method(owner, make):
    def run(s):
        e = make(s)
        method = getattr(s, owner).as_coeff_add
        fast = outcome(lambda: method(e))
        # Keyword self bypasses *both* raw/borrowed shortcuts and their cache.
        ordinary = outcome(lambda: method(self=e))
        assert ordinary == fast
        return fast

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize(("owner", "make"), CASES)
@pytest.mark.parametrize("dependency", ["x", "y"])
def test_dependencies_stay_on_the_general_path(owner, make, dependency):
    def run(s):
        method = getattr(s, owner).as_coeff_add
        return outcome(lambda: method(make(s), s.Symbol(dependency)))

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("owner", ["Expr", "Add", "Number"])
def test_binding_errors_are_unchanged(owner):
    def run(s):
        method = getattr(s, owner).as_coeff_add
        return outcome(lambda: method(s.Symbol("x"), invalid=True))

    assert run(sympy_bela) == run(sympy)
