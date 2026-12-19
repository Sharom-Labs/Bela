"""Table-fuzzer findings (docs/notes/fuzz-table-2026-11-17.md): bela gives
SymPy's result or raises its exception, through the catalog runner."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3]))
sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "just"))


import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

from just.capi.gen_capi_native_tests import call

CASES = [
    # rv() builds and checks the distribution before the pspace converts
    # the name.
    ("Normal", [3, 0, 0], {}),
    ("Normal", [3, 0, 1], {}),
    ("Logistic", [3, 0, 0], {}),
    ("Triangular", [3, 0, 2, 4], {}),
    ("Hypergeometric", [3, 10, -2, 3], {}),
    ("BetaBinomial", [3, 3, 2, -1], {}),
    ("Laplace", [3, 0, -1], {}),
]


@pytest.mark.parametrize("op,args,kwargs", CASES)
def test_fuzz_table_finding(op, args, kwargs):
    assert call(sympy_bela, op, args, kwargs) == call(sympy, op, args, kwargs)


@pytest.mark.parametrize(
    "src",
    [
        "entropy(Die('D', 6), b=1)",
        "entropy(Normal('N', 0, 1), b=1)",
        "entropy(Geometric('G', S(1)/2), b=1)",
        "entropy(Die('D', 6), b=2)",
        "entropy(Normal('N', 0, 1))",
    ],
)
def test_entropy_base_one(src):
    # entropy takes expectation(-log(pdf(X), b)); log(_, 1) is zoo, so the
    # result is zoo (bela summed -p*log(p)/log(1) to nan).
    def run(lib):
        stats = importlib.import_module(f"{lib.__name__}.stats")
        names = {**vars(lib), **vars(stats)}
        return lib.srepr(eval(src, names))

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize(
    "scale",
    ["[[Float(2.0), 0], [0, 1]]", "[[2, 0], [0, Float(0.5)]]", "[[2, 1], [1, 2]]"],
)
def test_pass6_matrix_gamma_pdf_float_scale(scale):
    # -Inverse(scale)*x/beta inverts by GE (Integer entries stay exact).
    def run(lib):
        stats = importlib.import_module(f"{lib.__name__}.stats")
        names = {**vars(lib), **vars(stats)}
        M = names["MatrixGamma"]("M", 1, 2, eval(scale, names))
        return lib.srepr(names["density"](M)(lib.Matrix([[1, 0], [0, 1]])))

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize(
    "src",
    [
        # `for sym, val in item`: Python unpacking of each entry (was a
        # panic for entries that aren't 2-tuples).
        "FiniteDomain(FiniteSet(FiniteSet(), FiniteSet(x, 2))).as_boolean()",
        "FiniteDomain(FiniteSet(FiniteSet(Tuple(x, 1, 2)))).as_boolean()",
        "FiniteDomain(FiniteSet(FiniteSet(Tuple(x)))).as_boolean()",
        "FiniteDomain(FiniteSet(FiniteSet(Tuple(x, 1)), FiniteSet(Tuple(x, 2)))).as_boolean()",
    ],
)
def test_pass11_finite_domain_entries(src):
    def outcome(lib):
        frv = __import__(f"{lib.__name__}.stats.frv", fromlist=["x"])
        names = vars(lib) | {"FiniteDomain": frv.FiniteDomain, "x": lib.Symbol("x")}
        try:
            return "ok", lib.srepr(eval(src, names))
        except Exception as e:  # noqa: BLE001 - the exception type is the contract
            return type(e).__name__, str(e)

    assert outcome(sympy_bela) == outcome(sympy)


_PRODUCT_PSPACE_CYCLE = """
import sys, importlib
lib = importlib.import_module(sys.argv[1])
rv = importlib.import_module(sys.argv[1] + ".stats.rv")
crv = importlib.import_module(sys.argv[1] + ".stats.crv")
frv = importlib.import_module(sys.argv[1] + ".stats.frv")
crv_types = importlib.import_module(sys.argv[1] + ".stats.crv_types")
frv_types = importlib.import_module(sys.argv[1] + ".stats.frv_types")
k, x, y = lib.Symbol("k", integer=True), lib.Symbol("x"), lib.Symbol("y")
uniform = crv_types.UniformDistribution(0, 1)
X = rv.RandomSymbol(x, crv.SingleContinuousPSpace(x, uniform))
ps = rv.IndependentProductPSpace(
    crv.SingleContinuousPSpace(k, uniform),
    frv.SingleFinitePSpace(y, frv_types.DieDistribution(2)),
)
try:
    print(repr(ps.probability(X > lib.S.Half)))
