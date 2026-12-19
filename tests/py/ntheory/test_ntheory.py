"""bela's number theory functions against SymPy's."""

import warnings

import pytest
import sympy
import sympy.ntheory
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "isprime(7)",
    "isprime(1)",
    "isprime(-7)",
    "isprime(2**61-1)",
    "isprime(2**89-1)",
    "isprime(7.0)",
    "isprime(Rational(7,1))",
    "isprime(561)",
    "nextprime(10)",
    "nextprime(1)",
    "nextprime(2.5)",
    "nextprime(10, 3)",
    "nextprime(2**64)",
    "prevprime(10)",
    "prevprime(3)",
    "prevprime(Rational(21,2))",
    "prevprime(2)",
    "prime(1)",
    "prime(100)",
    "prime(10000)",
    "prime(0)",
    "list(primerange(10, 50))",
    "list(primerange(20))",
    "list(primerange(Rational(5,2), 13))",
    "factorint(360)",
    "factorint(-360)",
    "factorint(0)",
    "factorint(1)",
    "factorint(-1)",
    "factorint(2**64+1)",
    "factorint(12, multiple=True)",
    "factorint(-12, multiple=True)",
    "factorint(3**40)",
    "factorint(600851475143)",
    "factorint(2**128-1)",
    "primefactors(360)",
    "primefactors(-360)",
    "primefactors(1)",
    "divisors(36)",
    "divisors(-12)",
    "divisors(1)",
    "divisors(0)",
    "divisors(36, proper=True)",
    "proper_divisors(1)",
    "divisors(97)",
    "divisor_count(36)",
    "divisor_count(36, 2)",
    "divisor_count(36, 0)",
    "divisor_count(36, proper=True)",
    "proper_divisor_count(36)",
    "divisor_count(0)",
    "multiplicity(3, 81)",
    "multiplicity(2, 24)",
    "multiplicity(Rational(1,3), Rational(1,27))",
    "multiplicity(3, Rational(2,9))",
    "multiplicity(7, 0)",
    "multiplicity(1, 5)",
    "perfect_power(64)",
    "perfect_power(-64)",
    "perfect_power(17)",
    "perfect_power(16)",
    "perfect_power(-16)",
    "perfect_power(3**30)",
    "perfect_power(1)",
    "perfect_power(0)",
    "perfect_power(-1)",
    "perfect_power(-8)",
    "perfect_power(-4)",
    "n_order(3, 7)",
    "n_order(2, 9)",
    "n_order(2, 4)",
    "is_primitive_root(3, 7)",
    "is_primitive_root(2, 7)",
    "primitive_root(19)",
    "primitive_root(8)",
    "primitive_root(50)",
    "totient(12)",
    "totient(1)",
    "totient(Symbol('n'))",
    "totient(Symbol('p', prime=True))",
    "totient(Rational(1,2))",
    "totient(-3)",
    "reduced_totient(48)",
    "totient({})",
    "reduced_totient({})",
    "totient({5: 3})",
    "reduced_totient({5: 3})",
    "totient({2: 3, 3: 2})",
    "reduced_totient({2: 3, 3: 2})",
    "mobius(30)",
    "mobius(12)",
    "mobius(1)",
    "mobius(Symbol('n'))",
    "primenu(360)",
    "primeomega(360)",
    "primepi(100)",
    "primepi(10.5)",
    "primepi(oo)",
    "primepi(-5)",
    "primepi(Symbol('x'))",
    "primepi(1000000)",
    "divisor_sigma(12)",
    "divisor_sigma(12, 2)",
    "divisor_sigma(12, 0)",
    "divisor_sigma(Symbol('p', prime=True))",
    "legendre_symbol(3, 7)",
    "legendre_symbol(14, 7)",
    "jacobi_symbol(3, 9)",
    "jacobi_symbol(2, 15)",
    "jacobi_symbol(1001, 9907)",
]

_SYMPY_NS = public(sympy)
_SYMPY_NS.update(public(sympy.ntheory))
for _k in (
    "mobius",
    "totient",
    "primepi",
    "divisor_sigma",
    "legendre_symbol",
    "jacobi_symbol",
    "reduced_totient",
    "primenu",
    "primeomega",
):
    _SYMPY_NS[_k] = getattr(sympy, _k)
_BELA_NS = public(sympy_bela)


def run(ns, src):
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        try:
            r = eval(src, dict(ns))
        except Exception as e:  # noqa: BLE001 - compare the error
            return ("error", type(e).__name__, str(e))
    return (type(r).__name__, repr(r))


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run(_BELA_NS, src) == run(_SYMPY_NS, src)


def test_factorint_semiprime_factors():
    # SymPy orders the keys by discovery (its Pollard rho/p-1 seeds); the
    # factors themselves agree.
    n = 1000000007 * 998244353
    assert sorted(sympy_bela.factorint(n).items()) == sorted(sympy.factorint(n).items())
