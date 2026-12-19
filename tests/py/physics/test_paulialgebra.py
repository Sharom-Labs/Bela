"""Pauli symbols: the product rule, powers and symbol behaviour match
SymPy."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def _p(m):
    return importlib.import_module(m.__name__ + ".physics.paulialgebra").Pauli


CASES = {
    "products": lambda m, P: [P(j) * P(k) for j in (1, 2, 3) for k in (1, 2, 3)],
    "labels": lambda m, P: [P(1, "tau") * P(2, "tau"), P(1) * P(2, "tau")],
    "powers": lambda m, P: [P(2) ** n for n in (0, 1, 2, 3, 4, 7, -1, -2)],
    "symbolic_power": lambda m, P: [P(1) ** m.Symbol("n"), P(3) ** m.Rational(1, 2)],
    "mul_flatten": lambda m, P: [
        P(1) * 2 * P(1),
        m.Symbol("x") * P(3) * P(3),
        (P(1) * m.Symbol("x")) ** 2,
        P(1) * P(2) * P(1),
        m.I * P(1) * P(2),
    ],
    "attributes": lambda m, P: [
        (P(3).i, P(3).label, P(2, "s").label, P(1).name),
        (P(1).is_commutative, P(1).is_hermitian, P(1) == P(1), P(1) == P(2)),
        P(1) == m.Symbol("sigma1", commutative=False, hermitian=True),
    ],
    "srepr": lambda m, P: [m.srepr(P(2)), str(P(3, "t")), m.latex(P(1))],
    "invalid": lambda m, P: P(4),
    "evaluate": lambda m, P: [
        _eval(m)(m.I * P(2) * P(3)),
        _eval(m)(m.Symbol("x") ** 2 * P(2) * P(1) + P(3) ** 3),
        _eval(m)(
            _tp(m)(m.I * P(1) * P(2) * P(1) * P(2), 1)
            + m.I * P(1) * P(2) * P(1, "tau") * P(1) * P(3)
        ),
    ],
}


def _eval(m):
    return importlib.import_module(
        m.__name__ + ".physics.paulialgebra"
    ).evaluate_pauli_product


def _tp(m):
    return importlib.import_module(m.__name__ + ".physics.quantum").TensorProduct


def _outcome(m, case):
    try:
        v = CASES[case](m, _p(m))
    except Exception as e:  # noqa: BLE001 - every error is compared
        return "ERR", type(e).__name__, str(e)
    return str(v), type(v).__name__


@pytest.mark.parametrize("case", sorted(CASES))
def test_pauli_matches_sympy(case):
    assert _outcome(sympy_bela, case) == _outcome(sympy, case)
