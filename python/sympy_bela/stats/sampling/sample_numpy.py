"""SymPy's ``sympy.stats.sampling.sample_numpy``: samples of univariate
distributions from NumPy."""

import sympy_bela._sympy_bela.stats as _st


def do_sample_numpy(dist, size, rand_state):
    """Samples of ``dist`` of shape ``size`` from the NumPy generator
    ``rand_state``, ``None`` without a NumPy map."""
    return _st.do_sample(dist, size, "numpy", rand_state)
