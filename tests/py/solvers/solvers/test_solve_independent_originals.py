"""Explicit solver unknowns must not trigger unrelated parameter evaluation."""

import json
from itertools import product
from pathlib import Path

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

ROWS = json.loads(
    (Path(__file__).parent / "data" / "solve_independent_originals.json").read_text()
)["rows"]


def namespace(module, assumptions=None):
    ns = public(module)
    ns.update(zip("xqz", module.symbols("x q z")))
    for name, facts in (assumptions or {}).items():
        ns[name] = module.Symbol(name, **facts)
    return ns


def outcome(module, source, assumptions=None):
    try:
        return "ok", module.srepr(eval(source, namespace(module, assumptions)))
    except Exception as error:  # noqa: BLE001 - preserve actual old validation
        return "error", type(error).__name__


@pytest.mark.parametrize("row", ROWS, ids=lambda row: str(row["tsv_line"]))
def test_exact_original_unknown_is_x(row, sympy_reference):
    source = f"solve({row['source']}, x)"
    old = sympy_reference.expected_value(
        ("solve_independent_original", row["tsv_line"], source),
        lambda: outcome(sympy, source, row["symbols"]),
    )
    assert old == ("error", row["reference_error"])
    # This structural observation does not validate an undefined expression.
    # Keep the original numerical error where NaN poisoned the pin's proof.
    # For the accepted expressions, [] is solve's generic-parameter convention,
    # not a statement that the expression has no parameter zeros.
    ns = namespace(sympy_bela, row["symbols"])
    expression = eval(row["source"], ns)
    assert not expression.has(ns["x"])
    expected = (
        ("error", row["expected_error"]) if "expected_error" in row else ("ok", "[]")
    )
    assert outcome(sympy_bela, source, row["symbols"]) == expected


@pytest.mark.parametrize(
    "source",
    [
        "solve(q, x)",
        "solve(0, x)",
        "solve(1, x)",
        "solve(0, x, set=True)",
        "solve(1, x, set=True)",
        "solve(nan, x)",
        "solve(zoo, x)",
        "solve(oo, x)",
        "solve(q-q, x)",
        "solve(Eq(q, 0, evaluate=False), x)",
        "solve(q, x, dict=True)",
        "solve(q, x, set=True)",
        "solve(q, (x, z), set=True)",
        "solve(q, (x, z), dict=True)",
        "solve(q+1, q)",
        "solve(x**2-1, x)",
        "solve(Eq(x, True, evaluate=False), x)",
        "solve(x<q, x)",
        "solve(MatrixSymbol('A', q, q), x)",
        "solve(x, x, x)",
        "solve(q, x, quick=True)",
        "solve(q, x, particular=True)",
    ],
)
def test_scope_format_and_validation_controls(source, sympy_reference):
    expected = sympy_reference.expected_value(
        ("solve_independent_scope_controls", source), lambda: outcome(sympy, source)
    )
    assert outcome(sympy_bela, source) == expected


@pytest.mark.parametrize("source", ["solve([q, x-1], x)", "solve(Matrix([q, x-1]), x)"])
def test_an_equation_without_the_unknown_counts(source, sympy_reference):
    # SymPy leaves it out. For a general q, nothing solves the system.
    old = sympy_reference.expected_value(
        ("solve_independent_scope_controls", source), lambda: outcome(sympy, source)
    )
    assert old == ("ok", "{Symbol('x'): Integer(1)}")
    assert outcome(sympy_bela, source) == ("ok", "[]")


def test_independent_integer_solutions_have_canonical_dictionary_order():
    x2, x10, y = sympy_bela.symbols("x2 x10 y")
    solutions = sympy_bela.solve(
        [x2**2 - 4, x10**3 - x10, y**2 - 9], (y, x2, x10), dict=True
    )
    assert [tuple(row.items()) for row in solutions] == [
        ((x10, a), (x2, b), (y, c)) for a, b, c in product((-1, 0, 1), (-2, 2), (-3, 3))
    ]


def test_cartesian_integer_solutions_keep_the_requested_tuple_columns():
    canonical = sympy_bela.symbols("x1 x10 x2 x3 x4 x5 x6 x7")
    requested = canonical[3:] + canonical[:3]
    equations = [x**3 - x for x in requested]
    solutions = sympy_bela.solve(equations, requested)
    roots = tuple(map(sympy_bela.Integer, (-1, 0, 1)))
    assert solutions == [t[3:] + t[:3] for t in product(roots, repeat=len(canonical))]


def test_function_target_with_known_nonzero_coefficient():
    x = sympy_bela.Symbol("x")
    q = sympy_bela.Symbol("q", nonzero=True)
    function = sympy_bela.sin(x)
    assert sympy_bela.solve(q * function - 1, function) == [1 / q]
