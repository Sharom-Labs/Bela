"""RootSystem/WeylGroup own the same retained child records through C and Python."""

import copy
import importlib
import pickle
from types import SimpleNamespace

import pytest


def cls(library, family):
    module = "root_system" if family == "RootSystem" else "weyl_group"
    return getattr(importlib.import_module(f"{library}.liealgebras.{module}"), family)


@pytest.mark.parametrize("family", ["RootSystem", "WeylGroup"])
@pytest.mark.parametrize(
    "operation", [copy.copy, copy.deepcopy, lambda x: pickle.loads(pickle.dumps(x))]
)
def test_lie_parent_copy_pickle_source_contract(family, operation):
    def run(library):
        value = cls(library, family)("A3")
        try:
            result = operation(value)
        except Exception as error:  # noqa: BLE001 -- errors are Source outcomes
            return type(error).__name__, str(error)
        return (
            type(result).__name__,
            str(result.cartan_type),
            result.cartan_type.n,
            result is value,
        )

    assert run("sympy_bela") == run("sympy")


@pytest.mark.parametrize("method", ["cartan_matrix", "dynkin_diagram"])
def test_root_forwarder_keeps_actual_user_result(method):
    value = cls("sympy_bela", "RootSystem")("A3")
    marker = object()
    value.cartan_type = SimpleNamespace(**{method: lambda: marker})
    assert getattr(value, method)() is marker
