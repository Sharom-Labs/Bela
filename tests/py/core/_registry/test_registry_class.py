"""``sympy.core.core.Registry``: attributes are shared class state (also
through copies, pickles and subclasses); invalid names fail as in SymPy."""

import importlib

import pytest
import sympy  # noqa: F401


def public(lib, path):
    parts = path.split(".")
    for cut in range(len(parts) - 1, 0, -1):
        try:
            obj = importlib.import_module(".".join([lib, *parts[1:cut]]))
        except ImportError:
            continue
        for p in parts[cut:]:
            obj = getattr(obj, p)
        return obj
    raise LookupError(path)


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_shared_class_state_and_subclass_namespace(lib):
    import copy
    import pickle

    cls = public(lib, "sympy.core.core.Registry")
    a, b = cls(), cls()
    child = []
    try:
        a.r9_shared = child
        assert b.r9_shared is cls.r9_shared is child
        for clone in [
            copy.copy(a),
            copy.deepcopy(a),
            *(pickle.loads(pickle.dumps(a, p)) for p in range(6)),
        ]:
            assert type(clone) is cls and clone is not a
            assert clone.r9_shared is child

        class Sub(cls):
            __slots__ = ()

        sub = Sub()
        sub.r9_shared = [1]
        assert sub.r9_shared is Sub.r9_shared and cls.r9_shared is child
        del sub.r9_shared
        assert sub.r9_shared is child
        del a.r9_shared
        assert not hasattr(b, "r9_shared")
    finally:
        if "r9_shared" in vars(cls):
            del cls.r9_shared


@pytest.mark.parametrize("name", [None, 1, [], False])
def test_invalid_names_against_source(name):
    outcomes = []
    for lib in ["sympy", "sympy_bela"]:
        cls = public(lib, "sympy.core.core.Registry")
        for method, args in [(cls.__setattr__, (name, [])), (cls.__delattr__, (name,))]:
            with pytest.raises(TypeError) as error:
                method(cls(), *args)
            outcomes.append(str(error.value))
    assert outcomes[:2] == outcomes[2:]
