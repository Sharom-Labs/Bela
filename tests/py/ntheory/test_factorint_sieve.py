"""`factorint` on cofactors that only the quadratic sieve reaches."""

import signal
import subprocess
import sys

import pytest

import sympy_bela.sympy as bela

# Products of two primes of equal size, too large for trial division,
# Pollard's methods and a short elliptic-curve search.
BALANCED = [
    (100000000019 * 100000000029, [100000000019, 100000000029]),
    (1000000000039 * 1000000000019, [1000000000019, 1000000000039]),
    (1000000000000031 * 100000000000007, [100000000000007, 1000000000000031]),
]


@pytest.mark.parametrize(("n", "primes"), BALANCED)
def test_balanced_semiprimes(n, primes):
    assert bela.factorint(n) == dict.fromkeys(primes, 1)


def test_twenty_digit_primes():
    p, q = 10000000000000000051, 10000000000000000079
    assert bela.factorint(p * q) == {p: 1, q: 1}


def test_repeated_and_three_prime_cofactors():
    p, q, r = 1000003, 100000000003, 1000000000039
    assert bela.factorint(p * q * r) == {p: 1, q: 1, r: 1}
    assert bela.factorint(q * q * r) == {q: 2, r: 1}
    assert bela.factorint(r**3) == {r: 3}


def test_options_still_hold_back_the_methods():
    n = 1000000000039 * 1000000000019
    # With every method off past trial division the cofactor stays whole.
    assert bela.factorint(n, use_rho=False, use_pm1=False, use_ecm=False, limit=1000) == {n: 1}


def test_visual_and_multiple_forms():
    n = 100000000019 * 100000000029
    assert bela.factorint(n, multiple=True) == [100000000019, 100000000029]
    assert str(bela.factorint(n, visual=True)) == "100000000019*100000000029"


def run_child(code, timeout=60):
    return subprocess.run(
        [sys.executable, "-c", code],
        capture_output=True,
        text=True,
        timeout=timeout,
        check=True,
    )


@pytest.mark.skipif(not hasattr(signal, "setitimer"), reason="POSIX interval timer required")
def test_a_long_factorization_answers_an_interrupt():
    code = """
import signal
import sympy_bela.sympy as bela

def stop(*args):
    raise KeyboardInterrupt('cancel factorint')

signal.signal(signal.SIGALRM, stop)
signal.setitimer(signal.ITIMER_REAL, 0.2)
try:
    bela.factorint(166750336056060281571296023683273531740793835197482959290797)
except KeyboardInterrupt as error:
    assert str(error) == 'cancel factorint'
    print('interrupted')
else:
    raise AssertionError('the factorization unexpectedly completed')
"""
    assert run_child(code).stdout.strip() == "interrupted"


@pytest.mark.skipif(not hasattr(signal, "setitimer"), reason="POSIX interval timer required")
def test_a_hundred_digit_input_stays_bounded_and_interruptible():
    # Two 50-digit primes: out of the sieve's range, so the curves run on.
    code = """
import resource
import signal
import sympy_bela.sympy as bela

def stop(*args):
    raise KeyboardInterrupt('cancel factorint')

p = 10000000000000000000000000000000000000000000000151
q = 10000000000000000000000000000000000000000000000213
signal.signal(signal.SIGALRM, stop)
signal.setitimer(signal.ITIMER_REAL, 2.0)
try:
    bela.factorint(p * q)
except KeyboardInterrupt:
    used = resource.getrusage(resource.RUSAGE_SELF).ru_maxrss
    print('interrupted', used)
else:
    raise AssertionError('a hundred-digit semiprime unexpectedly factored')
"""
    out = run_child(code).stdout.split()
    assert out[0] == "interrupted"
    # macOS reports bytes, Linux kilobytes: a gigabyte either way is far
    # more than the curves need.
    used = int(out[1])
    assert used < 1 << 30 or used < 1 << 20, used
