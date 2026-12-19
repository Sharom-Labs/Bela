"""Intersections and complements of intervals whose endpoints mix a
``Float`` with an equal ``Integer`` (``Float(0)`` and ``0``) match SymPy's
``srepr``.

SymPy's ``intersection_sets(Interval, Interval)`` tests ``end - start == 0``
with Python arithmetic, where ``Float(0) - 0`` is the integer ``0``: an
intersection that collapses to the open ``(0, Float(0))`` is empty, though
``Interval.open(Float(0), 0)`` built directly is kept.

The grid leaves out ``S.Reals`` and unions of two such intervals: there
SymPy's own result depends on the order of a Python ``set``, so on the
hash seed."""

import itertools

import sympy_bela.sympy as sympy_bela
import pytest
import sympy
from case_batches import case_batches, run_cases
from module_namespace import public
from support.adoptions.subset_adoptions import subset_secondary_expected

ENDS = ["0", "Float(0)", "1", "Float(1)", "2"]
VALUE = {"0": 0, "Float(0)": 0, "1": 1, "Float(1)": 1, "2": 2}


def _intervals():
    out = []
    for a, b in itertools.product(ENDS, repeat=2):
        if VALUE[a] <= VALUE[b]:
            for lo, ro in itertools.product([False, True], repeat=2):
                out.append((a, b, f"Interval({a}, {b}, {lo}, {ro})"))
    return out


def _mixed(i, j):
    """Whether an endpoint of `i` equals one of `j` only in value."""
    return any(VALUE[p] == VALUE[q] and p != q for p in i[:2] for q in j[:2])


INTERVALS = [i[2] for i in _intervals()]
PAIRS = [
    (i[2], j[2]) for i, j in itertools.product(_intervals(), repeat=2) if _mixed(i, j)
]
POINTS = [
    "FiniteSet(0)",
    "FiniteSet(Float(0))",
    "FiniteSet(0, Float(0))",
    "FiniteSet(Float(1), 2)",
]

CASES = [
    # The reported cases.
    "Intersection(Interval.open(0, 2), Interval.open(Float(0), 0))",
    "Complement(Interval.open(0, 2), FiniteSet(0, Float(0)))",
    # Direct construction keeps the empty open interval, as SymPy does.
    "Interval.open(Float(0), 0)",
    "Interval.open(0, Float(0))",
    "Interval.open(Float(0), 0).is_empty",
    "Interval(-oo, 0) - FiniteSet(Float(0))",
    "Complement(Interval(-oo, Float(0)), FiniteSet(0))",
    "Interval(Float(0), 2) - FiniteSet(0)",
    "Interval(0, 2).intersect(FiniteSet(0, Float(0)).complement(S.Reals))",
    # `measure` is `end - start`, also with Python arithmetic.
    *(f"{i}.measure" for i in INTERVALS),
    *(f"{i} - {p}" for i in INTERVALS for p in POINTS),
    *(f"Complement({p}, {i})" for i in INTERVALS for p in POINTS),
    *(f"{op}({a}, {b})" for a, b in PAIRS for op in ("Intersection", "Complement")),
]


def run(lib, src):
    ns = public(lib)
    try:
        v = eval(src, ns)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}"
    return v if isinstance(v, (bool, type(None))) else lib.srepr(v)


@pytest.mark.parametrize("batch", case_batches(CASES))
def test_same_as_sympy(batch, sympy_reference):
    run_cases(batch, lambda src: _test_same_as_sympy(src, sympy_reference))


def _test_same_as_sympy(src, sympy_reference):
    case = src
    got = sympy_reference.measure("sympy_bela", case, lambda: run(sympy_bela, src))
    reference = sympy_reference.expected_value(case, lambda: run(sympy, src))
    # #26872's direct subset rules prove that equal closed singleton
    # intervals subtract to EmptySet, unlike 1.14's mixed-endpoint bug.
    assert got == subset_secondary_expected(src, reference)
