"""``Pow.taylor_term`` (exponential and binomial terms, previous terms, a lazy
``x`` and a nonintegral ``n``) against SymPy."""

import pytest
import sympy as sp
import sympy_bela.sympy as sr


def result(call):
    try:
        return ("ok", str(call()))
    except Exception as e:  # noqa: BLE001 -- compare exact reference errors
        return (type(e).__name__, str(e))


@pytest.mark.parametrize("exponential", [True, False])
@pytest.mark.parametrize("n", [-1, 0, 1, 3, 5])
@pytest.mark.parametrize("previous", [(), (None,), ("x**2/2",)])
def test_pow_taylor(exponential, n, previous):
    def run(lib):
        x = lib.Symbol("x")
        value = lib.Pow(lib.E, x, evaluate=False) if exponential else (1 + x) ** 3
        args = tuple(lib.sympify(p) if p is not None else None for p in previous)
        return result(lambda: lib.Pow.taylor_term(value, n, x, *args))

    assert run(sr) == run(sp)


@pytest.mark.parametrize("n", [-1, 0])
def test_lazy_x(n):
    def run(lib):
        x = lib.Symbol("x")
        value = lib.Pow(lib.E, x, evaluate=False)
        return result(lambda: lib.Pow.taylor_term(value, n, None))

    assert run(sr) == run(sp)


def test_nonintegral_taylor():
    def run(lib):
        x = lib.Symbol("x")
        value = lib.Pow(lib.E, x, evaluate=False)
        return result(lambda: lib.Pow.taylor_term(value, 1.5, x))

    assert run(sr) == run(sp)
