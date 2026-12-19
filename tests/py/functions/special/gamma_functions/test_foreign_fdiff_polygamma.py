"""Named polygamma.fdiff runs its class body on foreign Basic receivers."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[5]))
sys.path.insert(0, str(Path(__file__).resolve().parents[5] / "just"))


import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from _native_cases_data.function_classes.fdiff import CASES

from just.architecture.fdiff_receiver_scan import RECEIVERS
from just.capi.gen_capi_native_tests import call
from just.native.native_parity import case_outcomes


def receiver(s, source):
    x, y = s.symbols("x y")
    return eval(source, vars(s) | {"x": x, "y": y})


def outcome(s, source, index):
    try:
        value = s.polygamma.fdiff(receiver(s, source), index)
        return "ok", s.srepr(value)
    except Exception as error:  # noqa: BLE001 - compare complete error outcomes
        return "err", type(error).__name__, str(error)


@pytest.mark.parametrize(
    "source",
    RECEIVERS + ["Function('f')(Tuple(x), y)", "Function('f')(Tuple(x), Tuple(y))"],
)
@pytest.mark.parametrize("index", [1, 2, 3])
def test_foreign_receiver_scan_row_matches_live_reference(source, index):
    assert outcome(sympy_bela, source, index) == outcome(sympy, source, index)


@pytest.mark.parametrize("source", ["x + y", "2*x*y", "x**3", "jacobi(x, y, 2, 3)"])
def test_default_index_and_first_two_argument_slice(source):
    def run(s):
        e = receiver(s, source)
        n, z = e.args[:2]
        result = s.polygamma.fdiff(e)
        assert result == s.polygamma(n + 1, z)
        return s.srepr(result)

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("source", ["x", "sin(x)", "x + y"])
@pytest.mark.parametrize("index", [2.0, 1.0, True, None, "2", 2**64 + 1, -(2**64)])
def test_index_comparison_and_error_order(source, index):
    assert outcome(sympy_bela, source, index) == outcome(sympy, source, index)


@pytest.mark.parametrize(
    "owner",
    [
        "sin",
        "tan",
        "exp",
        "log",
        "Abs",
        "Heaviside",
        "erfinv",
        "sinc",
        "cot",
        "coth",
        "gamma",
        "erf",
    ],
)
@pytest.mark.parametrize("source", ["x + y", "x**3", "sin(x)", "S(2)", "x", "exp(x)"])
def test_imported_single_argument_formula_base(owner, source):
    def run(s):
        try:
            value = getattr(s, owner).fdiff(receiver(s, source))
            return "ok", s.srepr(value)
        except Exception as error:  # noqa: BLE001 - compare exact error outcomes
            return "err", type(error).__name__, str(error)

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize(
    "args,kwargs",
    [(args, kwargs) for op, args, kwargs in CASES if op == "polygamma.fdiff"],
)
def test_actual_c_native_host_matches_declared_reference_body(args, kwargs):
    py, native = case_outcomes("polygamma.fdiff", args, kwargs)
    assert py == native == call(sympy, "polygamma.fdiff", args, kwargs)


def test_symbolic_number_index_uses_structural_equality():
    for constructor in (lambda s: s.Integer(2), lambda s: s.Float(2)):
        assert outcome(sympy_bela, "x + y", constructor(sympy_bela)) == outcome(
            sympy, "x + y", constructor(sympy)
        )
