"""#29029: recursive sequences participate in termwise set-domain operations."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as s
from sympy_bela.sympy.series.sequences import RecursiveSeq

EXPECTED = {
    "self_add": "4",
    "self_mul": "4",
    "period_add": "[2, 4, 4, 7, 9, 15]",
    "period_mul": "[1, 4, 3, 10, 8, 26]",
    "formula_add": "[2, 5, 11, 19, 30, 44, 62, 85]",
    "formula_mul": "[1, 4, 18, 48, 125, 288, 637, 1344]",
}


def original(module, case):
    n = module.Symbol("n")
    f = module.Function("f")
    cls = importlib.import_module(module.__name__ + ".series.sequences").RecursiveSeq
    sequence = cls(f(n - 1) + f(n - 2), f(n), n, [0, 1])
    if case.startswith("self"):
        other, points = sequence, [3]
    elif case.startswith("period"):
        other, points = module.SeqPer((1, 2), (n, 2, 7)), range(2, 8)
    else:
        other, points = module.SeqFormula(n**2, (n, 1, 8)), range(1, 9)
    result = sequence + other if case.endswith("add") else sequence * other
    values = [result.coeff(point) for point in points]
    return str(values[0] if case.startswith("self") else values)


@pytest.mark.parametrize("case", EXPECTED)
def test_original_recursive_arithmetic_uses_interval_sets(case):
    with pytest.raises(TypeError, match="^Input args to Union must be Sets$"):
        original(sympy, case)
    assert original(s, case) == EXPECTED[case]


@pytest.mark.parametrize("start", [-3, 0, 2])
@pytest.mark.parametrize("evaluate", [False, True])
def test_recursive_intersections_and_coefficients(start, evaluate):
    n = s.Symbol("n")
    f = s.Function("f")
    recursive = RecursiveSeq(f(n - 1) + f(n - 2), f(n), n, [0, 1], start)
    periodic = s.SeqPer((3, 5, 7), (n, start + 1, start + 9))
    for cls in (s.SeqAdd, s.SeqMul):
        result = cls(recursive, periodic, evaluate=evaluate)
        assert result.interval == s.Interval(start + 1, start + 9)
        for point in range(start + 1, start + 10):
            a, b = recursive.coeff(point), periodic.coeff(point)
            assert result.coeff(point) == (a + b if cls is s.SeqAdd else a * b)


def test_preserve_114_public_recursive_interval_pair():
    # Adopt the corrected arithmetic, not an unrelated public tuple->Set API
    # retarget: only internal set operations require Interval normalization.
    n = s.Symbol("n")
    f = s.Function("f")
    sequence = RecursiveSeq(f(n - 1) + f(n - 2), f(n), n, [0, 1])
    assert type(sequence.interval) is tuple
    assert sequence.interval == (s.S.Zero, s.oo)
