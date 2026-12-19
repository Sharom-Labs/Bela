"""Sum/Product/Integral limits (_process_limits): Range limits with a
change of variables, Idx limits and their bounds checks, sets and
relationals; and Sum.doit's zeta-function form and empty ranges after an
infinite one: against SymPy."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3]))
sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "just"))

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from _native_case_types import E
from module_namespace import public

from just.capi.gen_capi_native_tests import call

CASES = [
    "Sum(x, (x, Range(10, 3, -2)))",
    "Sum(x, (x, Union(Interval(1, 2), Interval(3, 4))))",
    "Sum(A[k], (k, 2, j))",
    "_process_limits((x, 1, None))",
    "_process_limits(x, (y, Range(2, 8, 3)), discrete=True)",
    "Sum(x, (x, -oo, oo)).doit()",
]


def run(M, src):
    ns = public(M)
    from importlib import import_module

    ns["_process_limits"] = import_module(
        M.__name__ + ".concrete.expr_with_limits"
    )._process_limits
    j = M.Symbol("j", integer=True)
    i = M.Idx("i")
    ns.update(
        x=M.Symbol("x"),
        y=M.Symbol("y"),
        n=M.Symbol("n", integer=True),
        s=M.Symbol("s"),
        q=M.Symbol("q"),
        j=j,
        i=i,
        k=M.Idx("k", range=(1, 3)),
        A=M.IndexedBase("A"),
        r=M.Indexed("r", i),
    )
    try:
        r = eval(src, ns)
        return repr(r) if isinstance(r, tuple) else M.srepr(r)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize("src", CASES)
def test_limits_processing(src):
    assert run(sympy_bela, src) == run(sympy, src)


@pytest.mark.parametrize(
    "op,args",
    [
        # `V[0]` of an empty limit tuple.
        ("product", ["k", "()"]),
        ("summation", ["k", "()"]),
        # NaN is returned before the limits are read.
        ("product", ["nan", "E"]),
        ("summation", ["nan", "E"]),
    ],
)
def test_limits_new_catalog(op, args):
    argv = [E(a) for a in args]
    assert call(sympy_bela, op, argv, {}) == call(sympy, op, argv, {})


@pytest.mark.parametrize(
    "src",
    [
        # sympify of a string checks the limits as the constructors do
        # (the native parser accepted a non-variable).
        "Sum(k, (zoo, 1, 10))",
        "Product(k, (0, 1, 4))",
        "Sum(k, (1/k, 1, 10))",
        "Integral(x, (1, 0, 1))",
        "Sum(k, (k, 1, n), (2, 1, 3))",
        "Sum(k, E)",
        "Sum(k, ())",
        "Sum(k, (k, 1, 3))",
        "Integral(x, x)",
    ],
)
def test_sympify_checks_limits(src):
    def outcome(lib):
        try:
            return repr(lib.sympify(src))
        except Exception as e:  # noqa: BLE001 - the exception type is the contract
            return type(e).__name__, str(e)

    assert outcome(sympy_bela) == outcome(sympy)
