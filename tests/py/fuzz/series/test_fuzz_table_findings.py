"""Table-fuzzer findings (docs/notes/fuzz-table-2026-11-17.md): bela gives
SymPy's result or raises its exception."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import pytest
from _native_case_types import E
from stored_compare import assert_same_as_sympy, tagged

from just.capi.gen_capi_native_tests import call


def _typed(v):
    # The result with every leaf's type: Python ints and SymPy Integers
    # print alike.
    if isinstance(v, (list, tuple)):
        return type(v).__name__, [_typed(i) for i in v]
    return type(v).__name__, str(v)


def _outcome(lib, src):
    from importlib import import_module

    ns = dict(vars(lib))
    for m in ("series.acceleration", "series.formal", "series.limitseq"):
        ns.update(vars(import_module(f"{lib.__name__}.{m}")))
    x, k, n = lib.symbols("x k n")
    ns.update(x=x, k=k, n=n, kd=lib.Dummy("k"))
    try:
        return _typed(eval(src, ns))
    except Exception as e:  # noqa: BLE001 - the exception type is the contract
        return type(e).__name__, str(e)


@pytest.mark.parametrize(
    "src",
    [
        # Negative counts follow SymPy's Python ranges and indexing (were
        # OverflowError).
        "richardson(S(1), k, 5, -2)",
        "richardson(1/k, k, 5, -1)",
        "richardson(1/k, k, 3, 0)",
        "shanks(S(1), k, -1)",
        "shanks(1/k, k, -1)",
        "shanks(1/k, k, 2, -1)",
        "shanks(1/k, k, -2, 1)",
        "shanks(1/k, k, -9, 1)",
        "shanks(1/k, k, 1, -9)",
        "limit_seq(1/n, n, -1)",
        "limit_seq(S(3), n, -1)",
        # The derivative count is a Python int; a negative order tries
        # nothing.
        "rational_algorithm(1/(1 - x), x, kd)",
        "rational_algorithm(log(1 - x), x, kd)",
        "rational_algorithm(1/(1 - x), x, kd, -1)",
        # The given pairs come back as Python tuples of the given objects.
        "Order(x).as_expr_variables(None)",
        "Order(x).as_expr_variables(((x, 0),))",
        "Order(x*k).as_expr_variables(((k, 0),))",
        "Order(x).as_expr_variables(((x, 0), (x, 0)))",
    ],
)
def test_pass8_series_helpers(src, stored_sympy_reference):
    assert_same_as_sympy(
        stored_sympy_reference,
        "typed eval(src) with the series helpers, x, k, n, kd, or (exception, message)",
        {"src": src},
        lambda lib: _outcome(lib, src),
    )


@pytest.mark.parametrize(
    "op,args",
    [
        # `rsolve(RE, g(k), init)` with a number `k` reaches `roots(p, k)`:
        # SymPy's PolynomialError (was None).
        ("hyper_algorithm", [E("x"), E("x"), E("0")]),
        ("hyper_algorithm", [E("exp(x)"), E("x"), E("1")]),
        # `integrate(func*term, limits)` checks the limits first: SymPy's
        # ValueError (was a PolynomialError).
        ("fourier_cos_seq", [E("x"), E("(2, -pi, pi)"), E("n")]),
        ("fourier_sin_seq", [E("x"), E("(2, -pi, pi)"), E("n")]),
    ],
)
def test_pass9_series(op, args, stored_sympy_reference):
    assert_same_as_sympy(
        stored_sympy_reference,
        "call(lib, op, args, kwargs) of just/capi/gen_capi_native_tests.py",
        {"op": op, "args": tagged(args), "kwargs": {}},
        lambda lib: call(lib, op, args, {}),
    )
