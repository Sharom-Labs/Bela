"""SymPy's ``sympy.stats.sampling.sample_pymc``: univariate distributions
as PyMC variables."""

import sympy_bela._sympy_bela.stats as _st


def do_sample_pymc(dist):
    """The PyMC variable ``'X'`` of ``dist`` in the current model, ``None``
    without a PyMC map."""
    return _st.do_sample_pymc(dist)
