"""Live-source parity for the abstract actuator protocol."""

import importlib
import pickle
from abc import update_abstractmethods

import pytest


def base(lib):
    return importlib.import_module(f"{lib}.physics.mechanics.actuator").ActuatorBase


def outcome(call):
    try:
        return ("ok", call())
    except (TypeError, AttributeError) as e:
        return (type(e).__name__, e.args)


@pytest.mark.parametrize("value", [None, 42, True, "text", [], {}, (1,)])
def test_unbound_primitive_methods(value):
    for method in ("__init__", "to_loads", "__repr__"):
        assert outcome(
            lambda method=method: getattr(base("sympy_bela"), method)(value)
        ) == outcome(lambda method=method: getattr(base("sympy"), method)(value))


def test_abstract_allocation_and_signature_errors():
    for call in (
        lambda C: C(),
        lambda C: C(1),
        lambda C: object.__new__(C),
        lambda C: C.__init__(),
        lambda C: C.to_loads(None, 1),
        lambda C: C.__repr__(self=None, extra=1),
    ):
        assert outcome(lambda call=call: call(base("sympy_bela"))) == outcome(
            lambda call=call: call(base("sympy"))
        )


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_state_alias_copy_and_live_abstractness(lib):
    B = base(lib)
    assert B.__abstractmethods__ == frozenset({"to_loads"})

    class Concrete(B):
        def to_loads(self):
            return self.loads

    x = Concrete()
    assert repr(x) == "Concrete()"
    x.loads = []
    assert x.to_loads() is x.loads
    Concrete.to_loads = B.to_loads
    update_abstractmethods(Concrete)
    with pytest.raises(TypeError):
        Concrete()
    assert x.to_loads() is None


@pytest.mark.parametrize("protocol", range(6))
@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_cyclic_pickle(lib, protocol):
    C = type("PickleActuator", (base(lib),), {"to_loads": lambda self: self.loads})
    C.__module__ = __name__
    globals()["PickleActuator"] = C
    x = C()
    x.loads = []
    x.alias = x.loads
    x.loads.append(x)
    y = pickle.loads(pickle.dumps(x, protocol))
    assert type(y) is C and y.loads is y.alias and y.loads[0] is y
