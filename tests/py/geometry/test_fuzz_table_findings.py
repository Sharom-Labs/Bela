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
from _native_case_types import E, K

from just.capi.gen_capi_native_tests import call

CASES = [
    # No tangent point (a point at infinity): tangent_points[0] is an
    # IndexError (was a panic).
    (
        "Ellipse.tangent_lines",
        [E("Ellipse(Point(0, 0), 5, 3)"), E("Point(1, li(1))")],
        {},
    ),
    (
        "Ellipse.tangent_lines",
        [E("Ellipse(Point(0, 0), exp(5), 3)"), E("Point(5, -oo)")],
        {},
    ),
    ("Ellipse.tangent_lines", [E("Ellipse(Point(0, 0), 5, 3)"), E("Point(6, 0)")], {}),
    # Intersection(*lines) takes sets only: TypeError (was a panic).
    ("LinearEntity.are_concurrent", [K("Line"), 0, 0, 0], {}),
    ("LinearEntity.are_concurrent", [K("Line"), 0], {}),
    (
        "LinearEntity.are_concurrent",
        [K("Line"), E("Line(Point(0,0),Point(1,1))"), 0],
        {},
    ),
]


@pytest.mark.parametrize("op,args,kwargs", CASES)
def test_fuzz_table_finding(op, args, kwargs):
    assert call(sympy_bela, op, args, kwargs) == call(sympy, op, args, kwargs)


@pytest.mark.parametrize(
    "src",
    [
        # `solve(e, k)[0]` with an infinite direction ratio: IndexError
        # (was a panic).
        "Line3D(Point3D(0, 0, 0), Point3D(-oo, 2, 3)).equation()",
        "Line3D(Point3D(0, 0, 0), Point3D(1, 2, 3)).equation()",
        # No equation has `k` (every ratio nan): `kk` is unbound (was a
        # panic). `1 / 0` reaches C as zoo: IndexError there too.
        "Line3D(Point3D(nan, nan, nan), Point3D(1, 2, 3)).equation()",
        "Line3D(Point3D(1, 2, 3), Point3D(nan, nan, nan)).equation()",
        "Line3D(Point3D(zoo, 0, 0), Point3D(1, 2, 3)).equation()",
    ],
)
def test_pass11_line3d_equation(src):
    def outcome(lib):
        try:
            return "ok", lib.srepr(eval(src, vars(lib)))
        except Exception as e:  # noqa: BLE001 - the exception type is the contract
            return type(e).__name__, str(e)

    assert outcome(sympy_bela) == outcome(sympy)


@pytest.mark.parametrize(
    "src",
    [
        "Line3D(Point3D(1 / 0, 0, 0), Point3D(1, 2, 3))",
        "Line3D(Point3D(nan, nan, nan), Point3D(1, 2, 3))",
        "Line3D(Point3D(0, 0, 0), Point3D(oo, 2, S.Half))",
    ],
)
def test_pass12_line3d_equation_through_c(src):
    # C parses `1 / 0` as zoo (Python raises ZeroDivisionError first); the
    # C adapter panicked on these.
    from just.native import native_parity

    py, c = native_parity.case_outcomes("Line3D.equation", [E(src)], {})
    assert py == c
    assert py[0] in ("IndexError", "UnboundLocalError")
