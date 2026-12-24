"""dotprint writes the text of each node once."""

import signal
import sys

import pytest
from sympy_bela.sympy import Symbol, sin
from sympy_bela.sympy.printing.dot import dotprint

x = Symbol("x")


def deep(n):
    e = x
    for _ in range(n):
        e = sin(e) + 1
    return e


def test_same_text():
    from sympy import Symbol as SymPySymbol
    from sympy import sin as sympy_sin
    from sympy.printing.dot import dotprint as sympy_dotprint

    e = SymPySymbol("x")
    for _ in range(6):
        e = sympy_sin(e) + 1
    for options in ({}, {"maxdepth": 2}, {"repeat": False}):
        assert dotprint(deep(6), **options) == sympy_dotprint(e, **options)


@pytest.mark.skipif(sys.platform == "win32", reason="needs setitimer")
def test_interrupt():
    class Stop(Exception):
        pass

    def stop(*_):
        raise Stop

    e = deep(700)
    old = signal.signal(signal.SIGALRM, stop)
    signal.setitimer(signal.ITIMER_REAL, 0.05)
    try:
        with pytest.raises((Stop, RecursionError)):
            dotprint(e)
    finally:
        signal.setitimer(signal.ITIMER_REAL, 0)
        signal.signal(signal.SIGALRM, old)
