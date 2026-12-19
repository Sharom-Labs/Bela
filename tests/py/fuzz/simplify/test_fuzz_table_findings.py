"""Table-fuzzer findings (docs/notes/fuzz-table-2026-11-17.md): bela gives
SymPy's result or raises its exception, through the catalog runner."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import pytest
from _native_case_types import E
from stored_compare import assert_same_as_sympy, tagged

from just.capi.gen_capi_native_tests import call

CASES = [
    # `if base:`: a false base is no base.
    ("TR11", [E("cos(2*x)"), E("0")], {}),
    ("TR11", [E("sin(2*x)"), E("0")], {}),
    # expr.base: only a power has one (was a panic on an index).
    ("sqrt_biquadratic_denest", [E("2"), E("8"), E("2"), E("2"), E("0")], {}),
    # Python ints where SymPy returns them: as_f_sign_1's gcd-match sign
    # `n2`; rad_rationalize returns a non-Add `den` and `num` as given and
    # reads `den.is_Add` of an int (AttributeError).
    ("as_f_sign_1", [E("2*x + 2")], {}),
    ("as_f_sign_1", [E("2*x - 2")], {}),
    ("as_f_sign_1", [E("-2*x - 2")], {}),
    ("as_f_sign_1", [E("x - 1")], {}),
    ("rad_rationalize", [2, 3], {}),
    ("rad_rationalize", [1, E("sqrt(2)")], {}),
    ("rad_rationalize", [1, E("1 + sqrt(2)")], {}),
    # _nthroot_solve halves n as a Python int (an n past a machine word
    # was read as 0, and the halving loop never ended).
    ("nthroot", [E("0"), 5 * 10**19], {}),
    ("nthroot", [E("0"), 2**64], {}),
    ("nthroot", [E("0"), 3 * 2**70], {}),
    # split_surds of terms that are not square roots: `_split_gcd` of
    # their squares with polynomial gcds (was NotImplementedError).
    ("split_surds", [E("3 + cbrt(x)")], {}),
    ("split_surds", [E("3 + sqrt(2) + cbrt(x)")], {}),
    ("split_surds", [E("sqrt(2) + sqrt(6) + sqrt(x)")], {}),
    ("split_surds", [E("sqrt(2) + sqrt(3) + sqrt(6)")], {}),
    # `max` past a machine word is only compared with the exponent.
    ("TR5", [E("sin(x)**4"), 2**63], {}),
    ("TR5", [E("x"), 2**63], {}),
    ("TR6", [E("cos(x)**2"), -(2**64)], {}),
    # `order` is read only by the `groebner` call.
    ("trigsimp_groebner", [E("r")], {"order": "bad"}),
    ("trigsimp_groebner", [E("sin(x)**2 + cos(x)**2")], {"order": "bad"}),
]


@pytest.mark.parametrize("op,args,kwargs", CASES)
def test_fuzz_table_finding(op, args, kwargs, stored_sympy_reference):
    # The fuzzer's rendering tells Python ints from SymPy Integers.
    from just.fuzzing._fuzz_table_run import _render

    def outcomes(lib):
        return [
            call(lib, op, args, kwargs),
            call(lib, op, args, kwargs, render=lambda v: _render(v, lib)),
        ]

    assert_same_as_sympy(
        stored_sympy_reference,
        "[call(lib, op, args, kwargs), the same with the fuzzer's typed rendering]",
        {"op": op, "args": tagged(args), "kwargs": tagged(kwargs)},
        outcomes,
    )


@pytest.mark.parametrize(
    "src",
    [
        "hyper((1, 2), (2, 3), x)",
        "hyper((2, 1), (3,), x)",
        "hyper([1], [2], x)",
        "hyper((1,), 2, x)",
        "meijerg(((1,), ()), ((2,), ()), x)",
        "meijerg(((2, 1), ()), ((0,), ()), x)",
        "meijerg((2, 1), (), (0,), (), x)",
        "meijerg(((1, 1), ()), (1, nan), x)",
        "meijerg((1,), (2,), x)",
        "meijerg(((1,), ()), ((2,), ()), x, 3)",
        "meijerg(((oo,), ()), ((2,), ()), x)",
    ],
)
@pytest.mark.parametrize("parse", ["sympify", "hyperexpand"])
def test_sympify_hyper_meijerg(src, parse, stored_sympy_reference):
    # sympify(str) cancels, orders and checks the parameters as the classes
    # do (hyperexpand of such a string was a capacity-overflow panic).
    def run(lib):
        try:
            return lib.srepr(getattr(lib, parse)(src))
        except Exception as e:  # noqa: BLE001 - the exception class is the outcome
            return type(e).__name__

    assert_same_as_sympy(
        stored_sympy_reference,
        "srepr(<parse>(src)) or the exception class",
        {"src": src, "parse": parse},
        run,
    )


@pytest.mark.parametrize(
    "src,deep",
    [
        ("0", False),
        ("x + y", False),
        ("sin(x*y)", False),
        ("sin(x*y)", True),
        ("x*y", False),
        ("x**2", False),
        ("x + 2*y", False),
        ("exp(x)", False),
    ],
)
def test_pass6_powsimp_bad_combine(src, deep, stored_sympy_reference):
    # SymPy reads `combine` only on reaching a product.
    def run(lib):
        x, y = lib.symbols("x y")
        try:
            return lib.srepr(
                lib.powsimp(
                    eval(src, {**vars(lib), "x": x, "y": y}), deep=deep, combine="bad"
                )
            )
        except Exception as e:  # noqa: BLE001 - the exception is the outcome
            return (type(e).__name__, str(e))

    assert_same_as_sympy(
        stored_sympy_reference,
        "srepr(powsimp(eval(src), deep=deep, combine='bad')) or (exception, message)",
        {"src": src, "deep": deep},
        run,
    )
