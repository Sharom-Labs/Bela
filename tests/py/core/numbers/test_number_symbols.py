"""Exact integer parts of known constants must not trigger approximate arithmetic."""

import copy
import importlib
import inspect
import pickle

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize(
    "name", ["pi", "E", "EulerGamma", "Catalan", "GoldenRatio", "TribonacciConstant"]
)
def test_int_constant(name):
    constant = getattr(sympy_bela, name)
    expected = int(getattr(sympy, name))
    result = int(constant)
    assert type(result) is int
    assert result == expected
    lower, upper = constant.approximation_interval(sympy_bela.Integer)
    assert result == lower and upper == lower + 1


@pytest.mark.parametrize(
    "name", ["pi", "E", "EulerGamma", "Catalan", "GoldenRatio", "TribonacciConstant"]
)
def test_int_expressions_still_truncate_toward_zero(name):
    for engine in (sympy, sympy_bela):
        constant = getattr(engine, name)
        assert int(-constant) == -int(constant)
        assert int(constant + 2) == int(constant) + 2


def cls(lib):
    return importlib.import_module(lib.__name__ + ".core.numbers").NumberSymbol


def test_number_symbol_approximation_signature_and_doc():
    assert inspect.signature(cls(sympy_bela).approximation) == inspect.signature(
        cls(sympy).approximation
    )
    assert inspect.cleandoc(cls(sympy_bela).approximation.__doc__) == inspect.cleandoc(
        cls(sympy).approximation.__doc__
    )


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_number_symbol_approximation_contract_and_copies(lib):
    for value in [lib.pi, lib.E, lib.GoldenRatio, lib.Catalan]:
        assert value.approximation(lib.Integer) is None
        for copier in [copy.copy, copy.deepcopy]:
            assert copier(value).approximation(lib.Rational) is None
        for protocol in range(6):
            if protocol < 2:
                with pytest.raises(
                    NotImplementedError,
                    match="Only pickle protocol 2 or higher is supported by SymPy",
                ):
                    pickle.dumps(value, protocol)
                continue
            assert (
                pickle.loads(pickle.dumps(value, protocol)).approximation(object())
                is None
            )


@pytest.mark.parametrize(
    "args, kwargs",
    [
        ([], {}),
        ([None], {}),
        ([None, None, None], {}),
        ([None], {"unknown": 1}),
        ([None, None], {"number_cls": 1}),
    ],
)
def test_number_symbol_approximation_binding_errors(args, kwargs):
    errors = []
    for lib in [sympy, sympy_bela]:
        with pytest.raises(TypeError) as caught:
            cls(lib).approximation(*args, **kwargs)
        errors.append(str(caught.value))
    assert errors[0] == errors[1]


def test_imaginary_base_exp():
    assert (
        tuple(map(str, sympy_bela.I.as_base_exp()))
        == tuple(map(str, sympy.I.as_base_exp()))
        == ("-1", "1/2")
    )


def test_approximation_interval_uses_subclass_protocol():
    class Meta(type(sympy_bela.Integer)):
        def __getattribute__(cls, name):
            if name == "__mro__":
                raise AssertionError("issubclass does not read this property")
            return super().__getattribute__(name)

    class IntegerSubclass(sympy_bela.Integer, metaclass=Meta):
        pass

    assert sympy_bela.pi.approximation_interval(IntegerSubclass) == (3, 4)
    assert sympy_bela.pi.approximation_interval(sympy_bela.Rational) == (
        sympy_bela.Rational(223, 71),
        sympy_bela.Rational(22, 7),
    )
    with pytest.raises(TypeError, match="issubclass"):
        sympy_bela.pi.approximation_interval(123)
