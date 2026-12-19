"""Ground-type placeholder shapes, against live SymPy, without numeric coercion."""

import copy
import importlib
import inspect
import pickle

import pytest


@pytest.mark.parametrize("name", ["_GMPYInteger", "_GMPYRational"])
def test_descriptor(name):
    ours = getattr(importlib.import_module("sympy_bela.sympy.polys.domains.groundtypes"), name)
    source = getattr(importlib.import_module("sympy.polys.domains.groundtypes"), name)
    assert str(inspect.signature(ours.__init__)) == str(
        inspect.signature(source.__init__)
    )
    assert ours.__doc__ == source.__doc__


def run(lib, name):
    mod = importlib.import_module(lib + ".polys.domains.groundtypes")
    cls = getattr(mod, name)

    class NeverConvert:
        def __int__(self):
            raise AssertionError("must not coerce")

        __index__ = __int__

    obj = cls(NeverConvert())
    value = []
    results = [cls.__init__(None, NeverConvert()) is None]
    obj.value = value
    obj.__init__({"anything": 1})
    results += [obj.value is value, copy.copy(obj).value is value]
    deep = copy.deepcopy(obj)
    results += [deep.value == value, deep.value is not value]
    for protocol in range(6):
        other = pickle.loads(pickle.dumps(obj, protocol))
        results += [
            type(other) is cls,
            other.value == value,
            other.value is not value,
        ]
    for args, kwargs in [((), {}), ((1, 2), {}), ((), {"wrong": 1})]:
        try:
            cls(*args, **kwargs)
        except TypeError as exc:
            results.append((type(exc).__name__, str(exc)))
    return results


@pytest.mark.parametrize("name", ["_GMPYInteger", "_GMPYRational"])
def test_live_sympy(name):
    assert run("sympy_bela", name) == run("sympy", name)
