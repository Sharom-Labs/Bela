"""Coefficient domains must not apply outer-polynomial dense degree limits."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "source",
    [
        "c**N",
        "c**N*(x+1)",
        "c**N*x+1",
        "exp(N)",
        "exp_polar(N)",
        "uppergamma(1,N)",
    ],
)
@pytest.mark.parametrize("N", [12, 2**31 + 1, 2**63 + 1, 2**64 + 1])
@pytest.mark.parametrize("full", [False, True])
def test_independent_coefficient_powers(source, N, full):
    def run(module):
        ns = public(module)
        ns.update(
            x=module.Symbol("x"), c=module.Symbol("c", complex=True, finite=True), N=N
        )
        try:
            result = module.apart(eval(source, ns), ns["x"], full=full)
            return "ok", module.srepr(result)
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    assert run(sympy_bela) == run(sympy), (source, N, full)


def test_coefficient_scope_keeps_requested_degree_checks():
    # The oracle's dense Poly constructor would allocate billions of slots.
    # Verify the native safety boundary separately from the comparisons above.
    x, c = sympy_bela.symbols("x c")
    N = 2**31 + 1
    assert sympy_bela.apart(c**N, x) == c**N
    with pytest.raises(NotImplementedError, match="too large"):
        sympy_bela.Poly(x**N, x)
    assert sympy_bela.apart(c**N, x) == c**N
