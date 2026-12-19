"""``ExprBuilder``: building, validation, nested shapes, copies and pickling,
errors and signatures (SymPy PR #30132's original tests and live-source
checks against SymPy)."""

import copy
import operator
import pickle

import pytest
from sympy.core.expr import ExprBuilder as Reference
from sympy_bela.sympy import Add, Mul, Pow, symbols
from sympy_bela.sympy.core.expr import ExprBuilder

x, y, z = symbols("x y z")


def test_ExprBuilder():
    eb = ExprBuilder(Mul)
    eb.args.extend([x, x])
    assert eb.build() == x**2

    # append_argument should call the validator without raising a TypeError:
    validated = []
    eb = ExprBuilder(Mul, [x], validator=lambda *args: validated.append(args))
    eb.append_argument(x)
    assert eb.args == [x, x]
    assert validated[-1] == (x, x)
    assert eb.build() == x**2

    # search_element should recurse into nested ExprBuilder arguments:
    inner = ExprBuilder(Mul, [y])
    outer = ExprBuilder(Mul, [x, inner])
    assert outer.search_element(x) == (0,)
    assert outer.search_element(y) == (1, 0)
    assert outer.search_element(z) is None


def test_validation_shapes_and_timing():
    seen = []
    inner = ExprBuilder(
        Add, [x, 1], validator=lambda *args: seen.append(("inner", args))
    )
    outer = ExprBuilder(
        Pow, [inner, 2], validator=lambda *args: seen.append(("outer", args))
    )
    assert seen == [("inner", (x, 1)), ("inner", (x, 1)), ("outer", (x + 1, 2))]
    seen.clear()
    assert outer.build() == (x + 1) ** 2
    assert seen == [("inner", (x, 1)), ("outer", (x + 1, 2))]
    seen.clear()
    assert outer.build(check=False) == (x + 1) ** 2
    assert seen == [("inner", (x, 1))]  # parent check=False is not recursive
    seen.clear()
    assert outer.validate() is None
    assert seen == [("inner", (x, 1)), ("outer", (x + 1, 2))]
    assert ExprBuilder._build_args([inner, y]) == [x + 1, y]


def test_append_nested_shape_check_false_and_exception_mutation():
    seen = []
    builder = ExprBuilder(
        Mul, [x], validator=lambda *args: seen.append(args), check=False
    )
    assert seen == []
    assert builder.append_argument(ExprBuilder(Add, [y, 1])) is None
    assert seen == [(x, y + 1)]
    builder.append_argument(z, check=False)
    assert seen == [(x, y + 1)]
    assert builder.args[-1] is z

    error = RuntimeError("validator failure")

    def fail(*args):
        seen.append(args)
        raise error

    builder.validator = fail
    with pytest.raises(RuntimeError) as caught:
        builder.append_argument(x)
    assert caught.value is error
    assert builder.args[-1] is x  # append happens before validation; no rollback
    assert seen[-1] == (x, y + 1, z, x)
    with pytest.raises(RuntimeError) as caught:
        builder.build()
    assert caught.value is error
    assert builder.build(check=False) == x**2 * z * (y + 1)


def test_normal_construction_build_and_exceptions():
    args = [x]
    builder = ExprBuilder(Mul, args)
    assert builder.args is args
    assert builder[0] is Mul
    assert builder[1] is x
    assert repr(builder) == "x"
    with pytest.raises(TypeError, match="op 3 needs to be callable"):
        ExprBuilder(3)
    error = RuntimeError("operation")

    def op(*args):
        raise error

    with pytest.raises(RuntimeError) as caught:
        ExprBuilder(op, [x]).build()
    assert caught.value is error
    first = ExprBuilder(Mul)
    second = ExprBuilder(Mul)
    first.append_argument(x)
    assert second.args == []


@pytest.mark.parametrize("cls", [Reference, ExprBuilder])
def test_shape_alias_and_direct_writes(cls):
    args = [2, 3]
    obj = cls(operator.add, args)
    assert obj.args is args
    assert obj[0] is operator.add
    assert obj[1] == 2
    assert obj.build() == 5
    args[0] = 9
    assert repr(obj) == "12"


@pytest.mark.parametrize("cls", [Reference, ExprBuilder])
def test_copies_and_pickle(cls):
    args = [2, 3]
    obj = cls(operator.add, args)
    assert copy.copy(obj).args is args
    assert copy.deepcopy(obj).args is not args
    for protocol in range(6):
        restored = pickle.loads(pickle.dumps(obj, protocol))
        assert type(restored) is cls
        assert restored.build() == 5


def test_errors_match_live_source():
    def failures(cls):
        def attempt(fn):
            try:
                fn()
            except TypeError as exc:
                return type(exc).__name__, str(exc)
            raise AssertionError("expected an exception")

        obj = cls(operator.add, [1, 2], validator=operator.add)
        return [
            attempt(lambda: cls(1)),
            attempt(lambda: obj["x"]),
            attempt(lambda: obj[1.5]),
        ]

    assert failures(ExprBuilder) == failures(Reference)


def test_all_signatures_match_live_source():
    import inspect

    for name in (
        "__init__",
        "_build_args",
        "__getitem__",
        "__repr__",
        "append_argument",
        "build",
        "search_element",
        "validate",
    ):
        assert inspect.signature(getattr(ExprBuilder, name)) == inspect.signature(
            getattr(Reference, name)
        )
