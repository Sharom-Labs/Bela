"""get_numbered_constants / iter_numbered_constants: signed counts, lazy and
unbounded indices, and result types match SymPy 1.14."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def run(module, num, start):
    function = importlib.import_module(
        module.__name__ + ".solvers.ode.ode"
    ).get_numbered_constants
    return function([], num=num, start=start)


@pytest.mark.parametrize("num", [-1, -(10**30), 0])
@pytest.mark.parametrize("start", [1, -2, 10**30, 1.5, "a"])
def test_numbered_constants_empty_range(num, start):
    assert run(sympy, num, start) == run(sympy_bela, num, start) == ()


@pytest.mark.parametrize("start", [1, -2, 10**30, -(10**30), 1.5, True])
@pytest.mark.parametrize("num", [1, 3])
def test_numbered_constants_start_and_result_shape(start, num):
    expected = run(sympy, num, start)
    actual = run(sympy_bela, num, start)
    if num == 1:
        assert isinstance(actual, sympy_bela.Symbol)
        assert str(actual) == str(expected)
    else:
        assert type(actual) is type(expected) is tuple
        assert tuple(map(str, actual)) == tuple(map(str, expected))


def test_numbered_constants_does_not_advance_after_last_yield():
    assert str(run(sympy_bela, 1, "a")) == str(run(sympy, 1, "a")) == "Ca"
    for module in (sympy, sympy_bela):
        with pytest.raises(TypeError):
            run(module, 2, "a")


def test_numbered_constants_skips_existing_names():
    for module in (sympy, sympy_bela):
        function = importlib.import_module(
            module.__name__ + ".solvers.ode.ode"
        ).get_numbered_constants
        value = function(module.symbols("C-1 C0 C1"), num=2, start=-1)
        assert tuple(map(str, value)) == ("C2", "C3")


@pytest.mark.parametrize("num", (0, 1, 3))
def test_constant_types_and_iterator(num):
    ode = importlib.import_module("sympy_bela.sympy.solvers.ode.ode")
    reference = importlib.import_module("sympy.solvers.ode.ode")
    x = sympy_bela.Symbol("C1")
    actual = ode.get_numbered_constants(x, num=num)
    if num == 1:
        assert isinstance(actual, sympy_bela.Symbol)
        assert str(actual) == "C2"
    else:
        assert isinstance(actual, tuple)
        assert all(isinstance(s, sympy_bela.Symbol) for s in actual)
        assert str(actual) == str(
            reference.get_numbered_constants(sympy.Symbol("C1"), num=num)
        )
    iterator = ode.iter_numbered_constants(x)
    assert [str(next(iterator)) for _ in range(3)] == ["C2", "C3", "C4"]
