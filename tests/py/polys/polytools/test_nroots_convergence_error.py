"""Failed numerical polynomial roots raise NoConvergence, not ValueError."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "polynomial",
    [
        'x**3-6*x**2-Float("2e20")*x',
        "x**5-x+1",
        "(x**2-2)**2",
        "x**2-1",
    ],
)
@pytest.mark.parametrize("maxsteps", [0, 1, 50])
def test_nroots_convergence_error(polynomial, maxsteps):
    def run(module):
        ns = public(module)
        ns["x"] = module.Symbol("x")
        try:
            result = eval(f"Poly({polynomial},x).nroots(maxsteps={maxsteps})", ns)
            return "ok", module.srepr(result)
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    assert run(sympy_bela) == run(sympy), (polynomial, maxsteps)


@pytest.mark.parametrize(
    "matrix_class",
    [
        "Matrix",
        "ImmutableMatrix",
        "SparseMatrix",
        "ImmutableSparseMatrix",
    ],
)
def test_eigenvals_nroots_convergence_error(matrix_class):
    def run(module):
        ns = public(module)
        ns["x"] = module.Symbol("x")
        source = f'{matrix_class}([[1,0,2],[1,0,x],[1/Float("1e-20"),0,5]]).eigenvals()'
        try:
            values = eval(source, ns)
            return "ok", sorted((module.srepr(k), v) for k, v in values.items())
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    # The master block-eigenvalue repair recovers this exact old failure.
    # Keep the 1.14 failure pinned, and require master's complete result
    # rather than accepting arbitrary success or masking NoConvergence.
    assert run(sympy) == ("err", "NoConvergence"), matrix_class
    assert run(sympy_bela) == (
        "ok",
        [
            ("Float('-14142135620.730951', precision=53)", 1),
            ("Float('14142135626.730951', precision=53)", 1),
            ("Integer(0)", 1),
        ],
    ), matrix_class
