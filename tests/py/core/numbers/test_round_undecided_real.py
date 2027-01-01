"""``round`` and ``int`` of a number that is real, but not known to be: its
real part can be the same number again. The process crashed."""

import subprocess
import sys

SCRIPT = """
import sympy_bela.sympy as sympy_bela
I, exp, sqrt = sympy_bela.I, sympy_bela.exp, sympy_bela.sqrt
chord = sqrt(2 - exp(I) - exp(-I))  # 2*sin(1/2)
assert round(chord) == 1
assert round(chord, 3) == sympy_bela.Float("0.959", 3)
assert round(-5*chord) == -5
assert round(chord + 3*I) == 1 + 3*I
assert int(chord) == 0
assert int(5*chord) == 4
print("done")
"""


def test_round_of_a_number_with_undecided_realness():
    # In a process of its own, since the fault ended the process.
    run = subprocess.run(
        [sys.executable, "-c", SCRIPT], capture_output=True, text=True, timeout=60, check=False
    )
    assert (run.returncode, run.stdout) == (0, "done\n"), run.stderr
