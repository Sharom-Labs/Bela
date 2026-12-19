"""Table-fuzzer findings (docs/notes/fuzz-table-2026-11-17.md): bela gives
SymPy's result or raises its exception, through the catalog runner."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import pytest
import sympy_bela.sympy as sympy_bela
from _native_case_types import DP, OB, C, D, E, X
from stored_compare import assert_same_as_sympy, stored_outcome, tagged

from just.capi.gen_capi_native_tests import call

CASES = [
    # The zz algorithms run over ZZ only (SymPy: garbage or errors).
    ("dup_zz_factor", [[2, 4, 2], D("ZZ")], {}),
    # M[i] past the end of M is an IndexError.
    ("dmp_inflate", [[[1, 2], [3, 4]], (2, 3), 2, D("ZZ")], {}),
    ("dmp_inflate", [[1, 2], (), 0, D("ZZ")], {}),
    # degs[i] of an empty list for u < 0 (was a panic).
    ("dmp_degree_list", [[[1], [1, 2, 3]], -1], {}),
    # A constant polynomial's dispersion set is the Python set {0};
    # compute_sign returns the int 1 for a positive base.
    ("dispersionset", [E("1"), None, E("x")], {}),
    ("dispersion", [E("1"), None, E("x")], {}),
    ("dispersion", [E("x"), E("2"), E("x")], {}),
    ("dispersionset", [E("x*(x + 3)")], {}),
    ("compute_sign", [2, -3], {}),
    ("compute_sign", [3, 0], {}),
    ("compute_sign", [-2, 3], {}),
    ("compute_sign", [-2, 2], {}),
    # A precision below one leaves rs_series_from_list no coefficients:
    # IndexError (was a panic).
    *(
        (op, [X(DP(dom, "x", "y"), "x + x**2"), X(DP(dom, "x", "y"), "x"), prec], {})
        for op in ("rs_exp", "rs_LambertW")
        for dom in ("QQ", "ZZ")
        for prec in (-3, 0)
    ),
    # dmp_from_dict at a level below the monomials' length: monom[0] of
    # an empty tail is an IndexError (was a panic in C).
    ("DMP.from_dict", [C("DMP"), {(2,): 1, (0,): 2}, -1, D("ZZ")], {}),
    ("DMP.from_dict", [C("DMP"), {(1, 1): 1, (0, 0): 2}, -1, D("QQ")], {}),
    ("DMP.from_dict", [C("DMP"), {(2,): 1}, -2, D("ZZ")], {}),
    # nullspace_from_rref with pivots past the matrix: SDM's KeyError,
    # DDM's IndexError (were panics).
    *(
        (op, [OB(f"sympy.polys.matrices.{mod}.{cls}", rep, shape, D("ZZ")), pv], {})
        for op, mod, cls, rep, shape in [
            ("SDM.nullspace_from_rref", "sdm", "SDM", {0: {0: 1}}, (1, 3)),
            ("SDM.nullspace_from_rref", "sdm", "SDM", {1: {1: 1}}, (2, 3)),
            ("SDM.nullspace_from_rref", "sdm", "SDM", {0: {0: 1}, 1: {2: 1}}, (2, 3)),
            ("DDM.nullspace_from_rref", "ddm", "DDM", [[1, 0]], (1, 2)),
        ]
        for pv in ([4], [0], [1])
    ),
    # Panic: `factors[0]` of no factors when x is a number (SymPy's
    # IndexError).
    ("minimal_polynomial", [E("sqrt(2)"), E("0")], {}),
    ("minimal_polynomial", [E("sqrt(2) + 1"), E("2")], {}),
    ("minimal_polynomial", [E("1"), E("0")], {}),
]

CALL = "call(lib, op, args, kwargs) of just/capi/gen_capi_native_tests.py"


def assert_call(stored_sympy_reference, op, args, kwargs):
    return assert_same_as_sympy(
        stored_sympy_reference,
        CALL,
        {"op": op, "args": tagged(args), "kwargs": tagged(kwargs)},
        lambda lib: call(lib, op, args, kwargs),
    )


REFUSED = [
    ("dup_zz_factor", [[2, 4, 2], D("GF(5)")], {}),
    ("dup_zz_factor", [[2, 4, 2], D("QQ")], {}),
    ("dup_zz_factor_sqf", [[2, 4, 2], D("GF(5)")], {}),
    ("dup_zz_mignotte_bound", [[2, 4, 2], D("GF(5)")], {}),
    ("dup_zz_irreducible_p", [[2, 4, 2], D("GF(5)")], {}),
    ("dup_zz_cyclotomic_factor", [[1, 0, -1], D("GF(5)")], {}),
    ("dup_zz_zassenhaus", [[1, 0, -1], D("GF(5)")], {}),
    ("dmp_zz_factor", [[[1], [0], [-1]], 1, D("GF(5)")], {}),
    ("dmp_zz_mignotte_bound", [[[1], [0], [-1]], 1, D("GF(5)")], {}),
]


@pytest.mark.parametrize("op,args,kwargs", REFUSED)
def test_zz_only_refuses_other_domains(op, args, kwargs, stored_sympy_reference):
    # The compatibility entry for dup_zz_factor deliberately preserves
    # source-domain behavior.
    if op == "dup_zz_factor":
        assert_call(stored_sympy_reference, op, args, kwargs)
        return
    assert call(sympy_bela, op, args, kwargs)[0] == "NotImplementedError"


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


def test_gf_edf_zassenhaus_degree_zero(stored_sympy_reference):
    # gf_degree(f) // n: ZeroDivisionError for n = 0 (was a panic). The
    # polys kernels word ZeroDivisionError as polynomial division.
    args = [[1, 1, 1, 1], 0, 5, D("ZZ")]
    got = call(sympy_bela, "gf_edf_zassenhaus", args, {})
    expected = stored_outcome(
        stored_sympy_reference,
        CALL,
        {"op": "gf_edf_zassenhaus", "args": tagged(args), "kwargs": {}},
        lambda lib: call(lib, "gf_edf_zassenhaus", args, {}),
    )
    assert got[0] == expected[0] == "ZeroDivisionError"


def _pass5_outcome(lib, code):
    """Run `code` (with `LIB` naming the library) and return `r`'s srepr,
    or the exception class and message."""
    ns = {"LIB": lib}
    try:
        exec(f"from {lib.__name__} import *\n" + code.replace("LIB", lib.__name__), ns)  # noqa: S102 - trusted regression programs
    except Exception as e:  # noqa: BLE001 - the exception is the outcome
        return (type(e).__name__, str(e))
    r = ns["r"]
    return repr(r) if isinstance(r, (list, tuple, int)) else lib.srepr(r)


@pytest.mark.parametrize(
    "code",
    [
        # dmp_nth: an n past a machine word is past the list (was
        # OverflowError); a negative one is the IndexError.
        "from LIB.polys.densebasic import dmp_nth; from LIB.polys.domains import ZZ; r = dmp_nth([[1], [2]], 5*10**19, 1, ZZ)",
        "from LIB.polys.densebasic import dmp_nth; from LIB.polys.domains import ZZ; r = dmp_nth([1, 2], 5*10**19, 0, ZZ)",
        "from LIB.polys.densebasic import dmp_nth; from LIB.polys.domains import ZZ; r = dmp_nth([[1], [2]], -5*10**19, 1, ZZ)",
        "from LIB.polys.densebasic import dmp_nth; from LIB.polys.domains import ZZ; r = dmp_nth([[1], [2]], 1, 1, ZZ)",
        # dup_lshift: `f + [K.zero]*n` repeats nothing for n < 1 (was
        # OverflowError); past an index-sized int is Python's OverflowError.
        "from LIB.polys.densearith import dup_lshift; from LIB.polys.domains import ZZ; r = dup_lshift([ZZ(1), ZZ(2)], -2, ZZ)",
        "from LIB.polys.densearith import dup_lshift; from LIB.polys.domains import ZZ; r = dup_lshift([], -2, ZZ)",
        "from LIB.polys.densearith import dup_lshift; from LIB.polys.domains import ZZ; r = dup_lshift([ZZ(1), ZZ(2)], 2, ZZ)",
        "from LIB.polys.densearith import dup_lshift; from LIB.polys.domains import ZZ; r = dup_lshift([ZZ(1), ZZ(2)], 5*10**19, ZZ)",
        # dup_rshift: `f[:-n]` with Python's slice bounds.
        "from LIB.polys.densearith import dup_rshift; from LIB.polys.domains import ZZ; r = dup_rshift([ZZ(1), ZZ(2), ZZ(3)], -2, ZZ)",
        "from LIB.polys.densearith import dup_rshift; from LIB.polys.domains import ZZ; r = dup_rshift([ZZ(1), ZZ(2), ZZ(3)], 0, ZZ)",
        "from LIB.polys.densearith import dup_rshift; from LIB.polys.domains import ZZ; r = dup_rshift([ZZ(1), ZZ(2), ZZ(3)], 1, ZZ)",
        "from LIB.polys.densearith import dup_rshift; from LIB.polys.domains import ZZ; r = dup_rshift([ZZ(1), ZZ(2), ZZ(3)], 5*10**19, ZZ)",
        "from LIB.polys.densearith import dup_rshift; from LIB.polys.domains import ZZ; r = dup_rshift([ZZ(1), ZZ(2), ZZ(3)], -5*10**19, ZZ)",
    ],
)
def test_pass5_dense_findings(code, stored_sympy_reference):
    assert_same_as_sympy(
        stored_sympy_reference,
        "repr or srepr of r after exec(code), or (exception, message)",
        {"code": code},
        lambda lib: _pass5_outcome(lib, code),
    )


@pytest.mark.parametrize(
    "args",
    [
        # Panics: `a % m` with m = 0 (ZeroDivisionError).
        [3, 12, 0],
        [4, -2, -6],
        [-3, 6, 9],
    ],
)
def test_linear_congruence_panics(args, stored_sympy_reference):
    # Untyped comparison only: bela returns Python ints where SymPy
    # returns Integers (the typed render differs for the solved rows).
    assert_call(stored_sympy_reference, "linear_congruence", args, {})


@pytest.mark.parametrize(
    "f", [E("[1, 2, 3]"), E("[87, 4, 80, 17, 9, 12, 49, 26]"), E("[5]")]
)
def test_pass7_dup_mignotte_bound_is_an_integer(f, stored_sympy_reference):
    # SymPy's bound is a SymPy Integer (`_ceil(bound / 2) * 2`).
    assert_call(stored_sympy_reference, "dup_zz_mignotte_bound", [f, E("ZZ")], {})
    from sympy_bela.sympy.polys.factortools import dup_zz_mignotte_bound

    assert type(dup_zz_mignotte_bound([1, 2, 3], sympy_bela.ZZ)).__name__ == "Integer"
