"""SymPy's ``sympy.solvers.diophantine`` package (the algorithms are in
Rust, ``bela_solvers::diophantine``)."""

from sympy_bela.solvers.diophantine.diophantine import (
    classify_diop,
    diop_solve,
    diophantine,
)

__all__ = ["classify_diop", "diop_solve", "diophantine"]
