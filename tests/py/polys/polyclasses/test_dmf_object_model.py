"""DMF's live object semantics, checked directly against SymPy."""

import copy
import importlib
import pickle

import pytest
from compat_imports import import_compat


def run(lib):
    root = import_compat(lib)
    mod = importlib.import_module(f"{lib}.polys.polyclasses")
    cls = mod.DMF
    zz, qq = root.ZZ, root.QQ
    f = cls(([1, 0], [1, 1]), zz)
    g = cls(([qq(1, 2)], [qq(1)]), qq)
    result = [repr(f), str(f.is_zero), str(f.is_one), str(bool(f))]
    for value in (f + f, f - f, f * f, f / f, f**-2, -f, f + 2, 2 + f, 2 - f, f + g):
        result.append(repr(value))
    for value in (
        f.numer(),
        f.denom(),
        f.cancel(),
        f.neg(),
        f.ground_new(2),
        cls.zero(0, zz),
        cls.one(0, zz),
    ):
        result.append(repr(value))
    _, _, per, first, second = f.frac_unify(g)
    result.append(repr(per(*first)))
    result.extend([repr(first), repr(second)])
    for protocol in range(6):
        restored = pickle.loads(pickle.dumps(f, protocol))
        result.extend([repr(restored), str(type(restored) is cls)])
    result.extend([repr(copy.copy(f)), repr(copy.deepcopy(f))])
    for operation in (
        lambda: cls(([1], []), zz),
        lambda: cls(([1], [[1]]), zz),
        lambda: f.pow(qq(1, 2)),
        lambda: 2 * f,
        lambda: 2 / f,
    ):
        try:
            operation()
        except Exception as exc:  # noqa: BLE001 - compare exact live exceptions
            result.append((type(exc).__name__, str(exc)))
        else:
            result.append("no error")
    return result


def test_live_sympy_behavior():
    assert run("sympy_bela") == run("sympy")


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_subclass_classmethods(lib):
    root = import_compat(lib)
    cls = importlib.import_module(f"{lib}.polys.polyclasses").DMF

    class Child(cls):
        pass

    f = Child.new(([1], [1]), root.ZZ, 0)
    assert type(f) is Child
    assert type(f.neg()) is Child
    g = cls(([root.QQ(1, 2)], [root.QQ(1)]), root.QQ)
    _, _, per, _, _ = f.frac_unify(g)
    assert type(per([root.QQ(2)], [root.QQ(1)])) is Child
