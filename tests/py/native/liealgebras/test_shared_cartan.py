"""Cartan ranks/series are engine-owned, with source-compatible Atom identity."""

import copy
import importlib
import pickle

import pytest


@pytest.mark.parametrize("library", ["sympy", "sympy_bela.sympy"])
@pytest.mark.parametrize(
    "operation", [copy.copy, copy.deepcopy, lambda x: pickle.loads(pickle.dumps(x))]
)
def test_copy_pickle_errors_match_source(library, operation):
    cls = importlib.import_module(f"{library}.liealgebras.type_a").TypeA
    with pytest.raises(
        TypeError,
        match=r"TypeA.__new__\(\) missing 1 required positional argument: 'n'",
    ):
        operation(cls(3))


def test_field_override_obeys_source_descriptor():
    for library in ("sympy", "sympy_bela.sympy"):
        TypeA = importlib.import_module(f"{library}.liealgebras.type_a").TypeA
        Basic = importlib.import_module(library).Basic

        class Child(TypeA):
            @property
            def n(self):
                return 7

        with pytest.raises(AttributeError, match="has no setter"):
            Child(3)
        value = Basic.__new__(Child)
        assert value.rank() == 7
