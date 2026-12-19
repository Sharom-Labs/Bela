"""SymPy's ``sympy.series.formal``: ``fps``, ``FormalPowerSeries`` and the
finite series of its products, compositions and inverses, with the
rational and hypergeometric algorithms behind them. Computed in Rust
(``bela_series::formal``)."""

import sys as _native_sys

import sympy_bela._sympy_bela as _native_r
import sympy_bela._sympy_bela as _r
import sympy_bela._sympy_bela.series as _s
from sympy_bela.core.function import Function
from sympy_bela.core.numbers import oo
from sympy_bela.core.sympify import sympify
from sympy_bela.series.series_class import SeriesBase

__all__ = [
    "Coeff",
    "FiniteFormalPowerSeries",
    "FormalPowerSeries",
    "FormalPowerSeriesCompose",
    "FormalPowerSeriesInverse",
    "FormalPowerSeriesProduct",
    "compute_fps",
    "exp_re",
    "fps",
    "hyper_algorithm",
    "hyper_re",
    "rational_algorithm",
    "rational_independent",
    "rsolve_hypergeometric",
    "simpleDE",
    "solve_de",
]


class Coeff(Function):
    """``Coeff(p, x, n)``: the coefficient of ``x**n`` in the polynomial
    ``p``, once ``n`` is an integer."""


_r._native_install(Coeff, "Coeff")


def _seq(formula, k, start):
    from sympy_bela.series.sequences import sequence

    return sequence(formula, (k, start, oo))


class FormalPowerSeries(SeriesBase):
    """A formal power series: ``FormalPowerSeries(f, x, x0, dir, (ak,
    xk, ind))``."""

    __slots__ = ()

    def __new__(cls, *args):
        return _s.seq_raw(cls.__name__, *args)

    @property
    def function(self):
        return self.args[0]

    @property
    def x(self):
        return self.args[1]

    @property
    def x0(self):
        return self.args[2]

    @property
    def dir(self):
        return self.args[3]

    @property
    def ak(self):
        return self.args[4][0]

    @property
    def xk(self):
        return self.args[4][1]

    @property
    def ind(self):
        return self.args[4][2]

    @property
    def interval(self):
        from sympy_bela.sets import Interval

        return Interval(0, oo)

    @property
    def length(self):
        return oo

    @property
    def ak_seq(self):
        return _seq(self.ak.formula, self.ak.variables[0], 1)

    @property
    def fact_seq(self):
        from sympy_bela.functions import factorial

        k = self.ak.variables[0]
        return _seq(factorial(k), k, 1)

    @property
    def bell_coeff_seq(self):
        return self.ak_seq * self.fact_seq

    @property
    def sign_seq(self):
        from sympy_bela.series.sequences import sequence

        return sequence((-1, 1), (self.ak.variables[0], 1, oo))

    @property
    def infinite(self):
        """The series as an infinite sum."""
        return _s.fps_infinite(self)

    def _get_pow_x(self, term):
        return _s.fps_pow_x(self, term)

    def term(self, pt):
        return _s.fps_term(self, pt, True)

    def _eval_term(self, pt):
        return _s.fps_term(self, pt, False)

    def __iter__(self):
        return _s.seq_iter(self)

    def __getitem__(self, index):
        return _s.fps_getitem(self, index)

    def __add__(self, other):
        return _s.fps_binop("add", self, sympify(other))

    def __radd__(self, other):
        return self.__add__(other)

    def __neg__(self):
        return _s.fps_neg(self)

    def __sub__(self, other):
        return self.__add__(-other)

    def __rsub__(self, other):
        return (-self).__add__(other)

    def __mul__(self, other):
        return _s.fps_binop("mul", self, sympify(other))

    def __rmul__(self, other):
        return self.__mul__(other)


class FiniteFormalPowerSeries(FormalPowerSeries):
    """The base class of the finite formal power series."""

    __slots__ = ()

    @property
    def ffps(self):
        return self.args[0]

    @property
    def gfps(self):
        return self.args[1]

    @property
    def f(self):
        return self.ffps.function

    @property
    def g(self):
        return self.gfps.function

    @property
    def function(self):
        return _s.fps_finite_function(self)

    @property
    def infinite(self):
        raise NotImplementedError(
            "No infinite version for an object of FiniteFormalPowerSeries class."
        )

    def _eval_terms(self, n):
        return _s.fps_finite_terms(self, n)

    def _eval_term(self, pt):
        raise NotImplementedError(
            "By the current logic, one can get terms"
            "upto a certain order, instead of getting term by term."
        )

    def _eval_derivative(self, x):
        raise NotImplementedError

    def integrate(self, x):
        raise NotImplementedError


class FormalPowerSeriesProduct(FiniteFormalPowerSeries):
    """The product of two formal power series, computed up to an order."""

    __slots__ = ()


class FormalPowerSeriesCompose(FiniteFormalPowerSeries):
    """The composition of two formal power series, computed up to an
    order."""

    __slots__ = ()


class FormalPowerSeriesInverse(FiniteFormalPowerSeries):
    """The inverse of a formal power series, computed up to an order."""

    __slots__ = ()

    @property
    def g(self):
        raise ValueError(
            "Only one function is considered while performing"
            "inverse of a formal power series."
        )

    @property
    def gfps(self):
        raise ValueError(
            "Only one function is considered while performing"
            "inverse of a formal power series."
        )


_r._register_more(
    {
        c.__name__: c
        for c in (
            FormalPowerSeries,
            FiniteFormalPowerSeries,
            FormalPowerSeriesProduct,
            FormalPowerSeriesCompose,
            FormalPowerSeriesInverse,
        )
    }
)

rational_algorithm = _native_r._native_function(
    "rational_algorithm", _native_sys.modules[__name__]
)
rational_independent = _native_r._native_function(
    "rational_independent", _native_sys.modules[__name__]
)
hyper_algorithm = _native_r._native_function(
    "hyper_algorithm", _native_sys.modules[__name__]
)
rsolve_hypergeometric = _native_r._native_function(
    "rsolve_hypergeometric", _native_sys.modules[__name__]
)

exp_re = _r._native_function("exp_re", _native_sys.modules[__name__])
hyper_re = _r._native_function("hyper_re", _native_sys.modules[__name__])
simpleDE = _r._native_function("simpleDE", _native_sys.modules[__name__])

fps = _r._native_function("fps", _native_sys.modules[__name__])
compute_fps = _r._native_function("compute_fps", _native_sys.modules[__name__])

_r._native_install(FormalPowerSeries, "FormalPowerSeries")
_r._native_install(FiniteFormalPowerSeries, "FiniteFormalPowerSeries")

solve_de = _native_r._native_function("solve_de", _native_sys.modules[__name__])
