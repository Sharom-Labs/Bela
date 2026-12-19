"""Holonomic argument coercion, ignored arguments and error propagation."""

import pytest


@pytest.fixture
def function():
    from sympy_bela.sympy import QQ, Symbol
    from sympy_bela.sympy.holonomic import DifferentialOperators, HolonomicFunction

    x = Symbol("t2_x")
    _, dx = DifferentialOperators(QQ.old_poly_ring(x), "Dx")
    return HolonomicFunction(dx - 1, x, 0, [1]), x


def test_singularity_exception_keeps_function_view():
    from sympy_bela.sympy import QQ, Symbol
    from sympy_bela.sympy.holonomic import DifferentialOperators, HolonomicFunction
    from sympy_bela.sympy.holonomic.holonomicerrors import SingularityError

    x = Symbol("x")
    _, dx = DifferentialOperators(QQ.old_poly_ring(x), "Dx")
    f = HolonomicFunction(x * dx - 1, x, 1, [1])
    with pytest.raises(SingularityError) as caught:
        f.evalf([0])
    assert isinstance(caught.value.holonomic, HolonomicFunction)
    assert caught.value.x0 == 0


def test_explicit_none_constructor_preserves_callback_exception():
    from sympy_bela.sympy import Symbol, exp
    from sympy_bela.sympy.holonomic import expr_to_holonomic

    error = RuntimeError("initial-condition truth sentinel")

    class Initial:
        def __bool__(self):
            raise error

    x = Symbol("x")
    with pytest.raises(RuntimeError) as caught:
        expr_to_holonomic(exp(x), x, x0=None, y0=Initial())
    assert caught.value is error


@pytest.mark.parametrize("domain", ["QQ", object()])
def test_constructor_keeps_primitive_domain_downcast(domain):
    from sympy_bela.sympy import exp, symbols
    from sympy_bela.sympy.holonomic.holonomic import expr_to_holonomic

    x = symbols("x")
    with pytest.raises(TypeError):
        expr_to_holonomic(exp(x), x, domain=domain)


def test_composition_preserves_coercion_exception_identity(function):
    f, _ = function
    error = RuntimeError("t2 point coercion")

    class Point:
        def _sympy_(self):
            raise error

    with pytest.raises(RuntimeError) as caught:
        f.composition(object(), Point())
    assert caught.value is error


def test_composition_ignores_extra_positionals_and_keywords(function):
    f, x = function

    class Untouched:
        def __getattribute__(self, name):
            raise AssertionError(f"extra argument inspected: {name}")

    expected = f.composition(x, 0, [1])
    actual = f.composition(x, 0, [1], Untouched(), ignored=Untouched())
    assert actual == expected


def test_path_evalf_ignores_scalar_step_size(function):
    f, _ = function
    assert f.evalf([1], method="Euler", h=0.0001) == [2]


@pytest.mark.parametrize("method", ["evalf", "integrate"])
def test_iter_descriptor_error_is_not_swallowed(function, method):
    f, _ = function
    error = RuntimeError("t2 iterable descriptor")

    class Points:
        @property
        def __iter__(self):
            raise error

    with pytest.raises(RuntimeError) as caught:
        getattr(f, method)(Points())
    assert caught.value is error
