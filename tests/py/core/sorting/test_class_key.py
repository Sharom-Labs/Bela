"""``class_key()`` of Function classes (builtin and undefined) and of
subclasses of the core classes, against SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize(
    "name",
    [
        "exp",
        "log",
        "sin",
        "cos",
        "tan",
        "cot",
        "sinh",
        "cosh",
        "tanh",
        "coth",
        "conjugate",
        "re",
        "im",
        "arg",
        "Abs",
        "gamma",
        "atan2",
        "Heaviside",
        "floor",
        "erf",
        "Function",
    ],
)
def test_builtin_function_class_keys(name):
    assert getattr(sympy_bela, name).class_key() == getattr(sympy, name).class_key()


@pytest.mark.parametrize("nargs", [None, 0, 1, 2, (1, 2)])
def test_undefined_function_class_keys(nargs):
    kwargs = {} if nargs is None else {"nargs": nargs}
    actual = sympy_bela.Function("fresh_class_key", **kwargs)
    expected = sympy.Function("fresh_class_key", **kwargs)
    assert actual.class_key() == expected.class_key()


def test_live_function_name_not_frozen_head_metadata():
    def check(lib):
        function = lib.Function("live_key_function", nargs=1)
        before = function.class_key()
        function.__name__ = "sin"
        after = function.class_key()
        function.__name__ = "renamed_key_function"
        return before, after, function.class_key()

    assert check(sympy_bela) == check(sympy)


def test_caller_nargs_isinstance_not_class_name_heuristic():
    def check(lib):
        class Naturals0:
            pass

        class Caller:
            nargs = Naturals0()

        if lib is sympy:
            return lib.Function.class_key.__func__(Caller)
        return lib.Function.class_key.__func__(Caller)

    assert check(sympy_bela) == check(sympy) == (4, 10000, "Caller")


@pytest.mark.parametrize("owner", ["Basic", "Atom", "Add", "Mul", "Pow", "Number"])
def test_class_key_subclasses(owner):
    outputs = []
    for lib in [sympy, sympy_bela]:
        cls = type("Derived", (getattr(lib, owner),), {})
        outputs.append(cls.class_key())
    assert outputs[0] == outputs[1]
