"""`CNF.all_and` and `CNF.all_or`: clauses, errors and receivers."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

METHODS = ["all_and", "all_or"]


def module(lib):
    return importlib.import_module(f"{lib.__name__}.assumptions.cnf")


@pytest.mark.parametrize("name", METHODS)
@pytest.mark.parametrize(
    "expressions",
    [
        ["a"],
        ["a", "b"],
        ["a | b", "~a | c", "d"],
        ["a & b", "c & d"],
        ["True", "a"],
        ["False", "a"],
        ["True", "False"],
        ["a", "a", "~a"],
    ],
)
def test_exact_clause_state_and_no_input_mutation(name, expressions):
    states = []
    for lib in [sympy, sympy_bela]:
        m = module(lib)
        cnf = m.CNF
        # Fold identical raw clauses, including Boolean literals. The existing
        # to_CNF converter simplifies Boolean constants differently, so do not
        # let that independent constructor policy alter these operands.
        inputs = [
            cnf({frozenset({m.Literal(lib.sympify(e))})})
            if e in {"True", "False"}
            else cnf.to_CNF(lib.sympify(e))
            for e in expressions
        ]
        before = [set(value.clauses) for value in inputs]
        result = getattr(cnf, name)(*inputs)
        assert all(value.clauses == old for value, old in zip(inputs, before))
        assert all(result is not value for value in inputs)
        assert all(result.clauses is not value.clauses for value in inputs)
        states.append(
            frozenset(
                frozenset((str(lit.lit), bool(lit.is_Not)) for lit in clause)
                for clause in result.clauses
            )
        )
        if len(inputs) == 1:
            assert all(
                any(clause is old for old in inputs[0].clauses)
                for clause in result.clauses
            )
    assert states[0] == states[1]


@pytest.mark.parametrize("name", METHODS)
@pytest.mark.parametrize(
    ("args", "kwargs"),
    [
        ((), {}),
        ((None,), {}),
        ((1,), {}),
        ((False,), {}),
        ((object(),), {}),
        (([1], None), {}),
        ((), {"cnfs": []}),
        ((), {"unexpected": 1}),
        ((), {"cls": object()}),
    ],
)
def test_exact_errors(name, args, kwargs):
    errors = []
    for lib in [sympy, sympy_bela]:
        with pytest.raises(Exception) as caught:
            getattr(module(lib).CNF, name)(*args, **kwargs)
        errors.append((type(caught.value).__name__, str(caught.value)))
    assert errors[0] == errors[1]


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
@pytest.mark.parametrize("name", METHODS)
def test_subclass_receiver_is_ignored_and_builtin_copy_works(lib, name):
    cnf = module(lib).CNF

    class Child(cnf):
        def __init__(self, *args, **kwargs):
            raise AssertionError("cls must not be constructed")

        @classmethod
        def _compose(cls, *args):
            raise AssertionError("not a composition shortcut")

    original = cnf.to_CNF(lib.Symbol("a"))
    result = getattr(Child, name)(original)
    assert type(result) is cnf
    assert result.clauses == original.clauses
    values = [object()]
    copied = getattr(Child, name)(values)
    assert copied is not values and copied[0] is values[0]
