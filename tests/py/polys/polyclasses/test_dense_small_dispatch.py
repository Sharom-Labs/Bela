"""The integer fast path must not steal host-sensitive or overflow cases."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from sympy.polys import densearith as reference_arith
from sympy.polys import densetools as reference_tools
from sympy_bela.sympy.polys import densearith as actual_arith
from sympy_bela.sympy.polys import densetools as actual_tools


@pytest.mark.parametrize("domain", ["ZZ", "QQ"])
@pytest.mark.parametrize("container", [list, tuple])
@pytest.mark.parametrize(
    "f,g",
    [
        ([1, 2, 3], [4, 5]),
        ([True, 2, False], [1, True]),
        ([], [1, 2]),
        ([0, 0], [1]),
        ([2**62, 2**62], [4, 4]),
        ([2**100, 1], [2, -1]),
    ],
)
def test_multiplication_dispatch(domain, container, f, g):
    def run(module, library):
        try:
            value = module.dup_mul(container(f), container(g), getattr(library, domain))
            return type(value).__name__, [type(x).__name__ for x in value], str(value)
        except (TypeError, ValueError, OverflowError) as exc:
            return type(exc).__name__, str(exc)

    assert run(actual_arith, sympy_bela) == run(reference_arith, sympy)


@pytest.mark.parametrize("domain", ["ZZ", "QQ"])
@pytest.mark.parametrize("container", [list, tuple])
@pytest.mark.parametrize("m", [0, 1, 2, 6])
@pytest.mark.parametrize("f", [[1, 2, 3], [True, 2, False], [], [2**62, 2**100, 1]])
def test_differentiation_dispatch(domain, container, m, f):
    def run(module, library):
        try:
            value = module.dup_diff(container(f), m, getattr(library, domain))
            return type(value).__name__, [type(x).__name__ for x in value], str(value)
        except (TypeError, ValueError, OverflowError) as exc:
            return type(exc).__name__, str(exc)

    assert run(actual_tools, sympy_bela) == run(reference_tools, sympy)
