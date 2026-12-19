"""Beta-integral oracle for Jacobi rules close to an integrability boundary."""

from itertools import pairwise


def check(n, a_power, a_num, b_power, b_num, digits, *, as_c):
    import sympy_bela.sympy as s
    from mpmath import mp
    from sympy_bela._sympy_bela import _native_call_as_c
    from sympy_bela.integrals.quadrature import gauss_jacobi

    a = -1 + s.Rational(a_num, 10**a_power)
    b = -1 + s.Rational(b_num, 10**b_power)

    def rule(alpha, beta):
        args = (n, alpha, beta, digits)
        if as_c:
            out = _native_call_as_c("gauss_jacobi", args, {})
        else:
            out = gauss_jacobi(*args)
        return tuple([mp.mpf(str(v)) for v in values] for values in out)

    with mp.workdps(digits + max(a_power, b_power) + 40):
        a1 = mp.mpf(a_num) / 10**a_power
        b1 = mp.mpf(b_num) / 10**b_power
        mass = mp.power(2, a1 + b1 - 1) * mp.beta(b1, a1)
        tol = mp.power(10, 3 - digits)
        x, w = rule(a, b)
        y, v = rule(b, a)
        for nodes, weights, first in [(x, w, b1), (y, v, a1)]:
            assert len(nodes) == len(weights) == n
            assert -1 < nodes[0] <= nodes[-1] < 1, nodes
            assert all(l < r for l, r in pairwise(nodes)), nodes
            assert all(weight > 0 for weight in weights), weights
            # With t=(1+x)/2 the normalized moments are Beta(first+k,
            # a1+b1-first)/Beta(first, a1+b1-first). The reflected rule
            # checks the moments of (1-x)/2, which can have a tiny mass
            # relative to the constant near the other endpoint.
            moment = mass
            for k in range(2 * n):
                got = mp.fsum(
                    weight * ((1 + node) / 2) ** k
                    for node, weight in zip(nodes, weights, strict=True)
                )
                assert abs(got / moment - 1) < tol, (k, got, moment)
                moment *= (first + k) / (a1 + b1 + k)
        for left, right in zip(x, reversed(y), strict=True):
            assert abs(left + right) < tol * (1 - abs(left)), (left, right)
        for left, right in zip(w, reversed(v), strict=True):
            assert abs(left / right - 1) < tol, (left, right)


def adapt(backend):
    if backend not in ("c", "sympy-correct"):
        raise ValueError(f"unexpected Jacobi backend: {backend}")

    def run(case):
        check(**case, as_c=backend == "c")
        return {"status": "checked"}

    return run, lambda: None
