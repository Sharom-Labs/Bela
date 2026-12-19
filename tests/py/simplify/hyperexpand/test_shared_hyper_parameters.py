"""Helper parameter data is also usable by the standalone adapter."""

import sympy_bela.sympy as s
from sympy_bela.sympy.simplify.hyperexpand import G_Function, Hyper_Function


def test_parameter_queries_preserve_expression_receivers():
    f = Hyper_Function([s.S.Half, -2, 1], [1, 2])
    target = Hyper_Function([s.S.Half + 1, -1, 2], [2, 3])
    g = G_Function([1, 2, 3], [3, 2, 1], [], [])
    original = (f.args, target.args, g.args)
    f.build_invariants()
    f.difficulty(target)
    g.compute_buckets()
    assert (f.args, target.args, g.args) == original
