"""Correctness-only adoption of SymPy master PR #28189.

The explicit expressions are upstream's regressions, not live 1.14 oracles:
1.14 silently loses their logarithmic/arctangent contributions.
"""

import pytest
import sympy_bela.sympy as S
from sympy_bela.sympy.integrals.rationaltools import ratint


@pytest.mark.parametrize("case", ["quadratic_parameters", "shifted_repeated_quadratic"])
def test_parameter_roots_are_not_silently_discarded(case):
    x, w, a, b, c = S.symbols("x w a b c", real=True)
    if case == "quadratic_parameters":
        variable = x
        f = 1 / (a * x**2 + b * x + c)
        d = 4 * a * c - b**2
        r = S.sqrt(-1 / d)
        expected = -r * S.log(x + (-4 * a * c * r + b**2 * r + b) / (2 * a))
        expected += r * S.log(x + (4 * a * c * r - b**2 * r + b) / (2 * a))
    else:
        variable = w
        f = w**2 * (x - w) ** 3 / ((x - w) ** 2 + 1) ** 2
        expected = (
            -(w**2) / 2
            - w * x
            + 3 * x * S.atan(w - x)
            - (x**2 / 2 - 1) * S.log(w**2 - 2 * w * x + x**2 + 1)
            - (2 * w * x - x**2 - 1) / (2 * w**2 - 4 * w * x + 2 * x**2 + 2)
        )
    actual = ratint(f, variable)
    assert actual == expected  # Exact pinned-master form, PR #28189.
    residual = S.diff(actual, variable) - f
    assert (
        S.ratsimp(residual) if case == "quadratic_parameters" else S.cancel(residual)
    ) == 0


@pytest.mark.parametrize("value", [-3, -1, 1, 3])
def test_arg_residue_is_retained_for_integer_parameters(value):
    x = S.Symbol("x")
    k = S.Symbol("k", integer=True)
    expression = (x + 1 / x) * S.arg(k)
    primitive = S.integrate(expression, x)
    residual = S.diff(primitive.subs(k, value), x) - expression.subs(k, value)
    assert S.cancel(residual) == 0


def test_complete_symbolic_conjugate_pairs_keep_their_legacy_form(sympy_reference):
    import sympy

    def run(M):
        from importlib import import_module

        tools = import_module(M.__name__ + ".integrals.rationaltools")
        x, t = M.symbols("x t")
        a = M.Symbol("a", real=True)
        return M.srepr(
            tools.log_to_real(M.Poly(x + t, x), M.Poly(t**2 + a**2, t), x, t)
        )

    expected = sympy_reference.expected_value(
        ("complete_symbolic_conjugate_pairs_legacy_form",), lambda: run(sympy)
    )
    assert run(S) == expected
