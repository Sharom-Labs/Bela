"""Incomplete gamma must only construct exp(-z) in branches that use it."""

# Repository paths for directly executed tooling scripts.
import sys
from itertools import product
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import pytest
import sympy_bela.sympy as R

from just.fuzzing._fuzz_ops import outcome

FUNCTIONS = ("uppergamma", "lowergamma")
DEGREES = ("-7", "-1", "0", "1", "Rational(1,2)", "Rational(3,2)", "nan", "oo")
ARGUMENTS = ("lowergamma(oo,-2)", "x", "0")
METHODS = ("construct", "expand", "evalf")
INVALID = (
    "lowergamma(oo,-2)",
    "exp(-lowergamma(oo,-2))",
    "uppergamma(1,lowergamma(oo,-2))",
)
# SymPy 1.14 gives lowergamma(a, 0) = 0 for every a. Near 0 it behaves like
# x**a/a with poles at a = 0, -1, ..., so it is zoo for these orders, and nan
# stays nan (docs/known-differences/constructors-give-wrong-values-at-exceptional-numbers.md).
# Neither value builds an exponential.
AT_ZERO = {
    "lowergamma(-7,0)": "zoo",
    "lowergamma(-1,0)": "zoo",
    "lowergamma(0,0)": "zoo",
    "lowergamma(nan,0)": "nan",
}
LEGACY = {
    "desc": [
        "mul",
        [
            "add",
            ["pow", ["mul", ["int", -7], ["sym", "y"]], ["int", 3]],
            [
                "fn",
                "uppergamma",
                ["int", -7],
                ["fn", "gamma_lower", ["const", "oo"], ["int", -2]],
            ],
        ],
        ["add", ["fn", "sin", ["div", ["int", -2], ["sym", "n"]]], ["rat", 2, 3]],
    ],
    "kind": "expr",
    "op": "expand",
    "arg": None,
}
MINIMUM = {
    "desc": [
        "fn",
        "uppergamma",
        ["int", 0],
        ["fn", "gamma_lower", ["int", 0], ["int", -1]],
    ],
    "kind": "expr",
    "op": "expand",
    "arg": None,
}


def observe(lib, expression, method):
    try:
        value = lib.sympify(expression)
        if method == "expand":
            value = lib.expand(value)
        elif method == "evalf":
            value = value.evalf(15)
        return "ok", lib.srepr(value)
    except Exception as error:  # noqa: BLE001 - exact public result/error comparison
        return "err", type(error).__name__, str(error)


@pytest.fixture(scope="module")
def gamma_references(stored_reference_store, request):
    calls = sorted(
        {
            (f"{f}({d},{a})", m)
            for f, d, a, m in product(FUNCTIONS, DEGREES, ARGUMENTS, METHODS)
        }
        | {(expression, "evalf") for expression in INVALID}
    )

    def refresh():
        import sympy

        # Keep constructor and evaluation caches from observing a different
        # matrix case before computing the reference for this one.
        rows = []
        for expression, method in calls:
            sympy.core.cache.clear_cache()
            rows.append(observe(sympy, expression, method))
        return {
            "calls": rows,
            "legacy": outcome(LEGACY, sympy),
            "minimum": outcome(MINIMUM, sympy),
        }

    stored = stored_reference_store.expected(
        "SymPy srepr/exception after sympify, expand or evalf(15), and complete fuzz outcomes",
        {"calls": calls, "legacy": LEGACY, "minimum": MINIMUM},
        refresh,
        test=request.node.nodeid,
    )
    return dict(zip(calls, stored["calls"], strict=True)), stored


@pytest.mark.parametrize("function", FUNCTIONS)
@pytest.mark.parametrize("degree", DEGREES)
@pytest.mark.parametrize("argument", ARGUMENTS)
@pytest.mark.parametrize("method", METHODS)
def test_only_reached_incomplete_gamma_branches_evaluate_exponentials(
    function, degree, argument, method, gamma_references
):
    expression = f"{function}({degree},{argument})"
    expected = gamma_references[0][expression, method]
    if expression in AT_ZERO:
        assert expected == ["ok", "Integer(0)"]
        expected = ["ok", AT_ZERO[expression]]
    if argument == "lowergamma(oo,-2)" and method == "evalf":
        # The argument has no value. SymPy raises, or keeps the function.
        actual = observe(R, expression, method)
        at_a_pole = function == "lowergamma" and degree in ("-7", "-1", "0")
        assert actual == ("ok", "oo" if at_a_pole else "nan")
        return
    if expected[0] == "err" and argument == "lowergamma(oo,-2)":
        # Constructing and expanding asks for no value.
        kind, value = observe(R, expression, method)
        assert kind == "ok" and "lowergamma(oo, Integer(-2))" in value
        return
    assert list(observe(R, expression, method)) == expected


def test_missing_value_is_nan_where_sympy_raises(gamma_references):
    for expression in INVALID:
        expected = gamma_references[0][expression, "evalf"]
        assert expected[:2] == ["err", "ValueError"]
        assert observe(R, expression, "evalf") == ("ok", "nan")


def test_original_legacy_expand_case_keeps_its_complete_output(gamma_references):
    expected = gamma_references[1]["legacy"]
    assert expected[0] == "ok"
    # The numbers come before the term without a value.
    kind, value = outcome(LEGACY, R)
    assert kind == "ok"
    assert sorted(value) == sorted(expected[1])


def test_actual_shrinker_minimum_retains_the_symbolic_expint(gamma_references):
    expected = gamma_references[1]["minimum"]
    assert expected == ["ok", "expint(Integer(1), lowergamma(Integer(0), Integer(-1)))"]
    assert outcome(MINIMUM, R) == expected
