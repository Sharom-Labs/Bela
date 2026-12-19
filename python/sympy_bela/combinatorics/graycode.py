"""Gray codes (``sympy.combinatorics.graycode``).

``GrayCode(n)`` is a ``Basic`` over ``n``; its current code, rank and the
generation of codes are in Rust (``bela_combinatorics::graycode``).
"""

import sys

import sympy_bela._sympy_bela as _r
from sympy_bela.core import Basic, Integer

__all__ = [
    "GrayCode",
    "bin_to_gray",
    "get_subset_from_bitstring",
    "gray_to_bin",
    "graycode_subsets",
    "random_bitstring",
]


class GrayCode(Basic):
    """The reflected Gray code on ``n`` bits, positioned at ``start`` or
    ``rank`` (default the all-zero code)."""

    __slots__ = ("_s",)

    def __new__(cls, n, *args, **kw_args):
        if n < 1 or int(n) != n:
            raise ValueError(
                f"Gray code dimension must be a positive integer, not {int(n)}"
            )
        n = Integer(n)
        obj = Basic.__new__(cls, n, *args)
        start = rank = None
        if "start" in kw_args:
            start = kw_args["start"]
            if len(start) > n:
                raise ValueError(
                    f"Gray code start has length {len(start)} but "
                    f"should not be greater than {n}"
                )
        elif "rank" in kw_args:
            if int(kw_args["rank"]) != kw_args["rank"]:
                raise ValueError(
                    "Gray code rank must be a positive integer, "
                    f"not {int(kw_args['rank'])}"
                )
            rank = int(kw_args["rank"]) % obj.selections
        obj._s = _r._GrayState(int(n), start, rank)
        return obj

    @classmethod
    def _at_rank(cls, n, rank):
        return cls(n, rank=rank)

    def _state(self):
        try:
            return self._s
        except AttributeError:
            self._s = _r._GrayState(int(self.n))
            return self._s

    @property
    def selections(self):
        return 2**self.n

    @property
    def n(self):
        return self.args[0]

    def generate_gray(self, **hints):
        return _r._GrayIter(self._state(), hints.get("start"), hints.get("rank"))

    def skip(self):
        self._state().skip()

    @property
    def rank(self):
        return self._state().rank()

    @property
    def current(self):
        return self._state().current


_r._native_install(GrayCode, "GrayCode")


gray_to_bin = _r._native_function("gray_to_bin", sys.modules[__name__])


bin_to_gray = _r._native_function("bin_to_gray", sys.modules[__name__])


get_subset_from_bitstring = _r._native_function(
    "get_subset_from_bitstring", sys.modules[__name__]
)


graycode_subsets = _r._native_function("graycode_subsets", sys.modules[__name__])

random_bitstring = _r._native_function("random_bitstring", sys.modules[__name__])
