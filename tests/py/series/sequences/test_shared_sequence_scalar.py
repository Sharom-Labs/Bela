"""Sequence table signatures and literal/container policies."""

import importlib
import inspect

import pytest

PATHS = [
    "sequence",
    "SeqBase.coeff",
    "SeqBase.find_linear_recurrence",
]


@pytest.mark.parametrize("path", PATHS)
def test_signature(path):
    fns = []
    for package in ("sympy_bela", "sympy"):
        obj = importlib.import_module(f"{package}.series.sequences")
        for part in path.split("."):
            obj = getattr(obj, part)
        fns.append(obj)

    def shape(f):
        return [
            (p.name, p.kind, str(p.default))
            for p in inspect.signature(f).parameters.values()
        ]

    assert shape(fns[0]) == shape(fns[1])


@pytest.mark.parametrize("package", ["sympy_bela", "sympy"])
def test_list_with_implicit_limits_is_not_tuple(package):
    sequence = importlib.import_module(f"{package}.series.sequences").sequence
    with pytest.raises(AttributeError, match="free_symbols"):
        sequence([1, 2])
    assert sequence((1, 2)).coeff(3) == 2