except RecursionError:
    print("RecursionError")
"""

_PRODUCT_PSPACE_CYCLE_C = """
import sys
sys.path[:0] = sys.argv[1:]
from _native_case_types import E, ST
from just.native import native_parity
uniform = ST("stats.crv_types.UniformDistribution", 0, 1)
ps = ST(
    "stats.rv.IndependentProductPSpace",
    ST("stats.crv.SingleContinuousPSpace", E("Symbol('k', integer=True)"), uniform),
    ST("stats.frv.SingleFinitePSpace", E("y"), ST("stats.frv_types.DieDistribution", 2)),
)
X = ST("stats.rv.RandomSymbol", E("x"), ST("stats.crv.SingleContinuousPSpace", E("x"), uniform))
cond = ST("expr.Gt", X, E("1/2"))
print(native_parity.case_outcomes("IndependentProductPSpace.probability", [ps, cond], {}))
"""


def test_pass12_product_pspace_probability_cycle():
    # A random symbol outside the product space: the new
    # SingleContinuousPSpace's `where` fails again and `probability`
    # recurses without end. SymPy raises RecursionError; bela overflowed
    # the main thread's stack (SIGSEGV, Python and C). Each library runs in
    # a fresh interpreter at the default recursion limit.
    import pathlib
    import subprocess
    import sys

    def run(*argv):
        r = subprocess.run(
            [sys.executable, "-c", *argv],
            check=False,
            capture_output=True,
            text=True,
            timeout=300,
        )
        return (
            r.stdout.strip().splitlines()[-1] if r.stdout.strip() else r.stderr[-300:]
        )

    assert run(_PRODUCT_PSPACE_CYCLE, "sympy_bela.sympy") == run(
        _PRODUCT_PSPACE_CYCLE, "sympy"
    )
    assert run(_PRODUCT_PSPACE_CYCLE, "sympy_bela.sympy") == "RecursionError"
    root = pathlib.Path(__file__).resolve().parents[3]
    msg = "('RecursionError', 'maximum recursion depth exceeded')"
    assert run(_PRODUCT_PSPACE_CYCLE_C, str(root / "just")) == f"({msg}, {msg})"


@pytest.mark.parametrize(
    "src",
    [
        # `Expectation(a).doit(deep=False, evaluate=False)` of a non-random
        # term is `Basic.doit` with deep=False: the term itself, so
        # `E(N - Integral)` is `Integral - Integral = 0` (bela evaluated
        # the Integral term to 0 and kept the other).
        "cmoment(Normal('N', 0, 1), 1, evaluate=False)",
        "cmoment(Normal('M', 1, 2), 1, evaluate=False)",
        "cmoment(Normal('N', 0, 1), 2, evaluate=False)",
        "moment(Normal('N', 0, 1), 1, evaluate=False)",
    ],
)
def test_pass12_cmoment_unevaluated(src):
    def outcome(lib):
        stats = importlib.import_module(f"{lib.__name__}.stats")
        try:
            return "ok", lib.srepr(eval(src, {**vars(lib), **vars(stats)}))
        except Exception as e:  # noqa: BLE001 - the exception type is the contract
            return type(e).__name__, str(e)

    assert outcome(sympy_bela) == outcome(sympy)
