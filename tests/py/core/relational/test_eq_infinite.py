"""`is_eq` with infinite sides (real/imaginary parts, arguments) and with
a denominator that may be infinite, as SymPy decides it; simplification of
comparisons with literal infinite coefficients never cancels them as finite."""

import json
from pathlib import Path

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from relational_display import assert_relational_display

CASES = [
    "Eq(1 + I*oo, I*oo)",
    "Eq(oo*I, zoo)",
    "Eq(oo, zoo)",
    "Eq(-oo, oo*I)",
    "Eq(x*oo, oo)",
    "Eq(x + oo, 0)",
    "Ne(x - oo, 0)",
    "Eq(exp(x) + oo, 1)",
    "Eq(x/y, 1)",
    "Eq(1/x, 0)",
    "Eq(x/(y + 1), 2)",
    "Eq(oo/x, 0)",
    "Eq(2/(p + 1), 3)",
    "Eq((x + 1)/(y - 2), x)",
    "Eq(1/(1/x + 1), 1)",
    "Piecewise((0, Ne(0, -oo + x)), (1, True)).evalf(50)",
]


def _run(m, case):
    ns = public(m)
    ns.update(x=m.Symbol("x"), y=m.Symbol("y"), p=m.Symbol("p", positive=True))
    return m.srepr(eval(case, ns))


@pytest.mark.parametrize("case", CASES)
def test_eq_as_sympy(case):
    assert _run(sympy_bela, case) == _run(sympy, case)


def test_affine_expression_can_specialize_to_directionless_infinity():
    x = sympy_bela.Symbol("x")
    k = sympy_bela.Symbol("k", integer=True)
    ne = sympy_bela.Ne(x - k, sympy_bela.zoo)
    assert ne.xreplace({x: sympy_bela.zoo, k: sympy_bela.S.One}) is sympy_bela.false
    assert ne.xreplace({x: sympy_bela.S.Zero, k: sympy_bela.S.One}) is sympy_bela.true


def test_zoo_comparison_does_not_assume_an_unrestricted_symbol_is_finite():
    x = sympy_bela.Symbol("x")
    r = sympy_bela.Symbol("r", real=True)
    for comparison in (
        sympy_bela.Eq(x, sympy_bela.zoo),
        sympy_bela.Eq(sympy_bela.zoo, x),
    ):
        assert comparison.xreplace({x: sympy_bela.zoo}) is sympy_bela.true
        assert comparison.xreplace({x: sympy_bela.S.Zero}) is sympy_bela.false
    assert (
        sympy_bela.Ne(x, sympy_bela.zoo).xreplace({x: sympy_bela.zoo})
        is sympy_bela.false
    )
    assert sympy_bela.Eq(r, sympy_bela.zoo) is sympy_bela.false


def test_simplify_keeps_the_directionless_infinity_branch():
    x, z = sympy_bela.symbols("x z")
    k = sympy_bela.Symbol("k", integer=True)
    p = sympy_bela.Symbol("p", positive=True)
    antecedent = sympy_bela.ITE(
        sympy_bela.Lt(z + sympy_bela.Float("3.14159"), -sympy_bela.oo),
        sympy_bela.false,
        sympy_bela.Ne(x - k, p / 0),
    )
    answer = sympy_bela.simplify(
        sympy_bela.Implies(antecedent, sympy_bela.sin(p) > 100)
    )
    subs = {
        x: sympy_bela.zoo,
        z: sympy_bela.S.Zero,
        k: sympy_bela.S.One,
        p: sympy_bela.S.One,
    }
    assert answer.xreplace(subs) is sympy_bela.true
    assert answer.xreplace({**subs, x: sympy_bela.S.Zero}) is sympy_bela.false


def test_simplify_keeps_the_shared_zoo_fiber_with_opposite_slopes():
    y = sympy_bela.Symbol("y")
    w = sympy_bela.Symbol("w", nonzero=True)
    unequality = sympy_bela.Ne(w + y, -y / 2)
    result = sympy_bela.simplify(unequality)
    point = {w: sympy_bela.S.One, y: sympy_bela.zoo}
    assert result.xreplace(point) is sympy_bela.false
    assert result.xreplace({**point, y: sympy_bela.S.Zero}) is sympy_bela.true


def test_simplify_boolean_formula_preserves_shared_zoo_comparison():
    x, y, z = sympy_bela.symbols("x y z")
    w = sympy_bela.Symbol("w", nonzero=True)
    expr = sympy_bela.Not(
        sympy_bela.Equivalent(
            z,
            sympy_bela.Ne(w + y, -y / 2),
            sympy_bela.Ne(sympy_bela.sin(sympy_bela.oo), -x),
        )
    )
    point = {
        x: sympy_bela.I,
        y: sympy_bela.zoo,
        z: sympy_bela.true,
        w: sympy_bela.S.One,
    }
    assert expr.xreplace(point) is sympy_bela.true
    assert sympy_bela.simplify(expr).xreplace(point) is sympy_bela.true


