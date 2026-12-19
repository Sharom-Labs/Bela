"""CNF conversion compares actual clauses rather than unordered display text."""

import importlib
import inspect

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from compat_imports import import_compat


@pytest.mark.parametrize("name", ["to_CNF", "CNF_to_cnf"])
def test_signature_and_documentation(name):
    actual = getattr(importlib.import_module("sympy_bela.sympy.assumptions.cnf").CNF, name)
    expected = getattr(importlib.import_module("sympy.assumptions.cnf").CNF, name)
    assert str(inspect.signature(actual)) == str(inspect.signature(expected))
    assert inspect.cleandoc(actual.__doc__ or "") == inspect.cleandoc(
        expected.__doc__ or ""
    )


@pytest.mark.parametrize(
    "expression",
    ["a", "a & b", "a | b", "~a", "(a & b) | c", "a ^ b", "Equivalent(a,b,c)"],
)
def test_complete_clause_state(expression):
    results = []
    for lib in [sympy, sympy_bela]:
        module = importlib.import_module(f"{lib.__name__}.assumptions.cnf")
        value = module.CNF.to_CNF(lib.sympify(expression))
        results.append(
            frozenset(
                frozenset(
                    (str(literal.lit), bool(literal.is_Not)) for literal in clause
                )
                for clause in value.clauses
            )
        )
    assert results[0] == results[1]


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_iterator_exception_identity(lib):
    module = importlib.import_module(f"{lib.__name__}.assumptions.cnf")
    error = RuntimeError("clause iteration")

    class Clauses:
        def __iter__(self):
            raise error

    class Receiver:
        clauses = Clauses()

    with pytest.raises(RuntimeError) as caught:
        module.CNF.CNF_to_cnf(Receiver())
    assert caught.value is error


def modules(lib):
    return (
        import_compat(lib),
        importlib.import_module(f"{lib}.assumptions.satask"),
        importlib.import_module(f"{lib}.assumptions.cnf"),
    )


@pytest.mark.parametrize("expression", ["True", "False"])
def test_public_cnf_preserves_boolean_atoms(expression):
    results = []
    for name in ["sympy", "sympy_bela"]:
        lib, _, cnf = modules(name)
        prop = cnf.CNF.to_CNF(lib.sympify(expression))
        assert len(prop.clauses) == 1
        literals = list(next(iter(prop.clauses)))
        assert len(literals) == 1
        encoded = cnf.EncodedCNF()
        encoded.add_from_cnf(prop)
        results.append((str(literals[0].lit), literals[0].is_Not, encoded.data))
    assert results[0] == results[1]
