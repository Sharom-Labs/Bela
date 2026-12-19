"""Native permutation/block-based mechanics linearization."""

import sys as _sys
from collections.abc import Iterable  # noqa: F401 - live source global

from sympy_bela import _sympy_bela as _r
from sympy_bela.physics.mechanics.functions import msubs  # noqa: F401 - live source global
from sympy_bela.sympy import Matrix, zeros  # noqa: F401 - live source globals

__all__ = ["Linearizer"]

_init = _r._native_function("_slim_ph6_lin_init")


class Linearizer:
    def __init__(
        self,
        f_0,
        f_1,
        f_2,
        f_3,
        f_4,
        f_c,
        f_v,
        f_a,
        q,
        u,
        q_i=None,
        q_d=None,
        u_i=None,
        u_d=None,
        r=None,
        lams=None,
        linear_solver="LU",
    ):
        _init(
            self,
            (f_0, f_1, f_2, f_3, f_4, f_c, f_v, f_a, q, u, q_i, q_d, u_i, u_d, r, lams),
            linear_solver,
        )


_r._native_install(Linearizer, "Linearizer")


permutation_matrix = _r._native_function("permutation_matrix", _sys.modules[__name__])
