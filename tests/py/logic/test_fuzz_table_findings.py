"""Table-fuzzer findings (docs/notes/fuzz-table-2026-11-17.md): bela gives
SymPy's result or raises its exception, through the catalog runner."""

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
    # ibin's checks: a minterm wider than the variables, a negative one.
    ("SOPform", [[E("x"), E("y")], [1, 3, 7, 11, 15]], {}),
    ("POSform", [[E("w"), E("x"), E("y"), E("z")], [1, 3, 7, 11, 15], [0, -1, 5]], {}),
    ("SOPform", [[E("x"), E("y")], [2**64 + 1]], {}),
    ("SOPform", [[], [1]], {}),
    # valid and entails use satisfiable's default algorithm (dpll2).
    ("entails", [E("exp(p) + k")], {}),
    ("valid", [E("Ci(x + q)")], {}),
]


@pytest.mark.parametrize("op,args,kwargs", CASES)
def test_fuzz_table_finding(op, args, kwargs):
    assert call(sympy_bela, op, args, kwargs) == call(sympy, op, args, kwargs)


def _pass5_outcome(lib, code):
    """Run `code` (with `LIB` naming the library) and return `r`'s srepr,
    or the exception class and message."""
    ns = {"LIB": lib}
    try:
        exec(f"from {lib.__name__} import *\n" + code.replace("LIB", lib.__name__), ns)
    except Exception as e:  # noqa: BLE001 - the exception is the outcome
        return (type(e).__name__, str(e))
    r = ns["r"]
    return repr(r) if isinstance(r, (list, tuple, int)) else lib.srepr(r)


@pytest.mark.parametrize(
    "code",
    [
        # simplify_logic: a dontcare of 1 (or 0) is a constant, as
        # `x in (True, False)` with Python's `==` (was `x | y`, and then
        # the truth value of One).
        "x, y = symbols('x y'); r = simplify_logic(x | y, dontcare=1)",
        "x, y = symbols('x y'); r = simplify_logic(x & y, dontcare=1)",
        "x, y = symbols('x y'); r = simplify_logic(x | y, dontcare=0)",
        "x, y = symbols('x y'); r = simplify_logic(x | y, dontcare=2)",
        # SOPform/POSform: a non-binary minterm value is a negated
        # variable (`variables[n] if val == 1 else Not(...)`), not dropped.
        "x, y = symbols('x y'); r = SOPform([x, y], [[1, 2]])",
        "x, y, z = symbols('x y z'); r = SOPform([x, y, z], [[1, 2, 0], [1, 1, 0]])",
        "x, y = symbols('x y'); r = POSform([x, y], [[1, 2]])",
        "x, y = symbols('x y'); r = POSform([x, y], [[0, 1], [1, 2]])",
    ],
)
def test_pass5_logic_findings(code):
    assert _pass5_outcome(sympy_bela, code) == _pass5_outcome(sympy, code)


@pytest.mark.parametrize(
    "code",
    [
        # SOPform/POSform: bit values outside 0..255 are Python ints the
        # Quine-McCluskey steps only compare (were an OverflowError of a
        # byte-sized parser).
        "x, y = symbols('x y'); r = SOPform([x, y], [[1, -1]])",
        "x, y = symbols('x y'); r = SOPform([x, y], [[1, 256], [1, 0]])",
        "x, y = symbols('x y'); r = SOPform([x, y], [[1, -1], [1, 255]])",
        "x, y = symbols('x y'); r = POSform([x, y], [[0, 2**40], [1, 1]])",
        "x, y = symbols('x y'); r = SOPform([x, y], [{x: -3}])",
        "x, y = symbols('x y'); r = SOPform([x, y], [[1, -1]], [[1, -1]])",
    ],
)
def test_pass6_logic_findings(code):
    assert _pass5_outcome(sympy_bela, code) == _pass5_outcome(sympy, code)