DATA = json.loads(
    (Path(__file__).resolve().parent / "data/relational_infinity.json").read_text()
)


def original(module, tag, op):
    x = module.Symbol("x")
    r = module.Symbol("r", real=True)
    a, b = {
        "original": (-module.oo * module.I * x, r),
        "real-infinity": (module.oo * x, r),
        "negative-infinity": (-module.oo * x, r),
        "complex-infinity": (module.zoo * x, r),
        "finite-control": (2 * x, 2 * r),
        "finite-factor": (2 * x, 2 * r + module.oo),
    }[tag]
    return module.simplify(getattr(module, op)(a, b))


def outcome(module, case):
    try:
        return {"result": str(original(module, case["tag"], case["op"]))}
    except Exception as error:  # noqa: BLE001 - compare the error
        return {"error": type(error).__name__, "message": str(error)}


@pytest.mark.parametrize("case", DATA["cases"], ids=lambda c: f"{c['tag']}-{c['op']}")
def test_simplify_infinite_coefficient_comparisons(case):
    actual = outcome(sympy_bela, case)
    if "expected_native" in case:
        assert actual == case["expected_native"]
    else:
        assert_relational_display(actual, case["master"])


@pytest.mark.parametrize("kind", ["Eq", "Ne"])
@pytest.mark.parametrize("factor", ["oo", "-oo", "oo*I", "zoo"])
def test_single_symbol_equality_override_does_not_reintroduce_nan(kind, factor):
    x = sympy_bela.Symbol("x")
    a = sympy_bela.sympify(factor) * x
    result = sympy_bela.simplify(getattr(sympy_bela, kind)(a, 0))
    assert not result.has(sympy_bela.nan)
    if factor in ("oo", "-oo", "zoo"):
        # An ordinary scalar infinity product is either nonfinite or NaN,
        # never zero. This proves a Boolean without dividing by infinity.
        # Pin the complete answer, not merely absence of the old NaN side.
        expected = sympy_bela.false if kind == "Eq" else sympy_bela.true
        assert result is expected
        sx = sympy.Symbol("x")
        assert str(result) == str(
            sympy.simplify(getattr(sympy, kind)(sympy.sympify(factor) * sx, 0))
        )
    else:
        assert result.func is getattr(sympy_bela, kind)
        assert result.lhs - result.rhs in (a, -a)


@pytest.mark.parametrize("kind", ["Eq", "Ne"])
def test_finite_coefficient_cancellation_checked_by_solution(kind):
    x = sympy_bela.Symbol("x")
    expr = getattr(sympy_bela, kind)(2 * x, sympy_bela.oo)
    result = sympy_bela.simplify(expr)
    expected = sympy_bela.true if kind == "Eq" else sympy_bela.false
    assert expr.subs(x, sympy_bela.oo) is expected
    assert result.subs(x, sympy_bela.oo) is expected
    # Keep 1.14's safe cancellation of the FINITE, nonzero coefficient 2.
    assert str(result) == f"{kind}(x, oo)"


def test_nonfinite_safety_still_respects_the_complexity_ratio():
    x = sympy_bela.Symbol("x")
    r = sympy_bela.Symbol("r", real=True)
    expr = -sympy_bela.oo * sympy_bela.I * x < r
    assert sympy_bela.simplify(expr, ratio=0) == expr


@pytest.mark.parametrize("direction", [1, -1])
def test_strict_comparison_with_an_infinite_endpoint_keeps_equality_possible(direction):
    s = sympy_bela
    y = s.Symbol("y", extended_real=True)
    value = direction * s.Abs(y)
    relation = value < s.oo if direction == 1 else value > -s.oo
    assert relation.doit().subs(y, 0) == s.true
    for endpoint in (s.oo, -s.oo):
        assert relation.doit().subs(y, endpoint) == s.false
    r = s.Symbol("r", real=True)
    assert relation.subs(y, r) == s.true


def test_a_symbol_without_assumptions_is_finite_next_to_infinity():
    s = sympy_bela
    x, y = s.symbols("x y")
    assert (s.Abs(y) < s.oo) == s.true
    assert (-s.Abs(y) > -s.oo) == s.true
    assert s.S.Reals.contains(s.Abs(y)) == s.true
    roots = s.solveset(s.Abs(x - 1) - s.Abs(y), x, s.S.Reals)
    assert roots == s.FiniteSet(1 - s.Abs(y), 1 + s.Abs(y))
