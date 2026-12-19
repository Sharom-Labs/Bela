"""Descriptor, saved-bound and unbound calls share the host's operators."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from sympy.polys.domains.domain import Domain as ReferenceDomain
from sympy_bela.sympy.polys.domains.domain import Domain


@pytest.mark.parametrize("name", ["add", "sub", "mul"])
@pytest.mark.parametrize(
    "a,b", [(2, 3), (2**100, 7), (True, False), (1.5, 2), ("a", 2)]
)
def test_call_shapes(name, a, b):
    def outcome(function, *args, **kwargs):
        try:
            result = function(*args, **kwargs)
        except Exception as error:  # noqa: BLE001 - compare live errors
            return "raise", type(error).__name__, str(error)
        return "value", type(result).__name__, repr(result)

    expected = outcome(getattr(sympy.ZZ, name), a, b)
    bound = getattr(sympy_bela.ZZ, name)
    assert outcome(bound, a, b) == expected
    assert outcome(bound, a=a, b=b) == expected
    for receiver in (sympy_bela.ZZ, None, object(), 3):
        assert outcome(getattr(Domain, name), receiver, a, b) == expected
        assert outcome(getattr(ReferenceDomain, name), receiver, a, b) == expected
    assert outcome(getattr(Domain, name), self=None, a=a, b=b) == expected


@pytest.mark.parametrize("name", ["add", "sub", "mul"])
@pytest.mark.parametrize("args", [(), (None,), (None, 1), (None, 1, 2, 3)])
def test_unbound_arity_errors_use_the_shared_binder(name, args):
    with pytest.raises(TypeError) as expected:
        getattr(ReferenceDomain, name)(*args)
    with pytest.raises(TypeError) as actual:
        getattr(Domain, name)(*args)
    assert str(actual.value) == str(expected.value)


@pytest.mark.parametrize("name", ["add", "sub", "mul"])
def test_custom_operator_and_reflected_dispatch(name):
    sentinel = object()

    class Left:
        def operation(self, other):
            return NotImplemented

        __add__ = __sub__ = __mul__ = operation

    class Right:
        def operation(self, other):
            return sentinel

        __radd__ = __rsub__ = __rmul__ = operation

    a, b = Left(), Right()
    assert getattr(sympy_bela.ZZ, name)(a, b) is sentinel
    assert getattr(Domain, name)(None, a, b) is sentinel


@pytest.mark.parametrize("name", ["add", "sub", "mul"])
def test_operator_exception_propagates(name):
    class Coefficient:
        def operation(self, other):
            raise RuntimeError("operator callback")

        __add__ = __sub__ = __mul__ = operation

    with pytest.raises(RuntimeError, match="operator callback"):
        getattr(sympy_bela.ZZ, name)(Coefficient(), 1)
