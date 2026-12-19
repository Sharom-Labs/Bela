"""Independent moment oracle for near-endpoint generalized Laguerre rules."""

import itertools


def check(n, power, numerator, digits, *, as_c):
    import sympy_bela.sympy as s
    from mpmath import mp
    from sympy_bela._sympy_bela import _native_call_as_c
    from sympy_bela.integrals.quadrature import gauss_gen_laguerre

    args = (n, -1 + s.Rational(numerator, 10**power), digits)
    if as_c:
        nodes, weights = _native_call_as_c("gauss_gen_laguerre", args, {})
    else:
        nodes, weights = gauss_gen_laguerre(*args)
    with mp.workdps(100):
        x = [mp.mpf(str(v)) for v in nodes]
        w = [mp.mpf(str(v)) for v in weights]
        eps = mp.mpf(numerator) / 10**power
        assert len(x) == len(w) == n
        assert 0 < x[0] and all(a < b for a, b in itertools.pairwise(x)), x
        assert all(v > 0 for v in w), w
        # For these small fixed orders the first node is eps/n + O(eps**2).
        tol = mp.mpf(10) ** (3 - digits)
        assert abs(x[0] / (eps / n) - 1) < tol, x[0]
        # Integration by parts gives the exact successive moment ratio.
        moment = mp.gamma(eps)
        for k in range(2 * n):
            got = mp.fsum(wi * xi**k for xi, wi in zip(x, w, strict=True))
            assert abs(got / moment - 1) < tol, (k, got, moment)
            moment *= eps + k


def adapt(backend):
    if backend not in ("c", "sympy-correct"):
        raise ValueError(f"unexpected Laguerre backend: {backend}")

    def run(case):
        check(**case, as_c=backend == "c")
        return {"status": "checked"}

    return run, lambda: None
