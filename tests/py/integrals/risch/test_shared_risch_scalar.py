"""Stateless shared Risch helpers (integer_powers, update_sets, ...): signatures
and results, literal versus Basic items, vs SymPy."""

import importlib
import inspect

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize(
    "name",
    ["integer_powers", "gcdex_diophantine", "as_poly_1t", "get_case", "update_sets"],
)
def test_signature(name):
    def signature(package):
        fn = getattr(importlib.import_module(package + ".integrals.risch"), name)
        return [
            (p.name, p.kind, p.default)
            for p in inspect.signature(fn).parameters.values()
        ]

    assert signature("sympy_bela") == signature("sympy")


@pytest.mark.parametrize(
    "source", ["[1, 2]", "[1, S(2)]", "[1, S(1), 1]", "[1.0, 2.0]", "[0, 2]"]
)
def test_numeric_provenance(source):
    def run(lib):
        def show(v):
            if isinstance(v, lib.Basic):
                return ("Basic", lib.srepr(v))
            if isinstance(v, (list, tuple)):
                return [show(x) for x in v]
            return (type(v).__name__, repr(v))

        fn = importlib.import_module(lib.__name__ + ".integrals.risch").integer_powers
        try:
            return show(fn(eval(source, {"S": lib.S})))
        except Exception as error:  # noqa: BLE001 - compare reference exceptions
            return (type(error).__name__, str(error))

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize(
    "seq,atoms",
    [
        ([], set()),
        ([0, 1], {0, 1, 2, 3}),
        ([100], {0, 1, 2, 3}),
        ([1, 1, 2], {1, 2, 4, 8}),
        ([-1, -2, 32], {-1, -2, 32, 64, 0}),
        (list(range(0, 50, 3)), set(range(50))),
        (["b", "a"], {"a", "b", "c", "d"}),
    ],
)
@pytest.mark.parametrize("kind", ["none", "true", "false", "odd", "invalid"])
def test_update_sets(seq, atoms, kind):
    def run(lib):
        def predicate(value):
            if kind == "true":
                return True
            if kind == "false":
                return False
            return bool(value)

        func = None if kind == "none" else 1 if kind == "invalid" else predicate
        fn = importlib.import_module(lib + ".integrals.risch").update_sets
        try:
            return fn(seq, atoms, func)
        except Exception as error:  # noqa: BLE001 - compare reference exceptions
            return type(error).__name__, str(error)

    assert run("sympy_bela") == run("sympy")
