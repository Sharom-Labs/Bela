"""#28842: dontcare must reach minimization even for existing literals/forms."""

from itertools import product

import pytest
import sympy_bela.sympy as s


def test_complete_original_dontcare_issue_28369():
    a, b = s.symbols("A B")
    assert s.simplify_logic(a, dontcare=~a) is s.S.true
    assert s.simplify_logic(a | b, dontcare=a, form="dnf") == b


@pytest.mark.parametrize("form", [None, "cnf", "dnf"])
@pytest.mark.parametrize("deep", [False, True])
def test_dontcare_families_preserve_every_care_assignment(form, deep):
    a, b, c = s.symbols("A B C")
    families = [
        (a, ~a),
        (a, a),
        (~a, a),
        (~a, ~a),
        (a | b, a),
        (a & b, ~a),
        (a ^ b, a),
        ((a & b) | (~a & c), b & c),
        (a | b, s.false),
        (a | b, s.true),
    ]
    for expression, dontcare in families:
        actual = s.simplify_logic(expression, form=form, deep=deep, dontcare=dontcare)
        for bits in product([s.false, s.true], repeat=3):
            assignment = dict(zip([a, b, c], bits, strict=True))
            if dontcare.subs(assignment) is not s.true:
                assert actual.subs(assignment) == expression.subs(assignment)
    assert s.simplify_logic(a, form=form, deep=deep, dontcare=~a) is s.true
    assert s.simplify_logic(a | b, form=form, deep=deep, dontcare=a) == b


def test_none_fast_paths_and_variable_budget_are_preserved():
    a, b = s.symbols("A B")
    assert s.simplify_logic(a) == a
    assert s.simplify_logic(a | b, form="dnf") == a | b
    assert s.simplify_logic(a | b, dontcare=s.false) == a | b
    variables = s.symbols("v:9")
    expression = s.Or(*variables)
    assert s.simplify_logic(expression, dontcare=variables[0]) == expression
