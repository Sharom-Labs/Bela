"""Algebraic fields of aliased ``AlgebraicNumber`` s: their elements as
expressions in the alias, against SymPy's."""

import pytest
from compat_imports import import_compat

CASES = [
    "k.integral_basis(fmt='sympy') == [1, Rational(1, 2) + alpha/2]",
    "k.to_sympy(k([1, 0])), k.to_sympy(k([Rational(1, 2), 3]))",
    "str(k), k == QQ.algebraic_field(sqrt(5))",
    "k.to_sympy(k([1, 0])**3)",
    "[str(b) for b in k.integral_basis()]",
    "K2.to_sympy(K2([2, 1, 0])) == 2*beta**2 + beta",
]


def run(name, src):
    M = import_compat(name)
    alpha = M.AlgebraicNumber(M.sqrt(5), alias="alpha")
    beta = M.AlgebraicNumber(M.cbrt(2), alias="beta")
    ns = {
        "QQ": M.QQ,
        "sqrt": M.sqrt,
        "Rational": M.Rational,
        "alpha": alpha,
        "beta": beta,
    }
    ns.update(k=M.QQ.algebraic_field(alpha), K2=M.QQ.algebraic_field(beta))
    try:
        return str(eval(src, ns))
    except Exception as e:  # noqa: BLE001 - compare the error type
        return ("error", type(e).__name__)


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run("sympy_bela", src) == run("sympy", src)
