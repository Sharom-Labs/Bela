"""Real-root isolation and refinement (continued fractions, Mobius states)."""

import importlib

import pytest
import sympy
from compat_imports import import_compat


@pytest.mark.parametrize(
    "expression",
    ["x**2-2", "x**3-7*x+6", "(x**2-2)*(x**2-3)", "(x-37)*(x+29)", "x**4-10*x**2+1"],
)
@pytest.mark.parametrize("fast", [False, True])
def test_isolation_polynomial_and_mobius_states(expression, fast):
    f = [int(x) for x in sympy.Poly(sympy.sympify(expression)).all_coeffs()]

    def run(package):
        roots = importlib.import_module(package + ".polys.rootisolation")
        lib = import_compat(package)
        return [
            repr(roots.dup_inner_isolate_real_roots(f, lib.ZZ, fast=fast)),
            *(
                repr(getattr(roots, name)(f, lib.ZZ, fast=fast, mobius=mobius))
                for name in (
                    "dup_inner_isolate_positive_roots",
                    "dup_inner_isolate_negative_roots",
                )
                for mobius in (False, True)
            ),
        ]

    assert run("sympy_bela") == run("sympy")


def test_exact_points_and_no_step_refinement():
    f = [1, 0, -2]

    def run(package):
        roots = importlib.import_module(package + ".polys.rootisolation")
        lib = import_compat(package)
        results = [
            roots.dup_step_refine_real_root(f, (2, 2, 1, 1), lib.ZZ),
            roots.dup_inner_refine_real_root(f, (1, 2, 1, 1), lib.ZZ, mobius=True),
            roots.dup_inner_refine_real_root(
                f, (1, 2, 1, 1), lib.QQ, eps=2, mobius=True
            ),
        ]
        assert all(result[0] == f for result in results)
        return [repr(result) for result in results]

    assert run("sympy_bela") == run("sympy")
