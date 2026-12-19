"""ComplexInfinity identity methods: raw receivers, source errors and copies."""

import copy
import inspect
import pickle

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("method", ["floor", "ceiling"])
def test_shared_identity_method(method):
    fn = getattr(type(sympy_bela.zoo), method)
    assert inspect.signature(fn) == inspect.signature(getattr(type(sympy.zoo), method))
    for lib in [sympy, sympy_bela]:
        operation = getattr(type(lib.zoo), method)
        for receiver in [lib.zoo, None, False, 2, "x", [], {}, object()]:
            assert operation(receiver) is receiver
            assert operation(self=receiver) is receiver
        assert getattr(lib.zoo, method)() is lib.zoo


@pytest.mark.parametrize("method", ["floor", "ceiling"])
def test_binding_error_classes(method):
    for args, kwargs in [((), {}), ((None, 1), {}), ((None,), {"wrong": 1})]:
        errors = []
        for lib in [sympy, sympy_bela]:
            fn = getattr(type(lib.zoo), method)
            with pytest.raises(TypeError) as caught:
                fn(*args, **kwargs)
            errors.append(str(caught.value))
        assert errors[0] == errors[1]


def test_existing_singleton_copy_pickle_protocols():
    outcomes = []
    for lib in [sympy, sympy_bela]:
        assert copy.copy(lib.zoo) is lib.zoo
        assert copy.deepcopy(lib.zoo) is lib.zoo
        row = []
        for protocol in range(6):
            try:
                result = pickle.loads(pickle.dumps(lib.zoo, protocol))
            except NotImplementedError as error:
                row.append((type(error).__name__, str(error)))
            else:
                assert result is lib.zoo
                assert result.floor() is result
                assert result.ceiling() is result
                row.append("identity")
        outcomes.append(row)
    assert outcomes[0] == outcomes[1]
