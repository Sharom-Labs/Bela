"""``Function.is_singular`` against SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize(
    "name",
    [
        "Function",
        "Abs",
        "re",
        "im",
        "sign",
        "arg",
        "conjugate",
        "exp",
        "log",
        "LambertW",
        "sin",
        "cos",
        "tan",
        "cot",
        "sec",
        "csc",
        "sinc",
        "gamma",
        "asin",
        "acos",
        "asec",
        "acsc",
        "atan",
        "acot",
        "atan2",
        "erf",
        "sinh",
    ],
)
@pytest.mark.parametrize("point", ["0", "1", "-1", "I", "oo", "zoo", "x", "-1/E"])
def test_reference_builtin_singularities(name, point):
    def check(lib):
        return getattr(lib, name).is_singular(lib.sympify(point))

    assert check(sympy_bela) == check(sympy)


def test_non_boolean_property_is_unknown_not_merely_truthy():
    def check(lib):
        class Caller:
            _singularities = (lib.S.Zero,)

        class Difference:
            is_zero = object()

        class Argument:
            def __sub__(self, other):
                return Difference()

        return lib.Function.is_singular.__func__(Caller, Argument())

    assert check(sympy_bela) == check(sympy) is None


@pytest.mark.parametrize("name", ["exp", "log", "atan"])
@pytest.mark.parametrize("argument", ["x", None, [1]])
def test_argument_is_not_silently_sympified(name, argument):
    def check(lib):
        try:
            return getattr(lib, name).is_singular(argument)
        except Exception as error:  # noqa: BLE001
            return type(error).__name__, str(error)

    assert check(sympy_bela) == check(sympy)
