"""calculus.util (lcim, periodicity, AccumulationBounds union/intersection),
euler_equations and monotonicity_helper: table-fuzzer findings
(docs/notes/fuzz-table-2026-11-17.md) where bela gives SymPy's result or
raises its exception, through the catalog runner and the C parity check."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3]))
sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "just"))


import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from _native_case_types import E

from just.capi.gen_capi_native_tests import call

CASES = [
    # all() of nothing is true, then factors_num[0] (was a panic).
    ("lcim", [E("()")], {}),
    ("lcim", [E("(pi, pi/2)")], {}),
    # C dispatches on the name: oo has no union/intersection (C panic).
    ("AccumulationBounds.union", [E("oo"), E("AccumBounds(1, 3)")], {}),
    ("AccumulationBounds.intersection", [E("oo"), E("AccumBounds(1, 3)")], {}),
    ("AccumulationBounds.union", [E("AccumBounds(0, 2)"), E("AccumBounds(1, 3)")], {}),
]


@pytest.mark.parametrize("op,args,kwargs", CASES)
def test_catalog_findings(op, args, kwargs):
    assert call(sympy_bela, op, args, kwargs) == call(sympy, op, args, kwargs)


@pytest.mark.parametrize("op,args,kwargs", CASES)
def test_catalog_findings_through_c(op, args, kwargs):
    from just.native import native_parity

    outcomes = native_parity.case_outcomes(op, args, kwargs)
    if outcomes is not None:
        py, c = outcomes
        assert py == c


@pytest.mark.parametrize(
    "op,args",
    [
        # `lcm_list` starts from the first number as it is: one negative
        # period keeps its sign.
        ("lcim", [E("(pi / -2,)")]),
        ("lcim", [E("[pi / -2, pi]")]),
        ("lcim", [E("[Rational(-3, 4)]")]),
        # Any expression of NumberKind is substituted by a real Dummy
        # (was NotImplementedError for a non-Symbol).
        ("periodicity", [E("sin(4 * x)"), E("x ** 2")]),
        ("periodicity", [E("sin(x + 1)"), E("x + 1")]),
        # A parsed `f(x)` nested in the Lagrangian is a Function for
        # `L.atoms(Function)` (its class is made on conversion).
        ("euler_equations", [E("f(x).diff(x)**2/2")]),
    ],
)
def test_lcim_periodicity_euler_equations(op, args):
    assert call(sympy_bela, op, args, {}) == call(sympy, op, args, {})


@pytest.mark.parametrize(
    "args", [["2", "E"], ["sin(2*pi*x)", "pi"], ["sin(x)", "x + 1"]]
)
def test_periodicity_symbol_kind_through_c(args):
    # A NumberKind expression as `symbol` is decided by the engine's kind
    # (C has no `kind` attribute: it raised "Cannot use symbol of kind
    # Exp1").
    from just.native import native_parity

    argv = [E(a) for a in args]
    assert call(sympy_bela, "periodicity", argv, {}) == call(sympy, "periodicity", argv, {})
    outcomes = native_parity.case_outcomes("periodicity", argv, {})
    if outcomes is not None:
        py, c = outcomes
        assert py == c


@pytest.mark.parametrize(
    "op,args",
    [
        # `tuple(L.atoms(Function))` is a set in SymPy (its order left to
        # PYTHONHASHSEED); both adapters sort it canonically, so C and
        # Python agree on the first function (TypeError vs ValueError).
        ("euler_equations", [E("f(x).diff(x)**2/2 + sin(S.Half)")]),
        ("euler_equations", [E("f(x).diff(x)**2/2 + exp(x)")]),
        ("euler_equations", [E("f(x)**2 + g(x)**2")]),
        # Calling the predicate Lambda with the wrong arity is SymPy's
        # BadArgumentsError in C too (was a plain TypeError).
        ("monotonicity_helper", [E("x**2"), E("Lambda((x, y), x > 0)")]),
    ],
)
def test_euler_equations_and_monotonicity_helper_through_c(op, args):
    from just.native import native_parity

    outcomes = native_parity.case_outcomes(op, args, {})
    if outcomes is not None:
        py, c = outcomes
        assert py == c


def test_monotonicity_helper_lambda_arity():
    # Calling the predicate Lambda with the wrong arity is SymPy's
    # BadArgumentsError (bare Lambda arity: upstream test_Lambda).
    args = [E("x**2"), E("Lambda((x, y), x > 0)")]
    assert call(sympy_bela, "monotonicity_helper", args, {}) == (
        "BadArgumentsError",
        "Lambda((x, y), 0 < x) takes exactly 2 arguments (1 given)",
    )
