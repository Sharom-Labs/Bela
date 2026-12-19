"""SymPy's ``sympy.stats.sampling.sample_scipy``: samples of univariate
distributions from SciPy."""

import sympy_bela._sympy_bela.stats as _st


def do_sample_scipy(dist, size, seed):
    """Samples of ``dist`` of shape ``size`` from SciPy with the random
    state ``seed``, ``None`` without a SciPy map."""
    return _st.do_sample(dist, size, "scipy", seed)
