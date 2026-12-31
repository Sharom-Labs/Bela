"""Exercise the shared pool through both Python entry points."""

import subprocess
import sys

import pytest

CONCURRENT = r"""
from concurrent.futures import ThreadPoolExecutor
from threading import Barrier

from sympy_bela import integrate_many, set_num_threads, solve_many
from sympy_bela.sympy import integrate, solve, srepr, symbols

x = symbols('x')
integrands = [(x + 1)**5 + x**7 + i*x for i in range(1, 13)]
equations = [(x-i)*(x+i+1)*(x-i-1)*(x+i+2) for i in range(1, 13)]
expected_i = list(map(srepr, [integrate(f, x) for f in integrands]))
expected_s = list(map(srepr, [solve(f, x) for f in equations]))
ready = Barrier(4)

def caller(i):
    operation, items, expected = (integrate_many, integrands, expected_i) if i % 2 else (
        solve_many, equations, expected_s)
    if i >= 2:
        items, expected = items[::-1], expected[::-1]
    with set_num_threads(2):
        ready.wait(timeout=10)
        for _ in range(4):
            assert list(map(srepr, operation(items, x))) == expected

with ThreadPoolExecutor(max_workers=4) as executor:
    list(executor.map(caller, range(4)))
"""

INTERRUPT_SOLVE = r"""
import os
import signal
from threading import Event, Thread

from sympy_bela import _parallel, set_num_threads, solve_many
from sympy_bela.sympy import solve, symbols

signal.signal(signal.SIGINT, signal.default_int_handler)
set_num_threads(2)
x = symbols('x')
request = (x-1)*(x+2)*(x-3)*(x+4)
items = [request + n*x for n in range(1, 10001)]
before = _parallel._par_regions_run()
stop = Event()

def interrupt():
    while not stop.wait(0.001):
        if _parallel._par_regions_run() > before:
            os.kill(os.getpid(), signal.SIGINT)
            return

sender = Thread(target=interrupt, daemon=True)
sender.start()
try:
    solve_many(items, x)
except KeyboardInterrupt:
    pass
else:
    raise AssertionError('expected KeyboardInterrupt inside a solve region')
finally:
    stop.set()
    sender.join(5)
expected = [solve(request, x), solve(request + x, x)]
before = _parallel._par_regions_run()
assert solve_many([request, request+x], x) == expected
assert _parallel._par_regions_run() > before
"""


@pytest.mark.parametrize(
    "code", [CONCURRENT, INTERRUPT_SOLVE], ids=["threads", "solve-interrupt"]
)
def test_independent_process(code):
    process = subprocess.run(
        [sys.executable, "-c", code],
        text=True,
        capture_output=True,
        timeout=45,
        check=False,
    )
    assert process.returncode == 0, process.stdout + process.stderr
