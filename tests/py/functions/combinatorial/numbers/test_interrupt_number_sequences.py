"""Ctrl-C stops the number sequences, and an index whose value no memory holds
is an error."""

import signal

import pytest
from pristine_python import run_bela
from sympy_bela.sympy import (
    andre,
    bell,
    euler,
    fibonacci,
    partition,
    symbols,
    tribonacci,
)

# A timer gives the signal: a thread of Python can't run during the loop.
CODE = """
import signal
from sympy_bela.sympy import andre, euler, fibonacci, partition, symbols, tribonacci
x = symbols("x")
signal.signal(signal.SIGALRM, signal.default_int_handler)
signal.setitimer(signal.ITIMER_REAL, 0.2)
try:
    CALL
except KeyboardInterrupt:
    print("interrupted")
# The next value is not affected.
assert tribonacci(10) == 149
print("fine")
"""


@pytest.mark.skipif(not hasattr(signal, "setitimer"), reason="needs a timer signal")
@pytest.mark.parametrize(
    "call",
    [
        "tribonacci(2**40)",
        "partition(2**62)",
        "euler(2**31)",
        "andre(2**31)",
        "fibonacci(2**30, x)",
        "tribonacci(2**30, x)",
    ],
)
def test_interrupt_ends_a_sequence(call):
    result = run_bela(CODE.replace("CALL", call), cpu=30)
    assert result.stdout.split() == ["interrupted", "fine"], result.stderr


@pytest.mark.parametrize("call", [lambda: fibonacci(2**62), lambda: bell(2**62)])
def test_value_that_no_memory_holds(call):
    with pytest.raises(MemoryError):
        call()


def test_values():
    x = symbols("x")
    # By the recurrences and the tables of the sequences.
    assert [tribonacci(n) for n in range(8)] == [0, 1, 1, 2, 4, 7, 13, 24]
    assert [andre(n) for n in (0, 2, 4, 6)] == [1, 1, 5, 61]
    assert [euler(n) for n in (2, 3, 4, 6)] == [-1, 0, 5, -61]
    assert [partition(n) for n in (5, 10)] == [7, 42]
    assert fibonacci(4, x) == x**3 + 2 * x
    assert tribonacci(3, x) == x**4 + x
