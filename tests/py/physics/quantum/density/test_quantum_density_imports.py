"""``fidelity`` works in a fresh process that imported only the density
module (found by examples/jupyter/fidelity.ipynb): like SymPy's, the module
imports ``Tr``, which registers the trace class fidelity builds."""

import subprocess
import sys

PROGRAM = """
from {m} import S
from {m}.physics.quantum import Dagger, represent
from {m}.physics.quantum.density import Tr, fidelity
from {m}.physics.quantum.spin import JzKet
up = JzKet(S(1)/2, S(1)/2)
down = JzKet(S(1)/2, -S(1)/2)
up_dm = represent(up * Dagger(up))
print(fidelity(up_dm, up_dm), fidelity(up_dm, represent(down * Dagger(down))), Tr)
"""


def run(module):
    return subprocess.run(
        [sys.executable, "-c", PROGRAM.format(m=module)],
        capture_output=True,
        text=True,
        check=True,
    ).stdout


def test_fidelity_in_fresh_process_matches_sympy():
    assert run("sympy_bela.sympy") == run("sympy")
