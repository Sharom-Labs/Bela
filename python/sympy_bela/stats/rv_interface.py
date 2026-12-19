"""SymPy's ``sympy.stats.rv_interface``: the user functions on random
expressions (``P``, ``E``, ``variance``, ``moment``, ...), computed in Rust
(``bela_stats``)."""

import sys

import sympy_bela._sympy_bela as _r
from sympy_bela.stats.rv import (
    cdf,
    characteristic_function,
    density,
    dependent,
    expectation,
    given,
    independent,
    moment_generating_function,
    probability,
    pspace,
    quantile,
    random_symbols,
    sample,
    sample_iter,
    sample_stochastic_process,
    sampling_density,
    where,
)

__all__ = [
    "E",
    "H",
    "P",
    "cdf",
    "characteristic_function",
    "cmoment",
    "correlation",
    "covariance",
    "density",
    "dependent",
    "entropy",
    "factorial_moment",
    "given",
    "independent",
    "kurtosis",
    "median",
    "moment",
    "moment_generating_function",
    "pspace",
    "quantile",
    "random_symbols",
    "sample",
    "sample_iter",
    "sample_stochastic_process",
    "sampling_density",
    "skewness",
    "smoment",
    "std",
    "variance",
    "where",
]


moment = _r._native_function("moment", sys.modules[__name__])


variance = _r._native_function("variance", sys.modules[__name__])


standard_deviation = _r._native_function("standard_deviation", sys.modules[__name__])


std = standard_deviation


entropy = _r._native_function("entropy", sys.modules[__name__])


covariance = _r._native_function("covariance", sys.modules[__name__])


correlation = _r._native_function("correlation", sys.modules[__name__])


cmoment = _r._native_function("cmoment", sys.modules[__name__])


smoment = _r._native_function("smoment", sys.modules[__name__])


skewness = _r._native_function("skewness", sys.modules[__name__])


kurtosis = _r._native_function("kurtosis", sys.modules[__name__])


factorial_moment = _r._native_function("factorial_moment", sys.modules[__name__])


median = _r._native_function("median", sys.modules[__name__])


coskewness = _r._native_function("coskewness", sys.modules[__name__])


P = probability
E = expectation
H = entropy
