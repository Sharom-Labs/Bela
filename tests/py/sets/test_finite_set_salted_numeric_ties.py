"""Symbol hashes participate in the set table even for numeric sort-key ties."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "symbol",
    [
        'Symbol("x")',
        'Symbol("y")',
        'Symbol("r",real=True)',
        'Symbol("p",positive=True)',
        'Symbol("k",integer=True)',
    ],
)
@pytest.mark.parametrize("value", ["-2.5", "0.125", "1e-1000", "1e1000"])
@pytest.mark.parametrize(
    "source",
    [
        "Union(FiniteSet(x,0),FiniteSet(1,hi,lo))",
        "Union(FiniteSet(1,lo,hi),FiniteSet(0,x))",
        "FiniteSet(lo,hi,0,1,x)",
        "FiniteSet(hi,lo,x,Rational(1,3),Rational(2,3))",
        "FiniteSet(lo,hi,x,S.Half,0)",
    ],
)
def test_finite_set_salted_numeric_ties(symbol, value, source):
    def run(module):
        ns = public(module)
        ns.update(
            x=eval(symbol, ns), hi=module.Float(value, 30), lo=module.Float(value, 5)
        )
        return module.srepr(eval(source, ns))

    assert run(sympy_bela) == run(sympy), (symbol, value, source)


@pytest.mark.parametrize("seed", [0, 1, 4, 17])
def test_finite_set_salted_numeric_ties_fresh_seed(seed):
    import os
    import subprocess
    import sys
    from pathlib import Path

    path = Path(__file__).resolve()
    code = """
import runpy,sys
from itertools import product
from pathlib import Path
sys.path.insert(0,str(Path(sys.argv[1]).parents[1] / 'support'))
test=runpy.run_path(sys.argv[1])['test_finite_set_salted_numeric_ties']
for symbol,value,source in product(
    ['Symbol("x")','Symbol("p",positive=True)'],
    ['-2.5','0.125','1e-1000','1e1000'],
    ['Union(FiniteSet(x,0),FiniteSet(1,hi,lo))',
     'FiniteSet(lo,hi,0,1,x)',
     'FiniteSet(hi,lo,x,Rational(1,3),Rational(2,3))',
     'FiniteSet(lo,hi,x,S.Half,0)']):
    test(symbol,value,source)
"""
    subprocess.run(
        [sys.executable, "-c", code, str(path)],
        env=dict(os.environ, PYTHONHASHSEED=str(seed)),
        check=True,
    )
