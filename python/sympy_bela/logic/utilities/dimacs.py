"""``sympy.logic.utilities.dimacs``: reading the DIMACS CNF format.

www.cs.ubc.ca/~hoos/SATLIB/Benchmarks/SAT/satformat.ps
"""

from __future__ import annotations

import sys
from pathlib import Path

import sympy_bela._sympy_bela as _r

load = _r._native_function("load", sys.modules[__name__])


def load_file(location):
    """The CNF expression in the DIMACS file at ``location``."""
    return load(Path(location).read_text())
