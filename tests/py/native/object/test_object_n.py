"""Object-N, against live SymPy.

G24: ``Basic.__new__`` keeps raw arguments as they are, and its keyword
error. G28: a captured object default
(``VectorKind(element_kind=NumberKind)``).
"""

import importlib
import inspect

import pytest


def basic(lib):
    return importlib.import_module(f"{lib}.core.basic").Basic


def outcome(call):
    try:
        call()
        return ("ok",)
    except Exception as e:  # noqa: BLE001 - compare exception classes
        return (type(e).__name__, str(e))


@pytest.mark.parametrize("value", [[1], [], object, "text", (lambda: 0)])
def test_basic_new_keeps_raw_arguments(value):
    for lib in ("sympy", "sympy_bela"):
        Basic = basic(lib)
        Plain = type("Plain", (Basic,), {})
        obj = Basic.__new__(Plain, value)
        assert obj.args[0] is value
        if isinstance(value, list):
            value.append(2)
            assert obj.args[0] is value and obj.args[0][-1] == 2
            value.pop()


@pytest.mark.parametrize("kwargs", [{"foo": 1}, {"args": 1}, {"a": 1, "b": 2}])
def test_basic_new_keyword_error(kwargs):
    results = []
    for lib in ("sympy", "sympy_bela"):
        Basic = basic(lib)
        Plain = type("Plain", (Basic,), {})
        results.append(
            (
                outcome(lambda B=Basic, P=Plain: B.__new__(P, **kwargs)),
                outcome(lambda P=Plain: P(**kwargs)),
            )
        )
    assert results[0] == results[1]


# G28: a captured object default.


def vector_kind(lib):
    return importlib.import_module(f"{lib}.vector.kind")


def test_vector_kind_default_is_the_captured_object():
    for lib in ("sympy", "sympy_bela"):
        module = vector_kind(lib)
        number_kind = importlib.import_module(f"{lib}.core.kind").NumberKind
        sig = inspect.signature(module.VectorKind.__new__)
        assert str(sig) == "(cls, element_kind=NumberKind)"
        assert sig.parameters["element_kind"].default is number_kind
        assert module.VectorKind().element_kind is number_kind
        assert module.VectorKind() is module.VectorKind(number_kind)
        assert repr(module.VectorKind()) == "VectorKind(NumberKind)"


def test_vector_kind_explicit_element_kind():
    for lib in ("sympy", "sympy_bela"):
        module = vector_kind(lib)
        kinds = importlib.import_module(f"{lib}.core.kind")
        k = module.VectorKind(kinds.BooleanKind)
        assert k.element_kind is kinds.BooleanKind
        assert repr(k) == "VectorKind(BooleanKind)"
