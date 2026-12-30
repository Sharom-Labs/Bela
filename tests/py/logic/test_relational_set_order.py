"""Relational dummy assignment follows CPython set pop/update order."""

from pathlib import Path

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

EXPRESSIONS = [
    "Equivalent(Lt(0,x),x,Gt(0,x))",
    "Equivalent(x,Lt(2,x),Le(0,harmonic(x)))",
    "Equivalent(x,Gt(y,0),Eq(z,1))",
    "Equivalent(x,Gt(y,0),Gt(z,0),Gt(x,1))",
    "Xor(Eq(x,0),Le(x,0),Gt(x,0),x)",
    "Implies(And(x>0,y>0),Or(y<0,z>0))",
    "Equivalent(x,Gt(sin(y),0),Le(harmonic(z),0))",
    # a Piecewise's ExprCondPairs hash as Basic: their arguments
    "Equivalent(~Ge(y**2,x+z),Ge(log(5),-1/(2*x)),Or(Lt(z,Piecewise((7,x<=7),(6,True))),Eq(beta(2,x),cos(y))))",
    "Equivalent(x,Gt(y,Piecewise((1,z>0),(2,True))),Le(z,Piecewise((y,y>1),(0,True))))",
]
DONTCARES = ["None", "Eq(y,0)", "Or(Eq(y,0),Eq(z,0),Eq(x,2))"]


# Isolate operations: the oracle's unnamed Dummy counter can itself change
# a minimum-cover tie when its generated names cross a decimal boundary.
# Test the set-order repair independently of that separate history issue.
CASES = [(e, f, "None") for e in EXPRESSIONS for f in [None, "cnf", "dnf"]]
CASES += [(e, None, dc) for e in EXPRESSIONS[:2] for dc in DONTCARES[1:]]


SEEDS = ["0", "1", "42", "99"]


@pytest.fixture(scope="module")
def seed_processes():
    """One process per hash seed that has imported bela, and one that has
    imported SymPy: each case is a fork of it, so none pays for the import."""
    from pristine_python import PristinePython

    runners = {
        (engine, seed): PristinePython(seed, preload_bela=engine != "sympy")
        for engine in ["sympy", "sympy_bela.sympy"]
        for seed in SEEDS
    }
    yield runners
    for runner in runners.values():
        runner.close()


# One case in a fresh child of the given hash seed.
CHILD = """
from importlib import import_module
import sys
sys.path.insert(0, sys.argv[1])
from module_namespace import public
module = import_module(sys.argv[2])
expression, form, dontcare = sys.argv[3], sys.argv[4] or None, sys.argv[5]
ns = public(module)
ns.update(zip('xyz', module.symbols('x y z')))
print(module.srepr(module.simplify_logic(
    eval(expression, ns), form=form, deep=True, dontcare=eval(dontcare, ns))))
"""


def seeded(runners, module, seed, expression, form, dontcare):
    result = runners[module, seed].run(
        CHILD,
        [
            str(Path(__file__).resolve().parents[1] / "support"),
            module,
            expression,
            form or "",
            dontcare,
        ],
    )
    assert result.returncode == 0, result.stderr
    return result.stdout


@pytest.mark.parametrize("expression,form,dontcare", CASES)
@pytest.mark.parametrize("seed", SEEDS)
def test_relational_set_order_hash_seeds(
    expression, form, dontcare, seed, seed_processes, sympy_reference
):
    # Hashes come from the current interpreter, not a hard-coded fuzz seed.
    # SymPy's answer for this seed comes from the reference-only cache; the
    # bela child always runs.
    expected = sympy_reference.expected(
        ["seeded", seed, expression, form, dontcare],
        lambda: seeded(seed_processes, "sympy", seed, expression, form, dontcare),
    )
    got = seeded(seed_processes, "sympy_bela.sympy", seed, expression, form, dontcare)
    assert got == expected, (expression, form, dontcare, seed)


def test_simplify_equivalent_relational_order():
    def run(module):
        x = module.Symbol("x")
        return module.srepr(
            module.simplify(
                module.Equivalent(x, module.Lt(2, x), module.Le(0, module.harmonic(x)))
            )
        )

    assert run(sympy_bela) == run(sympy)
