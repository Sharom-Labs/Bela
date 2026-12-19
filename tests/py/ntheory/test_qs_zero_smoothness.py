"""Zero cannot have a finite smooth prime-exponent vector; never loop on it."""

import json
import subprocess
import sys


def test_zero_is_nonsmooth_for_every_factor_base_and_trial_stage_terminates():
    # Isolate the old infinite loop, with a hard timeout that kills the child.
    # The parent is idle while its single CPU slot is used by this child.
    code = """
import json
from sympy_bela.sympy.ntheory.qs import (
    FactorBaseElem, SievePolynomial, _check_smoothness, _trial_division_stage,
)
results = []
for primes in ([], [2], [2, 3, 5]):
    base = [FactorBaseElem(p, 1, 1) for p in primes]
    results.append(_check_smoothness(0, base))
# A valid polynomial can vanish when N is a square. An artificially permissive
# sieve must still terminate and must not call zero a smooth relation.
base = [FactorBaseElem(2, 1, 1), FactorBaseElem(3, 1, 1)]
relations, factors = _trial_division_stage(
    25, 1, base, [0, 0, 0], SievePolynomial(1, 5, 25), {}, ERROR_TERM=100,
)
assert all(v != 0 for _, v, _ in relations)
print(json.dumps(results))
"""
    try:
        result = subprocess.run(
            [sys.executable, "-c", code],
            capture_output=True,
            text=True,
            timeout=5,
            check=True,
        )
    except subprocess.TimeoutExpired as error:
        raise AssertionError(
            "quadratic sieve loops on a zero polynomial value"
        ) from error
    assert json.loads(result.stdout) == [[0, 0], [0, 0], [0, 0]]


def test_nonzero_smoothness_matches_independent_prime_valuation_certificate():
    from sympy_bela.sympy.ntheory.qs import FactorBaseElem, _check_smoothness

    for primes in ((), (2,), (2, 3, 5, 7)):
        base = [FactorBaseElem(p, 1, 1) for p in primes]
        for number in range(-256, 257):
            if not number:
                continue
            residual, parity, product = abs(number), int(number < 0), 1
            for bit, prime in enumerate(primes, 1):
                exponent = 0
                while residual % prime == 0:
                    residual //= prime
                    exponent += 1
                    product *= prime
                parity |= (exponent % 2) << bit
            assert product * residual == abs(number)
            assert _check_smoothness(number, base) == (parity, residual)
