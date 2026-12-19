"""bela's sympy.functions.combinatorial.numbers against SymPy's."""

import random
import sys
import warnings

import pytest
import sympy
import sympy.functions.combinatorial.numbers as sympy_numbers
import sympy_bela.sympy as sympy_bela
import sympy_bela.sympy.functions.combinatorial.numbers as bela_numbers
from module_namespace import public

_rng = random.Random(8)

CASES = [
    "fibonacci(n, x)",
    "fibonacci(7, x)",
    "fibonacci(5, (x+y)**2)",
    "fibonacci(-8)",
    "fibonacci(oo)",
    "fibonacci(-oo)",
    "fibonacci(Rational(5, 2))",
    "fibonacci(0, x)",
    "lucas(-7)",
    "lucas(30)",
    "lucas(n)",
    "tribonacci(6, x + 1)",
    "tribonacci(-2)",
    "tribonacci(40)",
    "bernoulli(12)",
    "bernoulli(600)",
    "bernoulli(7, x)",
    "bernoulli(4, Rational(1, 3))",
    "bernoulli(-1, 0)",
    "bernoulli(Rational(1, 2), -2)",
    "bernoulli(n, 1)",
    "bernoulli(2*k + 1)",
    "bernoulli(2.0)",
    "bernoulli(3.0, x)",
    "bernoulli(1.2)",
    "bernoulli(1.2, 0.8)",
    "bernoulli(1.2, -0.8)",
    "bernoulli(3.0, 1j)",
    "bernoulli(-3, x).rewrite(zeta)",
    "bell(9)",
    "bell(4, x)",
    "bell(5, 2, (x, y, z, 1))",
    "bell(Rational(1, 2))",
    "euler(10)",
    "euler(11)",
    "euler(-1, x)",
    "euler(5, x)",
    "euler(2, 1.5)",
    "euler(2, 1.5 + I)",
    "euler(3, 0.5)",
    "euler(2.3)",
    "euler(1.2, 3.4)",
    "euler(n).rewrite(genocchi)",
    "euler(n, x).rewrite(genocchi)",
    "genocchi(10)",
    "genocchi(5, x)",
    "genocchi(2*k + 1)",
    "genocchi(n, 1)",
    "genocchi(Rational(5, 4))",
    "genocchi(-2)",
    "genocchi(n, x).rewrite(bernoulli)",
    "andre(12)",
    "andre(7)",
    "andre(-4)",
    "andre(Rational(1, 2)).evalf()",
    "partition(30)",
    "partition(-3)",
    "partition(x)",
    "Mod(partition(7*k + 5), 7)",
    "Mod(partition(5*k + 3), 5)",
    "motzkin(9)",
    "motzkin(x)",
    "motzkin(-1)",
    "harmonic(x + 3).expand(func=True)",
    "harmonic(x - 2).expand(func=True)",
    "harmonic(1.5)",
    "harmonic(1.5, 2)",
    "harmonic(I, I).evalf()",
    # summed over a common denominator
    "harmonic(200)",
    "harmonic(97, 2)",
    "harmonic(60, 3)",
    "harmonic(50, -2)",
    "harmonic(0)",
    "harmonic(1, 5)",
    "fibonacci(n).rewrite(GoldenRatio)",
    "fibonacci(n).rewrite('tractable')",
    "lucas(n).rewrite(sqrt)",
    "fibonacci(2.5)",
    "fibonacci(n).limit(n, oo)",
    "genocchi(4*k + 2).is_negative",
    "andre(k).is_positive",
    "partition(k).is_positive",
    "kronecker_symbol(-5, 12)",
    "kronecker_symbol(3, -10)",
    "carmichael(x)",
]


def _ns(mod, numbers):
    ns = public(mod)
    ns.update(public(numbers))
    sym = mod.Symbol
    ns.update(x=sym("x"), y=sym("y"), z=sym("z"), n=sym("n"))
    ns["k"] = sym("k", integer=True, nonnegative=True)
    return ns


_SYMPY_NS = _ns(sympy, sympy_numbers)
_BELA_NS = _ns(sympy_bela, bela_numbers)


def run(ns, src):
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        try:
            r = eval(src, ns)
        except Exception as e:  # noqa: BLE001 - compare the error
            return ("error", type(e).__name__)
        srepr = ns["srepr"]
        if isinstance(r, ns["Basic"]):
            return srepr(r)
    return (type(r).__name__, repr(r))


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run(_BELA_NS, src) == run(_SYMPY_NS, src)


_COUNT_CASES = [f"nT({i}, {j})" for i in range(9) for j in range(-1, i + 2)]
_COUNT_CASES += [
    f"stirling({i}, {j}, kind={kd})"
    for i in range(9)
    for j in range(i + 2)
    for kd in (1, 2)
]
_COUNT_CASES += [f"stirling(8, {j}, signed=True)" for j in range(9)]
_COUNT_CASES += [f"stirling(9, {j}, d=2)" for j in range(2, 9)]
for _ in range(30):
    s = "".join(_rng.choice("aabbcde") for _ in range(_rng.randint(1, 8)))
    k = _rng.randint(0, 8)
    _COUNT_CASES += [
        f"nP('{s}', {k})",
        f"nC('{s}', {k})",
        f"nT('{s}', {k})",
        f"nD('{s}')",
    ]
    _COUNT_CASES += [f"nT('{s}')", f"nC('{s}')", f"nP('{s}')"]
_COUNT_CASES += [
    "nD(m=[2, 2, 3, 1])",
    "nD({1: 3, 2: 3})",
    "nD(n=7)",
    "nC(5, 2, replacement=True)",
]
_COUNT_CASES += ["motzkin.find_first_n_motzkins(12)", "motzkin.is_motzkin(323)"]
_COUNT_CASES += ["motzkin.find_motzkin_numbers_in_range(3, 3000)"]
_COUNT_CASES += [f"partition({_rng.randint(0, 500)})" for _ in range(5)]
_COUNT_CASES += [f"bell({_rng.randint(0, 60)})" for _ in range(5)]
_COUNT_CASES += [f"euler({2 * _rng.randint(0, 60)})" for _ in range(5)]
_COUNT_CASES += [
    f"udivisor_sigma({_rng.randint(1, 10**6)}, {_rng.randint(0, 3)})" for _ in range(5)
]
_COUNT_CASES += [
    f"kronecker_symbol({_rng.randint(-100, 100)}, {_rng.randint(-100, 100)})"
    for _ in range(20)
]


@pytest.mark.parametrize("src", _COUNT_CASES)
def test_counting_same_as_sympy(src):
    assert run(_BELA_NS, src) == run(_SYMPY_NS, src)


def test_huge_harmonic_value():
    """harmonic(10**4) (seconds before) matches SymPy's exact value."""
    limit = sys.get_int_max_str_digits()
    sys.set_int_max_str_digits(0)
    try:
        h = [M.harmonic(10**4) for M in (sympy_bela, sympy)]
        assert (h[0].p, h[0].q) == (h[1].p, h[1].q)
    finally:
        sys.set_int_max_str_digits(limit)
