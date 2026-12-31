"""Ctrl-C ends a long call within about a second, wherever the call is."""

import pytest
from pristine_python import run_bela

CODE = """
import signal, time
from sympy_bela.sympy import *
from sympy_bela.sympy.simplify.fu import fu
x, y, z, a, b, c = symbols("x y z a b c")
trig = (
    (-3*sin(y) - 3*tan(x)**3)*tan(x/2)*csc(x)**3*csc(y - z)**2*sec(x + y)/cos(3*z)**2
    * (-3*sin(3*z)**3/cot(2*x)**2 + 3*tan(y - z) + sec(3*z)**2 - 3*tan(x/2)/(sin(z)**2*cot(x + y)))
)
waves = sum(sin(k*x)**3*cos(k*y + x)**4*tan(k*z)**2 for k in range(1, 9))
p = expand((x + 2*y + 3*z + a + b + 1)**8)
q = expand((x - 2*y + z - a + 3*b + 5)**7)
matrix = Matrix(9, 9, lambda i, j: (i*j + 2)*x**(i % 4) + (i + 3*j)*y + sin(z*(i + j)))
stopped = None
def stop(*_):
    global stopped
    stopped = time.process_time()
    raise KeyboardInterrupt
signal.signal(signal.SIGPROF, stop)
signal.setitimer(signal.ITIMER_PROF, 0.2)
try:
    CALL
    print("finished")
except KeyboardInterrupt:
    # The process's own time: the machine may be busy.
    seconds = time.process_time() - stopped
    print("in time" if seconds < 1 else f"after {seconds} s")
assert expand((x + 1)**2) == x**2 + 2*x + 1
"""


@pytest.mark.parametrize(
    "call",
    [
        "fu(trig)",
        "trigsimp(waves)",
        "simplify(waves)",
        "matrix.det()",
        "matrix.inv()",
        "resultant(p, q, x)",
        "expand((x + y + z + a + b + c + 1)**30)",
    ],
)
def test_a_long_call_stops(call):
    result = run_bela(CODE.replace("CALL", call), cpu=None, timeout=60)
    assert result.stdout.strip() == "in time", result.stderr
