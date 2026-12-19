"""`sympy.core.cache._cache` (the cache registry list) behaves as SymPy's."""

from importlib import import_module

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def _cache_class(m):
    return import_module(m.__name__ + ".core.cache")._cache


@pytest.mark.parametrize("m", [sympy, sympy_bela])
def test_list_storage_copy_and_all_pickle_protocols(m):
    import copy
    import pickle

    cls = _cache_class(m)
    child = []
    registry = cls([child, child])
    registry.note = child
    assert registry[0] is child is registry[1] is registry.note
    shallow = copy.copy(registry)
    assert type(shallow) is cls and shallow is not registry
    assert shallow[0] is child is shallow[1] is shallow.note
    for clone in [
        copy.deepcopy(registry),
        *(pickle.loads(pickle.dumps(registry, p)) for p in range(6)),
    ]:
        assert type(clone) is cls and clone is not registry
        assert clone[0] is clone[1] is clone.note
        assert clone[0] is not child
    registry.append(registry)
    deep = copy.deepcopy(registry)
    assert deep[-1] is deep


def test_constructor_and_error_parity():
    classes = [_cache_class(m) for m in (sympy, sympy_bela)]
    for args, kwargs in [((1,), {}), (([], []), {}), ((), {"unknown": 1})]:
        errors = []
        for cls in classes:
            with pytest.raises(TypeError) as exc:
                cls(*args, **kwargs)
            errors.append((type(exc.value).__name__, exc.value.args))
        assert errors[0] == errors[1]
    errors = []
    for cls in classes:
        with pytest.raises(AttributeError) as exc:
            cls([1]).print_cache()
        errors.append((type(exc.value).__name__, exc.value.args))
    assert errors[0] == errors[1]
