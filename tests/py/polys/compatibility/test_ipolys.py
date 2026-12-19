"""The IPolys compatibility class: plain state and PolyRing overrides."""

import copy
import importlib
import pickle

from compat_imports import import_compat


def test_plain_class_state_copy_pickle_and_subclasses():
    cls = importlib.import_module("sympy_bela.sympy.polys.compatibility").IPolys
    obj = cls()
    obj.payload = []
    shallow = copy.copy(obj)
    deep = copy.deepcopy(obj)
    assert shallow is not obj and shallow.payload is obj.payload
    assert deep is not obj and deep.payload is not obj.payload
    for protocol in range(6):
        restored = pickle.loads(pickle.dumps(obj, protocol))
        assert type(restored) is cls and vars(restored) == vars(obj)

    class Derived(cls):
        def ground_new(self, element):
            return element

    value = object()
    assert Derived().ground_new(value) is value
    assert cls.ground_new(Derived(), value) is None


def ring_overrides(lib):
    s = import_compat(lib)
    ring = importlib.import_module(f"{lib}.polys.rings").ring
    r, x = ring("x", s.ZZ)
    out = []
    for method, args in [
        (r.clone, ()),
        (r.drop, (x,)),
        (r.to_ground, ()),
        (r.ground_new, (3,)),
        (r.domain_new, (3,)),
        (r.from_dict, ({(1,): 3},)),
        (r.dup_gcd, (x**2 - 1, x - 1)),
    ]:
        try:
            out.append(str(method(*args)))
        except ValueError as exc:
            out.append((type(exc).__name__, str(exc)))
    return out


def test_installation_preserves_poly_ring_overrides():
    assert ring_overrides("sympy_bela") == ring_overrides("sympy")
