"""Real and complex root isolation (``sympy.polys.rootisolation``): the
algorithms run in Rust (``sympy_bela._sympy_bela.polys.rootisolation``)."""

from sympy_bela._sympy_bela.polys.rootisolation import *

# The quadrant and axis labels of the complex root isolation.
Q1, Q2, Q3, Q4 = "Q1", "Q2", "Q3", "Q4"
A1, A2, A3, A4 = "A1", "A2", "A3", "A4"
OO = "OO"
