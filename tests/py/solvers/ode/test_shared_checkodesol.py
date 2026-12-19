"""Container and inference policy belongs to the shared ODE operation."""

import pytest
from sympy_bela.sympy import Eq, Function, Symbol, Tuple
from sympy_bela.sympy.solvers.ode.subscheck import checkodesol

x = Symbol("x")
C1 = Symbol("C1")
f = Function("f")


@pytest.mark.parametrize("container", [list, tuple, set, Tuple])
def test_solution_container(container):
    sol = (
        container([Eq(f(x), C1), Eq(f(x), x)])
        if container is not Tuple
        else Tuple(Eq(f(x), C1), Eq(f(x), x))
    )
    result = checkodesol(f(x).diff(x), sol)
    assert type(result) is container
    if container is Tuple:
        assert len(result) == 1
        assert result[0] == [(True, 0), (False, 1)]
    else:
        assert set(result) == {(True, 0), (False, 1)}


def test_system_dispatch():
    assert checkodesol([f(x).diff(x)], [Eq(f(x), C1)]) == (True, [0])


def test_explicit_invalid_function():
    with pytest.raises(ValueError, match="func must be a function of one variable"):
        checkodesol(f(x).diff(x), C1, func=x)


def test_inference_from_solution():
    assert checkodesol(x, Eq(f(x), C1)) == (False, x)
