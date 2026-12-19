"""Set deduplication must compare Reals aliases recursively in contents."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "source",
    [
        "Intersection(a,b)",
        "Intersection(b,a)",
        "Union(a,b)",
        "Union(b,a)",
        "Complement(a,b)",
        "SymmetricDifference(a,b)",
        "FiniteSet(a,b)",
        "FiniteSet(b,a)",
        "Intersection(ProductSet(a,a),ProductSet(b,b))",
        "SymmetricDifference(SymmetricDifference(FiniteSet(x),S.Reals),Union(S.Integers,Interval.Ropen(0,1)))",
    ],
)
def test_nested_reals_equality(source):
    def run(module):
        env = public(module)
        env["x"] = module.Symbol("x")
        env["a"] = module.Complement(module.FiniteSet(env["x"]), module.S.Reals)
        env["b"] = module.Complement(
            module.FiniteSet(env["x"]), module.Interval.open(-module.oo, module.oo)
        )
        return module.srepr(eval(source, env))

    assert run(sympy_bela) == run(sympy), source
