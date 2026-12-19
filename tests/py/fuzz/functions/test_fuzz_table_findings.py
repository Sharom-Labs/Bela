"""Table-fuzzer findings (docs/notes/fuzz-table-2026-11-17.md): bela gives
SymPy's result or raises its exception, through the catalog runner."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import pytest
import sympy_bela.sympy as sympy_bela
from _native_case_types import E
from relational_display import assert_relational_display
from stored_compare import assert_same_as_sympy, jsonable, stored_outcome, tagged

from just.capi.gen_capi_native_tests import call

CASES = [
    ("meijerg.get_period", [E("meijerg(((1,), ()), ((S.Half,), (0,)), x)")], {}),
    ("Function.fdiff", [E("Piecewise((x, x > 0), (1, True))")], {}),
    (
        "Piecewise.piecewise_integrate",
        [E("Piecewise((x, x > 0), (1, True))"), E("x")],
        {},
    ),
    # `knots[n]` is Python indexing: n = -1 is the last knot (was a panic).
    ("bspline_basis", [1, (0, 1, 2, 3), -1, E("E ** Integer(-2)")], {}),
    ("bspline_basis", [0, (0, 1, 2, 3), -1, E("x")], {}),
    ("bspline_basis", [1, (0, 1, 2, 3), -9, E("x")], {}),
    # `self.args[0]` of an atom receiver is an IndexError (a panic in C).
    ("beta.doit", [E("Float('0.5')")], {}),
    ("beta.doit", [E("x")], {}),
    ("sign.doit", [E("x")], {}),
    ("sign.doit", [E("Float('0.5')")], {}),
]


@pytest.mark.parametrize("op,args,kwargs", CASES)
def test_fuzz_table_finding(op, args, kwargs, stored_sympy_reference):
    expected = stored_outcome(
        stored_sympy_reference,
        "call(lib, op, args, kwargs) of just/capi/gen_capi_native_tests.py",
        {"op": op, "args": tagged(args), "kwargs": tagged(kwargs)},
        lambda lib: call(lib, op, args, kwargs),
    )
    assert_relational_display(jsonable(call(sympy_bela, op, args, kwargs)), expected)


@pytest.mark.parametrize(
    "cls",
    [
        "asin",
        "acos",
        "atan",
        "acot",
        "asinh",
        "acosh",
        "atanh",
        "acoth",
        "asech",
        "acsch",
        "erf",
        "erfc",
        "erfi",
        "log",
        "gamma",
        "loggamma",
        "digamma",
    ],
)
def test_pass12_owner_fdiff_of_a_piecewise(cls, stored_sympy_reference):
    # On a Piecewise, `self.args[0]` is an ExprCondPair and the formula
    # fails at its first operator (`z**2`: TypeError), as
    # `sympy.<cls>.fdiff(pw)` does.
    pw = "Piecewise((x, x > 0), (1, True))"

    def owner(lib):
        try:
            return "ok", str(
                getattr(lib, cls).fdiff(eval(pw, vars(lib) | {"x": lib.Symbol("x")}))
            )
        except Exception as e:  # noqa: BLE001 - the exception type is the contract
            return type(e).__name__, str(e)

    assert_same_as_sympy(
        stored_sympy_reference,
        "('ok', str(<cls>.fdiff(Piecewise((x, x > 0), (1, True))))) or (exception, message)",
        {"cls": cls},
        owner,
    )


def _p11_outcome(lib, src):
    from importlib import import_module

    x, p = lib.symbols("x p")
    numbers = import_module(lib.__name__ + ".functions.combinatorial.numbers")
    names = vars(lib) | {"x": x, "p": p, "stirling": numbers.stirling}
    try:
        r = eval(src, names)
    except Exception as e:  # noqa: BLE001 - the exception type is the contract
        return type(e).__name__, str(e)
    return "ok", lib.srepr(r) if isinstance(r, lib.Basic) else repr(r)


def assert_p11(stored_sympy_reference, src):
    assert_same_as_sympy(
        stored_sympy_reference,
        "('ok', srepr or repr of eval(src)) or (exception, message), with x, p, stirling",
        {"src": src},
        lambda lib: _p11_outcome(lib, src),
    )


@pytest.mark.parametrize(
    "src",
    [
        # `_stirling1`/`_stirling2` return `row[k]` of `row = [0, 1]`: Python
        # indexing for a negative k (1, 0, then IndexError), after the
        # special values; a reduced number (`d`) can make n negative.
        "stirling(10, -1)",
        "stirling(10, -2)",
        "stirling(10, -3)",
        "stirling(4, -1, kind=1)",
        "stirling(4, -2, kind=1)",
        "stirling(2, -1, kind=1)",
        "stirling(1, -1, kind=1)",
        "stirling(1, -5, kind=1)",
        "stirling(4, -1, signed=True)",
        "stirling(0, -1)",
        "stirling(2, 1, d=5)",
        "stirling(2, 2, d=5)",
        "stirling(3, 1, d=5)",
        "stirling(5, 1, d=5)",
        "stirling(3, 1, d=3)",
        "stirling(10, -1, kind=3)",
        "stirling(10, 4)",
        "stirling(10, 4, kind=1)",
        "stirling(10, 4, signed=True)",
        "stirling(10, 4, d=2)",
    ],
)
def test_pass11_stirling_with_a_negative_k(src, stored_sympy_reference):
    assert_p11(stored_sympy_reference, src)


@pytest.mark.parametrize(
    "src",
    [
        # RoundFunction.eval returns on every path, the last one
        # `cls(spart, evaluate=False)`: never None.
        "floor.eval(pi**Rational(3, 2) + p)",
        "floor.eval(x)",
        "ceiling.eval(x + Rational(1, 2))",
        "floor.eval(I*x)",
        "ceiling.eval(x + 2)",
        "floor.eval(Rational(7, 2))",
        "frac.eval(x)",
    ],
)
def test_pass11_round_function_eval_is_never_none(src, stored_sympy_reference):
    assert_p11(stored_sympy_reference, src)
