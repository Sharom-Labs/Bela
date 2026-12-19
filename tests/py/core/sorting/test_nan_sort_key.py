"""SymPy master #30344: NaN has a sortable key, not a numeric ordering."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import json

import pytest
import sympy
import sympy_bela.sympy as S
from core_adoption_expectations import adopted_expected, load_adoptions

from just.fuzzing._fuzz_allow import normalize
from just.fuzzing._fuzz_gen import build
from just.fuzzing._fuzz_mods_ops import MOD_OPS
from just.fuzzing._fuzz_mods_ops import apply as apply_mod
from just.fuzzing._fuzz_ops import apply, text
from tests.py.support.verified_sympy_bugs import corrected as verified_corrected

SAFETY_ADOPTIONS = load_adoptions("nan_simplification_safety_adoptions.json")
SHARED_ADOPTIONS = load_adoptions("shared_kernel_alias_adoptions.json")

DRIFT_CASES = json.loads(
    (Path(__file__).resolve().parent / "data/nan_sort_cases.json").read_text()
)

NONFINITE_PRODUCT_CASE = {
    "desc": [
        "mul",
        ["pow", ["add", ["sym", "x"], ["const", "oo"]], ["int", 2]],
        ["sym", "x"],
    ],
    "kind": "expr",
    "op": "solve",
    "arg": None,
}
NONFINITE_PRODUCT_KEY = ("solve.nonfinite-polynomial", "nan-sort-master-square")
NAN_SET_DIFFERENCES = {"f75bdd12361760683", "f13c593b2fa0ebe53"}


def assert_symmetric_difference_membership(result, case):
    left, right = [build(arg, S) for arg in case["desc"][2:]]
    symbols = left.free_symbols | right.free_symbols
    # Check aliases on both sides, without rebuilding a finite set that
    # forces NaN into a numeric comparison during substitution.
    for probe in (S.nan, S.S.Zero, S.S.One, S.S.NegativeOne, S.Integer(2)):
        before = S.Xor(left.contains(probe), right.contains(probe))
        after = result.contains(probe)
        for x in (-1, 0, 1, 2):
            values = {symbol: -1 if symbol.name == "n" else x for symbol in symbols}
            assert after.subs(values) == before.subs(values)
    assert result.contains(S.nan) is S.S.true
    assert result.contains(S.S.Zero) is S.S.true


@pytest.mark.parametrize("item", DRIFT_CASES, ids=[item["id"] for item in DRIFT_CASES])
def test_every_recorded_nan_sort_drift_case_matches_master(item):
    case = item["case"]
    try:
        expression = build(case["desc"], S)
        value = (
            apply_mod(case, expression, S)
            if case["op"] in MOD_OPS
            else apply(case["op"], expression, case["arg"], S)
        )
        raw = text(value, S)
        outcome = ["ok", normalize(raw)]
    except Exception as error:  # noqa: BLE001 - assert the full master's outcome
        outcome = ["err", type(error).__name__, str(error)]
    if item["id"] in NAN_SET_DIFFERENCES:
        # Retaining aliases changes the set representation. The named
        # printer must still succeed, and membership must satisfy XOR.
        assert outcome[0] == "ok", outcome
        assert_symmetric_difference_membership(expression, case)
        return
    key = json.dumps([case["desc"], case["op"], case["arg"]])
    expected = item["expected"]
    if item["id"] in SHARED_ADOPTIONS:
        adoption = SHARED_ADOPTIONS[item["id"]]
        assert case == adoption["case"]
        assert expected == adoption["old_fixture"]
        corrected = adopted_expected(SHARED_ADOPTIONS, item["id"], expected[1])
        assert outcome[0] == "ok" and raw == corrected
        expected = ["ok", corrected]
    if key in SAFETY_ADOPTIONS:
        adoption = SAFETY_ADOPTIONS[key]
        assert case == adoption["case"]
        assert expected == adoption["old_fixture"]
        expected = adopted_expected(SAFETY_ADOPTIONS, key, expected)
        # The two reviewed outcomes are literal raw outputs, not normalized.
        assert outcome[0] == "ok"
        assert raw == expected[1]
    if "verified_sympy_bug" in item:
        assert item["id"] == "fa61e2b0606b529de"
        assert case == NONFINITE_PRODUCT_CASE
        assert tuple(item["verified_sympy_bug"]) == NONFINITE_PRODUCT_KEY
        expected = list(verified_corrected(NONFINITE_PRODUCT_KEY, expected))
        assert outcome[0] == "ok" and raw == expected[1]
    assert outcome == expected


def test_nonfinite_product_zero_and_nan_are_not_roots():
    # Independent substitution, not agreement between two solvers: at zero
    # the product is 0*oo, while NaN is not a finite complex solution point.
    for module in (sympy, S):
        expression = build(NONFINITE_PRODUCT_CASE["desc"], module)
        x = module.Symbol("x")
        assert expression.subs(x, 0) is module.nan
        assert expression.subs(x, module.nan) is module.nan
        assert module.S.Complexes.contains(module.nan) is module.S.false
        finite = x * (x + 2) ** 2
        assert module.solve(finite, x) == [-2, 0]


def test_nonfinite_product_correction_rejects_reference_drift():
    with pytest.raises(AssertionError, match="reviewed SymPy reference drifted"):
        verified_corrected(NONFINITE_PRODUCT_KEY, ("ok", "[Integer(0)]"))


@pytest.mark.parametrize("key", SAFETY_ADOPTIONS)
def test_safety_deviations_retain_old_errors_and_branch_or_predicate(key):
    adoption = SAFETY_ADOPTIONS[key]
    case = adoption["case"]
    old_expr = build(case["desc"], sympy)
    try:
        old = ["ok", text(apply(case["op"], old_expr, case["arg"], sympy), sympy)]
    except Exception as error:  # noqa: BLE001 - assert the complete old error
        old = ["err", type(error).__name__, str(error)]
    assert old == adoption["old"]
    original = build(case["desc"], S)
    actual = S.simplify(original)
    x = S.Symbol("x")
    if case["desc"][0] == "sub":
        assert original.is_Mul and original.args[0] == -1
        piecewise = original.args[1]
        assert piecewise.func is S.Piecewise
        assert actual.func is S.Piecewise
        assert len(actual.args) == len(piecewise.args) == 2
        for before, after in zip(piecewise.args, actual.args, strict=True):
            # Distributing a central -1 preserves each original condition.
            assert after.expr == -before.expr
            assert after.cond == before.cond
        for value in [-3, 0, 2]:
            assert original.subs({x: value, S.Symbol("r", real=True): 1}) == 0
            assert actual.subs({x: value, S.Symbol("r", real=True): 1}) == 0
    else:
        # Canonical orientation preserves the *unknown* predicate. It must
        # never decide a truth value by cancelling/dividing a NaN coefficient.
        assert original.rel_op == ">" and actual.rel_op == "<"
        assert actual.lhs == original.rhs and actual.rhs == original.lhs
        for value in [-3, 0, 2]:
            for expression in [original, actual]:
                with pytest.raises(TypeError, match="Invalid NaN comparison"):
                    expression.subs(x, value)


def test_nan_sort_key_uses_negative_infinity_without_changing_nan():
    assert S.nan.sort_key() == S.S.NegativeInfinity.sort_key()
    assert S.default_sort_key(S.nan) == S.default_sort_key(S.S.NegativeInfinity)
    assert S.nan != S.S.NegativeInfinity
    assert S.nan.is_finite is None


@pytest.mark.parametrize("reverse", [False, True])
def test_nested_function_arguments_are_sortable(reverse):
    f = S.Function("f")
    values = [f(S.nan), f(-1), f(1)]
    assert sorted([f(1), f(-1), f(S.nan)], key=S.default_sort_key, reverse=reverse) == (
        values[::-1] if reverse else values
    )


@pytest.mark.parametrize(
    "operator,expected", [("sum", "f(nan) + f(1)"), ("product", "f(nan)*f(1)")]
)
def test_printing_nan_arguments_does_not_compare_nan_to_a_number(operator, expected):
    f = S.Function("f")
    value = f(S.nan) + f(1) if operator == "sum" else f(S.nan) * f(1)
    assert str(value) == expected


@pytest.mark.parametrize(
    "values", [(S.nan, S.S.NegativeInfinity), (S.S.NegativeInfinity, S.nan)]
)
def test_equal_nan_and_negative_infinity_keys_keep_stable_order(values):
    assert sorted(values, key=S.default_sort_key) == list(values)


def test_sortable_nan_does_not_make_relational_nan_comparisons_valid():
    for comparison in [lambda: S.nan < 1, lambda: S.nan > 0, lambda: S.Le(S.nan, 1)]:
        with pytest.raises(TypeError, match="Invalid NaN comparison"):
            comparison()
