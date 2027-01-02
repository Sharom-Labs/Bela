"""The class of a process's probability space, in a fresh interpreter."""

import subprocess
import sys


def test_the_space_of_a_process_is_basic_without_another_import():
    source = (
        "from sympy_bela.sympy import Basic\n"
        "from sympy_bela.sympy.stats import DiscreteMarkovChain\n"
        "from sympy_bela.sympy.stats.rv import pspace\n"
        "assert isinstance(pspace(DiscreteMarkovChain('X')[0]), Basic)\n"
    )
    subprocess.run([sys.executable, "-c", source], check=True)
