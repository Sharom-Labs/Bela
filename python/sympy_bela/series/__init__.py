"""SymPy's ``sympy.series``: limits, series and orders, sequences,
Fourier series, residues and approximants, one module per SymPy
module."""

from sympy_bela.core.singleton import S
from sympy_bela.series.approximants import approximants
from sympy_bela.series.formal import fps
from sympy_bela.series.fourier import fourier_series
from sympy_bela.series.gruntz import gruntz
from sympy_bela.series.limits import Limit, limit
from sympy_bela.series.limitseq import difference_delta, limit_seq
from sympy_bela.series.order import O, Order
from sympy_bela.series.residues import residue
from sympy_bela.series.sequences import SeqAdd, SeqFormula, SeqMul, SeqPer, sequence
from sympy_bela.series.series import series

EmptySequence = S.EmptySequence

__all__ = [
    "EmptySequence",
    "Limit",
    "O",
    "Order",
    "SeqAdd",
    "SeqFormula",
    "SeqMul",
    "SeqPer",
    "approximants",
    "difference_delta",
    "fourier_series",
    "fps",
    "gruntz",
    "limit",
    "limit_seq",
    "residue",
    "sequence",
    "series",
]
