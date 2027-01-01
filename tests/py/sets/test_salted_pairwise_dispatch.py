"""Exact host hash order determines which symbolic set comparison runs first."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from relational_display import assert_relational_display
from support.adoptions.subset_adoptions import salted_subset_expected

CASES = [
    "SymmetricDifference(Union(S.Integers, Interval(Integer(0), x, False, False)), Interval(Integer(-1), Integer(0), False, False))",
    "Complement(S.Naturals, SymmetricDifference(Interval(Integer(1), Integer(1), False, False), Interval(x, Integer(0), False, False)))",
    "Intersection(S.Integers, Intersection(Interval(Integer(-1), Integer(2), False, False), Interval(x, Integer(2), True, False)))",
    "SymmetricDifference(S.Integers, SymmetricDifference(Interval(Integer(0), x, False, False), Interval(Integer(0), Integer(1), False, False)))",
    "SymmetricDifference(Union(S.Integers, Interval(Integer(0), x, True, False)), Interval(Integer(2), Rational(7, 3), False, False))",
    "Complement(SymmetricDifference(Interval(Integer(0), x, False, False), S.Reals), Complement(Interval(Integer(0), Integer(1), False, False), S.Integers))",
    "Union(S.Integers, Intersection(Interval(x, Integer(0), True, False), Interval(Integer(1), Integer(2), False, True)))",
    "Intersection(SymmetricDifference(Interval(Integer(0), x, False, False), Interval(Integer(-1), Integer(0), False, False)), S.Naturals)",
    "Complement(S.Integers, Complement(Interval(x, Integer(0), False, False), FiniteSet(Integer(0), x)))",
]


# Where SymPy asks whether ceiling(x) is above a bound, which has no answer. The
# intersection with the integers stays as it is.
UNDECIDED = {
    CASES[
        2
    ]: "Intersection(Range(Integer(-1), Integer(3), Integer(1)), Interval(Symbol('x'), Integer(2), true, false))",
    CASES[
        6
    ]: "Union(Integers, Intersection(Interval(Integer(1), Integer(2), false, true), Interval(Symbol('x'), Integer(0), true, false)))",
    CASES[
        7
    ]: "Intersection(Interval(Integer(0), Symbol('x'), false, false), Range(Integer(1), oo, Integer(1)))",
}


def reviewed(source, seed, reference):
    expected = salted_subset_expected(source, seed, reference)
    if source in UNDECIDED and expected[0] == "err":
        assert "Relational: ceiling(x) >" in expected[-1]
        return ["ok", UNDECIDED[source]]
    return expected


@pytest.mark.parametrize("source", CASES)
def test_salted_pairwise_dispatch(source):
    def run(module):
        ns = public(module)
        ns["x"] = module.Symbol("x")
        try:
            return "ok", module.srepr(eval(source, ns))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error)

    import os

    reference = run(sympy)
    expected = reviewed(
        source, int(os.environ.get("PYTHONHASHSEED", "0")), list(reference)
    )
    assert_relational_display(run(sympy_bela), tuple(expected), source)


# Every case in one fresh child per hash seed, printing its outcomes.
CHILD = """
import json,runpy,sys
from pathlib import Path
sys.path.insert(0,str(Path(sys.argv[1]).parents[1]))
sys.path.insert(0,str(Path(sys.argv[1]).parents[1] / 'support'))
from module_namespace import public
from importlib import import_module
module = import_module(sys.argv[2])
cases = runpy.run_path(sys.argv[1])['CASES']
def run(source):
    ns=public(module);ns['x']=module.Symbol('x')
    try:
        return 'ok',module.srepr(eval(source,ns))
    except Exception as error:
        return 'err',type(error).__name__,str(error)
print(json.dumps([run(source) for source in cases]))
"""


def seeded(module, seed):
    import os
    import subprocess
    import sys
    from pathlib import Path

    result = subprocess.run(
        [sys.executable, "-c", CHILD, str(Path(__file__).resolve()), module],
        env=dict(os.environ, PYTHONHASHSEED=str(seed)),
        capture_output=True,
        text=True,
        check=False,
    )
    assert result.returncode == 0, result.stderr
    return result.stdout


@pytest.mark.parametrize("seed", range(16))
def test_salted_pairwise_dispatch_fresh_seed(seed, sympy_reference):
    # SymPy's outcomes for this seed come from the reference-only cache;
    # the bela child always runs.
    import json

    expected = sympy_reference.expected(
        ["seeded", seed, CASES], lambda: seeded("sympy", seed)
    )
    got = seeded("sympy_bela.sympy", seed)
    for source, mine, theirs in zip(
        CASES, json.loads(got), json.loads(expected), strict=True
    ):
        # #26872: all original calls/seeds remain; only reviewed old errors
        # and incidental forms receive literal, independently replayed wants.
        assert_relational_display(mine, reviewed(source, seed, theirs), (seed, source))
