"""The generic object model's first class, FactorCache, against live SymPy
(docs/design/general-capabilities.md, matrix A8, rows marked P)."""

import copy
import gc
import pickle
import weakref
from collections import OrderedDict

import pytest
import sympy.ntheory.factor_ as reference
import sympy_bela.sympy.ntheory.factor_ as ours

BOTH = pytest.mark.parametrize("m", [reference, ours], ids=["sympy", "sympy_bela"])


def observe(m, script):
    """Run `script(m)` and return what it observed, errors included."""
    try:
        return ("ok", script(m))
    except Exception as e:  # noqa: BLE001 - the exception is the observation
        return (type(e).__name__, str(e))


def same(script):
    assert observe(ours, script) == observe(reference, script)


def test_fill_evict_and_clear():
    def script(m):
        fc = m.FactorCache(maxsize=2)
        fc.add(15, [3, 5])
        fc[35] = 7
        r = [len(fc), list(fc), fc.get(15), list(fc)]
        fc.maxsize = 1
        r += [len(fc), list(fc), 35 in fc, 15 in fc, fc.get(35)]
        fc.cache_clear()
        return r + [len(fc), list(fc), 35 in fc]

    same(script)


def test_errors():
    for script in [
        lambda m: m.FactorCache().__setitem__(15, 4),
        lambda m: m.FactorCache()[91],
        lambda m: m.FactorCache().__delitem__(91),
        lambda m: setattr(m.FactorCache(), "maxsize", 0),
        lambda m: m.FactorCache().missing,
    ]:
        same(script)


def test_hooks_subclasses_and_dunder_shadows():
    def script(m):
        fc = m.FactorCache()
        calls = []
        fc.get_external = lambda n: calls.append(n) or [11]
        r = [fc.get(121), list(fc._cache.items()), calls]

        class Sub(m.FactorCache):
            def get_external(self, n):
                return [7, 3]

            def __setitem__(self, n, p):
                calls.append(("set", n, p))
                super().__setitem__(n, p)

        s = Sub()
        r += [s.get(21), list(s._cache.items())]
        # An instance dunder never redirects bracket assignment.
        fc.__setitem__ = lambda *a: calls.append("shadow")
        fc[33] = 11
        fc.__setitem__(1, 1)
        return r + [list(fc._cache.items()), calls]

    same(script)


def test_inputs_come_back_as_given():
    for m in (reference, ours):
        fc = m.FactorCache(maxsize=1.5)
        three, default, opaque = 3.0, object(), object()
        assert fc.get(three) is three
        assert fc.get(91, default) is default
        assert fc.maxsize == 1.5
        fc.extra = opaque
        assert fc.extra is opaque


def test_copies_and_every_pickle_protocol():
    def script(m):
        fc = m.FactorCache(maxsize=10)
        fc[15] = 5
        c, d = copy.copy(fc), copy.deepcopy(fc)
        r = [list(c), c.get(15), list(d), d.get(15), d.maxsize]
        for p in range(6):
            x = pickle.loads(pickle.dumps(fc, p))
            x[21] = 7  # the restored object works through its methods
            r.append((p, type(x).__name__, list(x), x.get(15), x.get(21), x.maxsize))
        return r

    same(script)


def test_layout_is_the_plain_class():
    def script(m):
        class Slotted(m.FactorCache):
            __slots__ = ("extra",)

        s = Slotted()
        s.extra = 1
        r = [s.extra, hasattr(m.FactorCache, "__slots__") and m.FactorCache.__slots__]
        try:
            r.append(pickle.loads(pickle.dumps(s, 0)).extra)
        except TypeError as e:
            r.append(("TypeError", str(e)))
        y = object.__new__(m.FactorCache)
        y.__dict__.update({"_cache": OrderedDict(), "_maxsize": None})
        y[15] = 5
        return r + [list(y._cache.items())]

    same(script)


def test_python_only_cycles_are_collected():
    enabled = gc.isenabled()
    gc.disable()
    try:
        fc = ours.FactorCache()
        fc.me = fc
        fc[15] = 5
        gone = []
        weakref.finalize(fc, gone.append, True)
        del fc
        # The new self-cycle remains in the youngest generation.
        gc.collect(0)
        assert gone == [True]
    finally:
        if enabled:
            gc.enable()


def test_factor_validation_uses_isprime_errors():
    # Code review §6: `isprime` raises for a non-integer factor.
    same(lambda m: m.FactorCache().__setitem__(15, 3.0))
    same(lambda m: m.FactorCache().__setitem__(15, True))


def test_inconsistent_comparisons_raise_not_panic():
    # Code review §10.
    class Odd:
        def __le__(self, other):
            return True

        def __gt__(self, other):
            return True

        def __lt__(self, other):
            return False

    same(lambda m: m.FactorCache().get(Odd()))
