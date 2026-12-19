"""Safe relational zero proofs, without numerical parameter-domain guesses."""

import ast
import json
from pathlib import Path

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

ROWS = json.loads(
    (
        Path(__file__).resolve().parent
        / "data/relational_parameter_safety_originals.json"
    ).read_text()
)["rows"]


def namespace(module, row):
    ns = public(module)
    for name, assumptions in row["symbols"].items():
        ns[name] = module.Symbol(name, **assumptions)
    return ns


def outcome(module, row):
    try:
        expression = eval(row["source"], namespace(module, row))
        result = getattr(module, row["case"]["op"])(expression)
        return "ok", module.srepr(result)
    except Exception as error:  # noqa: BLE001 - retain the actual old failure
        return "error", type(error).__name__, str(error)


def add_order_only(source):
    class Order(ast.NodeTransformer):
        def visit_Call(self, node):
            node = self.generic_visit(node)
            if isinstance(node.func, ast.Name) and node.func.id == "Add":
                node.args.sort(
                    key=lambda value: ast.dump(value, include_attributes=False)
                )
            return node

    return ast.dump(Order().visit(ast.parse(source)), include_attributes=False)


@pytest.mark.parametrize("row", ROWS, ids=lambda row: str(row["tsv_line"]))
def test_unchanged_original_operation(row):
    # #30589's deterministic safety subset, not generalized polynomial evalf.
    if row["native"] != row["pin"]:
        assert row["tsv_line"] == 1933 and row["equivalence_certificate"]
        assert add_order_only(row["native"]) == add_order_only(row["pin"])
    assert outcome(sympy_bela, row) == ("ok", row["native"])


@pytest.mark.parametrize(
    "name,expected",
    [
        ("Ge", False),
        ("Lt", True),
        ("Ne", True),
        ("Gt", False),
        ("Le", True),
        ("Eq", False),
    ],
)
@pytest.mark.parametrize("degree", [1, 2, 3, 5])
def test_valid_associated_legendre_specializations(name, expected, degree):
    # P_n^1(1) = 0 for positive integer n. Degree zero is not a legal
    # evaluation point under the constructor's discrete-index contract.
    x = sympy_bela.Symbol("x")
    original = getattr(sympy_bela, name)(sympy_bela.assoc_legendre(x, 1, 1), 1)
    simplified = sympy_bela.simplify(original)
    assert simplified.subs(x, degree) == sympy_bela.sympify(expected)
    assert original.subs(x, degree) == simplified.subs(x, degree)


@pytest.mark.parametrize("degree,expected", [(0, True), (1, False), (2, True)])
def test_laguerre_shifted_parameter_specializations(degree, expected):
    # L_0(1)=1, L_1(1)=0, L_2(1)=-1/2. Sampling x=0 instead would
    # request the unsupported noninteger degree pi, not test constancy.
    x = sympy_bela.Symbol("x")
    original = sympy_bela.Ne(sympy_bela.laguerre(x + sympy_bela.pi, 1), 0)
    result = sympy_bela.simplify(original)
    point = degree - sympy_bela.pi
    assert result.subs(x, point) == sympy_bela.sympify(expected)
    assert original.subs(x, point) == result.subs(x, point)


@pytest.mark.parametrize("degree,expected", [(1, False), (2, True)])
def test_lowergamma_meromorphic_parameter_specializations(degree, expected):
    # gamma(1,-1)=1-e < 1, whereas gamma(2,-1)=1. Its parameter
    # pole at zero cannot be used as a numerical identity test.
    x = sympy_bela.Symbol("x")
    original = sympy_bela.Le(1, sympy_bela.lowergamma(x, -1))
    result = sympy_bela.simplify(original)
    assert result.subs(x, degree) == sympy_bela.sympify(expected)
    assert original.subs(x, degree) == result.subs(x, degree)


@pytest.mark.parametrize(
    "source,invalid",
    [
        ("assoc_legendre(0,1,1)", True),
        ("assoc_legendre(0,1,2)", True),
        ("hermite(Rational(1,2),1)", False),
        ("laguerre(Rational(1,2),1)", True),
    ],
)
def test_original_parameter_validation_unchanged(source, invalid, sympy_reference):
    def run(module):
        try:
            return "ok", module.srepr(eval(source, public(module)))
        except Exception as error:  # noqa: BLE001 - compare validation unchanged
            return "error", type(error).__name__, str(error)

    expected = sympy_reference.expected_value(
        ("relational_parameter_invalid_original", source), lambda: run(sympy)
    )
    # Hermite's noninteger degree is an accepted held input in 1.14,
    # unlike Laguerre's. Do not invent a shared constructor restriction.
    assert (expected[0] == "error") == invalid
    assert run(sympy_bela) == expected
